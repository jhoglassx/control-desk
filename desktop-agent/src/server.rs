use crate::agent::Agent;
use crate::auth::{Auth, PairError};
use crate::deck::{Deck, SaveError};
use crate::logging::log;
use crate::model::*;
use crate::{files, update, Result, VERSION};
use axum::body::Bytes;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Query, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{from_fn, from_fn_with_state, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

const SETTINGS_PAGE: &str = include_str!("../assets/settings.html");
const MAX_BODY: usize = 256 * 1024;
/// Every profile travels together and keys carry their own pictures.
const MAX_DECK: usize = 16 * 1024 * 1024;
/// Portable features a phone may offer for this computer.
const FEATURES: [&str; 14] = [
    "apps", "windows", "pinned", "files", "browser", "audio", "devices", "hotkeys", "deck", "text", "sounds", "obs",
    "system", "http",
];

#[derive(Clone)]
pub struct Context {
    pub agent: Arc<Agent>,
    pub auth: Arc<Auth>,
    pub deck: Arc<Deck>,
    pub port: u16,
    revoked: broadcast::Sender<()>,
}

impl Context {
    pub fn new(agent: Arc<Agent>, auth: Arc<Auth>, deck: Arc<Deck>, port: u16) -> Self {
        Context { agent, auth, deck, port, revoked: broadcast::channel(4).0 }
    }
}

struct Failure(StatusCode, String);

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, axum::Json(json!({ "ok": false, "message": self.1 }))).into_response()
    }
}

type Reply = std::result::Result<axum::Json<Value>, Failure>;

fn body<T: DeserializeOwned>(bytes: &Bytes) -> std::result::Result<T, Failure> {
    let raw: &[u8] = if bytes.is_empty() { b"{}" } else { bytes };
    serde_json::from_slice(raw).map_err(|_| Failure(StatusCode::BAD_REQUEST, "Pedido inválido".into()))
}

/// Native calls block, so they never run on the network threads.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work).await.unwrap_or_else(|_| Err("Falha interna no agente".into()))
}

fn ok(value: impl serde::Serialize) -> Reply {
    serde_json::to_value(value).map(axum::Json).map_err(|e| Failure::from(e.to_string()))
}

pub fn router(context: Context) -> Router {
    let setup = Router::new()
        .route("/", get(|| async { Html(SETTINGS_PAGE) }))
        .route("/setup", get(setup_info))
        .route("/setup/health", get(setup_info))
        .route("/setup/devices", get(devices))
        .route("/setup/paired", get(|State(c): State<Context>| async move { ok(paired_view(&c)) }))
        .route("/setup/new-pin", post(new_pin))
        .route("/setup/revoke", post(revoke_one))
        .route("/setup/revoke-tokens", post(revoke_all))
        .route("/setup/window-access", post(window_access))
        .route("/setup/camera-access", post(camera_access))
        .route("/setup/autostart", post(autostart))
        .route("/setup/update", post(install_update))
        .route("/setup/update/check", post(check_update))
        .route("/setup/quit", post(quit))
        .layer(from_fn(local_only));
    let phone = Router::new()
        .route("/devices", get(devices))
        .route("/devices/actions", post(device_action))
        .route("/apps/installed", get(installed))
        .route("/apps/running", get(running))
        .route("/apps/launch", post(launch))
        .route("/apps/close", post(close))
        .route("/files/browse", post(browse))
        .route("/browser/open", post(browser_open))
        .route("/browser/close", post(browser_close))
        .route("/browser/tabs/switch", post(tab))
        .route("/system/audio", get(audio))
        .route("/system/volume", post(volume))
        .route("/system/mic", post(mic))
        .route("/input/hotkey", post(hotkey))
        .route("/deck", get(deck).put(save_deck).layer(DefaultBodyLimit::max(MAX_DECK)))
        .route("/deck/run", post(run_deck))
        .route("/obs", get(obs))
        .layer(from_fn_with_state(context.clone(), paired_only));
    Router::new()
        .route("/health", get(health))
        .route("/pair", post(pair))
        .route("/ws", get(websocket))
        .merge(setup)
        .merge(phone)
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(context)
}

/// Setup is for this computer's own user. Checking Host and Origin as well as the address stops
/// web pages open in a local browser (DNS rebinding, cross-site POST) from reading the PIN.
async fn local_only(ConnectInfo(peer): ConnectInfo<SocketAddr>, request: Request, next: Next) -> Response {
    let local_name = |authority: &str| {
        let host = authority.rsplit_once(':').filter(|(_, p)| p.parse::<u16>().is_ok()).map_or(authority, |x| x.0);
        matches!(host, "localhost" | "127.0.0.1" | "[::1]")
    };
    let headers = request.headers();
    let text = |name| headers.get(name).and_then(|v: &axum::http::HeaderValue| v.to_str().ok());
    let host = text(header::HOST);
    let origin_ok = text(header::ORIGIN).is_none_or(|o| Some(o) == host.map(|h| format!("http://{h}")).as_deref());
    if peer.ip().is_loopback() && host.is_some_and(local_name) && origin_ok {
        let mut response = next.run(request).await;
        let policy = "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'";
        response.headers_mut().insert(header::CONTENT_SECURITY_POLICY, policy.parse().unwrap());
        response.headers_mut().insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
        response
    } else {
        Failure(StatusCode::FORBIDDEN, "Disponível somente neste computador".into()).into_response()
    }
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")
}

async fn paired_only(State(context): State<Context>, request: Request, next: Next) -> Response {
    if bearer(request.headers()).is_some_and(|t| context.auth.is_valid(t)) {
        next.run(request).await
    } else {
        Failure(StatusCode::UNAUTHORIZED, "Unauthorized".into()).into_response()
    }
}

// ---- public ----

async fn health(State(c): State<Context>) -> Reply {
    let mut value = json!({
        "ok": true, "version": VERSION, "os": c.agent.platform().os_name(),
        "windowListerVersion": 26, "deviceCatalogVersion": 1, "features": FEATURES,
    });
    if let Some(access) = blocking(move || Ok(c.agent.platform().window_access())).await? {
        value["accessibilityEnabled"] = access.into();
    }
    Ok(axum::Json(value))
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct PairRequest {
    pin: String,
    device_name: Option<String>,
}

async fn pair(State(c): State<Context>, ConnectInfo(peer): ConnectInfo<SocketAddr>, raw: Bytes) -> Reply {
    let request: PairRequest = body(&raw)?;
    match c.auth.pair(&request.pin, request.device_name.as_deref(), peer.ip()) {
        Ok(token) => {
            log("[pair] novo aparelho pareado");
            ok(json!({ "ok": true, "token": token }))
        }
        Err(PairError::Invalid) => Err(Failure(StatusCode::UNAUTHORIZED, "Invalid PIN".into())),
        Err(PairError::TooMany) => {
            Err(Failure(StatusCode::TOO_MANY_REQUESTS, "Too many invalid PIN attempts. Try again in 5 minutes.".into()))
        }
    }
}

// ---- setup ----

fn paired_view(c: &Context) -> Value {
    let list = c.auth.paired();
    list.iter().map(|p| json!({ "id": p.id, "name": p.name, "createdAt": p.created_at })).collect()
}

async fn setup_info(State(c): State<Context>) -> Reply {
    let agent = c.agent.clone();
    let access = blocking(move || Ok(agent.platform().window_access())).await?;
    let mut value = json!({
        "ok": true, "port": c.port, "backgroundService": true, "agentVersion": VERSION,
        "os": c.agent.platform().os_name(), "addresses": lan_addresses(),
        "autostart": crate::autostart::enabled(), "update": update::view(),
    });
    if let Some(pin) = c.auth.pin() {
        value["pin"] = pin.into();
    }
    if let Some(access) = access {
        value["accessibilityEnabled"] = access.into();
    }
    Ok(axum::Json(value))
}

async fn new_pin(State(c): State<Context>) -> Reply {
    c.auth.new_pin();
    setup_info(State(c)).await
}

#[derive(serde::Deserialize)]
struct RevokeRequest {
    id: String,
}

async fn revoke_one(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: RevokeRequest = body(&raw)?;
    let revoked = c.auth.revoke(Some(&request.id))?;
    let _ = c.revoked.send(());
    ok(json!({ "ok": true, "revoked": revoked }))
}

async fn revoke_all(State(c): State<Context>) -> Reply {
    let revoked = c.auth.revoke(None)?;
    let _ = c.revoked.send(());
    ok(json!({ "ok": true, "revoked": revoked }))
}

async fn window_access(State(c): State<Context>) -> Reply {
    let message = blocking(move || c.agent.platform().request_window_access()).await?;
    ok(json!({ "ok": true, "message": message }))
}

async fn camera_access(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: DeviceActionRequest = body(&raw)?;
    if request.action != "REQUEST_CAMERA_ACCESS" {
        return Err(Failure(StatusCode::BAD_REQUEST, "Esta rota apenas solicita autorização de câmera.".into()));
    }
    let device = blocking(move || c.agent.device_action(&request)).await?;
    ok(json!({ "device": device, "confirmed": true }))
}

#[derive(serde::Deserialize)]
struct AutostartRequest {
    enabled: bool,
}

async fn autostart(raw: Bytes) -> Reply {
    let request: AutostartRequest = body(&raw)?;
    blocking(move || crate::autostart::set(request.enabled)).await?;
    ok(json!({ "ok": true }))
}

async fn check_update() -> Reply {
    blocking(update::check).await?;
    ok(json!({ "ok": true }))
}

async fn install_update() -> Reply {
    update::start()?;
    ok(json!({ "ok": true }))
}

/// Used by the settings page and by a newer version taking this one's place.
async fn quit() -> Reply {
    log("[agent] encerrado a pedido");
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        std::process::exit(0);
    });
    ok(json!({ "ok": true }))
}

// ---- phone ----

async fn devices(State(c): State<Context>) -> Reply {
    ok(blocking(move || Ok(c.agent.devices())).await?)
}

async fn device_action(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: DeviceActionRequest = body(&raw)?;
    let device = blocking(move || c.agent.device_action(&request)).await?;
    ok(json!({ "device": device, "confirmed": true }))
}

async fn installed(State(c): State<Context>) -> Reply {
    let apps = blocking(move || Ok(c.agent.installed())).await?;
    ok(json!({ "apps": apps }))
}

async fn running(State(c): State<Context>, Query(query): Query<HashMap<String, String>>) -> Reply {
    let icons = query.get("icons").is_some_and(|v| v == "1");
    let apps = blocking(move || c.agent.running(icons)).await?;
    ok(json!({ "apps": apps }))
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct BrowseRequest {
    path: Option<String>,
    extensions: Option<Vec<String>>,
}

async fn browse(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: BrowseRequest = body(&raw)?;
    let extensions = request.extensions.unwrap_or_default();
    ok(blocking(move || files::browse(c.agent.home(), request.path.as_deref(), &extensions)).await?)
}

/// Runs a command and answers with the state that follows it.
async fn apps_after(c: Context, work: impl FnOnce(&Agent) -> Result<()> + Send + 'static) -> Reply {
    let apps = blocking(move || {
        work(&c.agent)?;
        c.agent.running(false)
    });
    ok(json!({ "ok": true, "apps": apps.await? }))
}

async fn acknowledge(c: Context, work: impl FnOnce(&Agent) -> Result<()> + Send + 'static) -> Reply {
    blocking(move || work(&c.agent)).await?;
    ok(json!({ "ok": true, "apps": [] }))
}

async fn launch(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: LaunchRequest = body(&raw)?;
    apps_after(c, move |a| a.launch(&request)).await
}

async fn close(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: CloseRequest = body(&raw)?;
    apps_after(c, move |a| a.close(&request)).await
}

async fn tab(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: TabRequest = body(&raw)?;
    apps_after(c, move |a| a.switch_tab(&request)).await
}

async fn browser_open(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: BrowserOpenRequest = body(&raw)?;
    acknowledge(c, move |a| a.open_url(&request)).await
}

async fn browser_close(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: BrowserCloseRequest = body(&raw)?;
    acknowledge(c, move |a| a.close_browser(&request)).await
}

async fn audio(State(c): State<Context>) -> Reply {
    ok(blocking(move || c.agent.audio()).await?)
}

async fn volume(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: VolumeRequest = body(&raw)?;
    acknowledge(c, move |a| a.set_volume(&request)).await
}

async fn mic(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: MicRequest = body(&raw)?;
    acknowledge(c, move |a| a.set_mic(&request)).await
}

async fn hotkey(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: HotkeyRequest = body(&raw)?;
    acknowledge(c, move |a| a.hotkey(&request)).await
}

async fn deck(State(c): State<Context>) -> Reply {
    ok(c.deck.get())
}

async fn save_deck(State(c): State<Context>, raw: Bytes) -> Reply {
    let mut request: Value = body(&raw)?;
    let revision = request["revision"].as_u64().ok_or("Pedido inválido".to_string())?;
    let profiles = request["profiles"].take();
    let saved = blocking(move || Ok(c.deck.save(revision, profiles))).await?;
    saved.map(axum::Json).map_err(|error| match error {
        SaveError::Conflict => {
            Failure(StatusCode::CONFLICT, "O deck foi alterado em outro aparelho. Confira e tente de novo.".into())
        }
        SaveError::Failed(message) => message.into(),
    })
}

async fn run_deck(State(c): State<Context>, raw: Bytes) -> Reply {
    let request: DeckRunRequest = body(&raw)?;
    blocking(move || c.agent.run_deck(&request.actions)).await?;
    ok(json!({ "ok": true }))
}

async fn obs(State(c): State<Context>) -> Reply {
    ok(blocking(move || c.agent.obs.snapshot()).await?)
}

// ---- websocket ----

async fn websocket(
    State(c): State<Context>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let token = bearer(&headers).map(String::from).or_else(|| query.get("token").cloned()).unwrap_or_default();
    upgrade.max_message_size(MAX_BODY).on_upgrade(move |socket| async move {
        session(c, socket, token).await;
    })
}

fn encode(message: &WsServer) -> Message {
    Message::Text(serde_json::to_string(message).unwrap_or_default().into())
}

fn failure(id: Option<String>, message: &str) -> WsServer {
    WsServer { kind: "error", id, message: Some(message.into()), ..Default::default() }
}

async fn reject(mut socket: WebSocket, reason: &'static str) {
    let _ = socket.send(encode(&failure(None, "Unauthorized"))).await;
    let _ = socket.send(Message::Close(Some(CloseFrame { code: 1008, reason: reason.into() }))).await;
}

async fn session(c: Context, mut socket: WebSocket, token: String) {
    let mut revoked = c.revoked.subscribe();
    if !c.auth.is_valid(&token) {
        return reject(socket, "Unauthorized").await;
    }
    let mut apps = c.agent.apps.subscribe();
    let mut audio = c.agent.audio.subscribe();
    let mut deck = c.deck.changed.subscribe();
    let mut obs = c.agent.obs.state.subscribe();
    c.agent.obs.nudge();
    let agent = c.agent.clone();
    let first = blocking(move || {
        Ok((agent.running(false).unwrap_or_default(), agent.audio().ok(), agent.platform().window_access()))
    });
    let Ok((list, sound, access)) = first.await else { return };
    let hello = WsServer { kind: "apps", apps: list, ok: true, accessibility_enabled: access, ..Default::default() };
    if socket.send(encode(&hello)).await.is_err() {
        return;
    }
    if sound.is_some() {
        let message = WsServer { kind: "audio", audio: sound, ok: true, ..Default::default() };
        if socket.send(encode(&message)).await.is_err() {
            return;
        }
    }
    let known = obs.borrow_and_update().clone();
    if known.is_some() {
        let message = WsServer { kind: "obs", obs: known, ok: true, ..Default::default() };
        if socket.send(encode(&message)).await.is_err() {
            return;
        }
    }
    let mut access = access;
    let mut ping = tokio::time::interval(Duration::from_secs(10));
    let mut last_seen = Instant::now();
    loop {
        let outgoing = tokio::select! {
            changed = apps.changed() => {
                if changed.is_err() { return }
                let list = apps.borrow_and_update().as_ref().clone();
                Some(encode(&WsServer { kind: "apps", apps: list, ok: true, ..Default::default() }))
            }
            changed = audio.changed() => {
                if changed.is_err() { return }
                let sound = audio.borrow_and_update().clone();
                Some(encode(&WsServer { kind: "audio", audio: sound, ok: true, ..Default::default() }))
            }
            changed = obs.changed() => {
                if changed.is_err() { return }
                let state = obs.borrow_and_update().clone();
                Some(encode(&WsServer { kind: "obs", obs: state, ok: true, ..Default::default() }))
            }
            changed = deck.changed() => {
                if changed.is_err() { return }
                let revision = Some(*deck.borrow_and_update());
                Some(encode(&WsServer { kind: "deck", ok: true, deck_revision: revision, ..Default::default() }))
            }
            _ = revoked.recv() => {
                if !c.auth.is_valid(&token) { return reject(socket, "Pairing revoked").await }
                None
            }
            _ = ping.tick() => {
                if last_seen.elapsed() > Duration::from_secs(30) { return }
                let agent = c.agent.clone();
                let now = blocking(move || Ok(agent.platform().window_access())).await.unwrap_or(access);
                if now != access {
                    access = now;
                    let message = WsServer { kind: "health", ok: true, accessibility_enabled: now, ..Default::default() };
                    if socket.send(encode(&message)).await.is_err() { return }
                }
                Some(Message::Ping(Bytes::new()))
            }
            incoming = socket.recv() => {
                last_seen = Instant::now();
                match incoming {
                    Some(Ok(Message::Text(text))) => Some(encode(&handle(&c, text.as_str()).await)),
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return,
                    Some(Ok(_)) => None,
                }
            }
        };
        if let Some(message) = outgoing {
            // A phone that vanished must not hold the session open.
            match tokio::time::timeout(Duration::from_secs(10), socket.send(message)).await {
                Ok(Ok(())) => {}
                _ => return,
            }
        }
    }
}

async fn handle(c: &Context, text: &str) -> WsServer {
    let Ok(message) = serde_json::from_str::<WsClient>(text) else {
        return failure(None, "Invalid message");
    };
    let id = message.id.clone();
    if message.kind == "ping" {
        return WsServer { kind: "pong", id, ok: true, ..Default::default() };
    }
    let agent = c.agent.clone();
    let result = blocking(move || {
        let missing = "Missing payload".to_string();
        let with_apps = matches!(message.kind.as_str(), "launch" | "close" | "switch_tab" | "request_apps");
        match message.kind.as_str() {
            "request_apps" => {}
            "launch" => agent.launch(&message.launch.ok_or(missing)?)?,
            "close" => agent.close(&message.close.ok_or(missing)?)?,
            "switch_tab" => agent.switch_tab(&message.tab.ok_or(missing)?)?,
            "volume" => agent.set_volume(&message.volume.ok_or(missing)?)?,
            "mic" => agent.set_mic(&message.mic.ok_or(missing)?)?,
            "browser_open" => agent.open_url(&message.browser.ok_or(missing)?)?,
            "browser_close" => agent.close_browser(&message.browser_close.unwrap_or_default())?,
            "hotkey" => agent.hotkey(&message.hotkey.ok_or(missing)?)?,
            _ => return Err("Unknown type".into()),
        }
        let kind = if message.kind == "request_apps" { "apps" } else { "ack" };
        Ok((kind, if with_apps { agent.running(false)? } else { Vec::new() }))
    });
    match result.await {
        Ok((kind, apps)) => WsServer { kind, id, apps, ok: true, ..Default::default() },
        Err(error) => failure(id, &error),
    }
}

// ---- network ----

/// The address used to reach the local network. No packet is sent.
pub fn lan_addresses() -> Vec<String> {
    let address = || {
        let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect("192.0.2.1:9").ok()?;
        Some(socket.local_addr().ok()?.ip())
    };
    address()
        .filter(|ip: &std::net::IpAddr| !ip.is_loopback() && !ip.is_unspecified())
        .map(|ip| ip.to_string())
        .into_iter()
        .collect()
}

pub async fn serve(context: Context, listener: tokio::net::TcpListener) -> Result<()> {
    let app = router(context).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app).await.map_err(|e| e.to_string())
}
