//! The phone's contract, exercised over real sockets with a simulated computer.
use control_desk_agent::agent::Agent;
use control_desk_agent::auth::Auth;
use control_desk_agent::deck::Deck;
use control_desk_agent::keys::Combo;
use control_desk_agent::model::*;
use control_desk_agent::platform::{AudioAction, Platform};
use control_desk_agent::{server, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;

#[path = "server/obs.rs"]
mod obs;

type Log = Arc<Mutex<Vec<String>>>;

struct Fake {
    log: Log,
    windows: Mutex<Vec<App>>,
    audio: Mutex<Vec<Device>>,
    /// Why the simulated computer cannot suspend.
    awake: Arc<Mutex<Option<String>>>,
}

fn window(app: &str, pid: i32, id: &str, title: &str, active: bool) -> App {
    App {
        name: format!("{app} · {title}"),
        app_name: app.into(),
        pid: Some(pid),
        window_title: Some(title.into()),
        stable_window_id: Some(id.into()),
        is_active: active,
        is_visible: true,
        bundle_path: Some(format!("/apps/{app}")),
        ..Default::default()
    }
}

fn device(id: &str, kind: &str, capabilities: &[&str]) -> Device {
    Device {
        id: id.into(),
        name: id.into(),
        kind: kind.into(),
        capabilities: capabilities.iter().map(|c| c.to_string()).collect(),
        muted: capabilities.contains(&"SET_MUTED").then_some(false),
        level: Some(50),
        is_default: Some(true),
    }
}

impl Fake {
    fn note(&self, text: String) -> Result<()> {
        self.log.lock().unwrap().push(text);
        Ok(())
    }
}

impl Platform for Fake {
    fn os_name(&self) -> &'static str {
        "linux"
    }
    fn window_access(&self) -> Option<bool> {
        Some(true)
    }
    fn request_window_access(&self) -> Result<String> {
        Ok("ok".into())
    }
    fn windows(&self) -> Result<Vec<App>> {
        Ok(self.windows.lock().unwrap().clone())
    }
    fn installed(&self) -> Vec<(String, String)> {
        vec![("Mail".into(), "/apps/Mail".into())]
    }
    fn icon(&self, _: &str) -> Option<Vec<u8>> {
        Some(vec![1, 2, 3])
    }
    fn open_app(&self, target: &str, project: Option<&str>) -> Result<()> {
        self.note(format!("open {target} {project:?}"))
    }
    fn quit_app(&self, app: &App) -> Result<()> {
        self.note(format!("quit {}", app.app_name))
    }
    fn open_url(&self, url: &str) -> Result<()> {
        self.note(format!("url {url}"))
    }
    fn send_keys(&self, combo: &Combo) -> Result<()> {
        self.note(format!("keys {:?}", combo.key))
    }
    fn type_text(&self, text: &str) -> Result<()> {
        self.note(format!("text {text:?}"))
    }
    fn play_sound(&self, path: &Path, started: &dyn Fn(), stopped: &dyn Fn() -> bool) -> Result<()> {
        let name = path.file_name().unwrap().to_string_lossy();
        if name == "broken.wav" {
            return Err("não toca".into());
        }
        self.note(format!("play {name}"))?;
        started();
        while !stopped() {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.note(format!("stop {name}"))
    }
    fn audio_devices(&self) -> Result<Vec<Device>> {
        Ok(self.audio.lock().unwrap().clone())
    }
    fn audio_action(&self, target: &Device, action: AudioAction) -> Result<()> {
        for d in self.audio.lock().unwrap().iter_mut().filter(|d| d.kind == target.kind) {
            match action {
                AudioAction::Default => d.is_default = Some(d.id == target.id),
                AudioAction::Level(level) if d.id == target.id => d.level = Some(level),
                AudioAction::Muted(muted) if d.id == target.id => d.muted = Some(muted),
                _ => {}
            }
        }
        self.note(format!("{} {action:?}", target.id))
    }
    fn lock(&self) -> Result<()> {
        self.note("lock".into())
    }
    fn check_suspend(&self) -> Result<()> {
        self.awake.lock().unwrap().clone().map_or(Ok(()), Err)
    }
    fn suspend(&self) -> Result<()> {
        self.note("suspend".into())
    }
}

struct Setup {
    port: u16,
    log: Log,
    auth: Arc<Auth>,
    dir: PathBuf,
    awake: Arc<Mutex<Option<String>>>,
}

async fn start() -> Setup {
    start_with_tokens("").await
}

/// `tokens` are phones that were already paired, one per line.
async fn start_with_tokens(tokens: &str) -> Setup {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cd-server-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("agent_tokens.txt"), tokens).unwrap();
    let auth = Arc::new(Auth::open(&dir).unwrap());
    let log = Log::default();
    let awake = Arc::default();
    let fake = Fake {
        awake: Arc::clone(&awake),
        log: log.clone(),
        windows: Mutex::new(vec![
            window("Code", 10, "a", "one", true),
            window("Code", 10, "b", "two", false),
            window("Google Chrome", 20, "c", "Docs", false),
            window("Knowledge", 30, "d", "Notes", false),
        ]),
        audio: Mutex::new(vec![
            device("out", AUDIO_OUTPUT, &["SET_LEVEL", "SET_MUTED"]),
            device("in", AUDIO_INPUT, &["SET_LEVEL"]),
            Device { is_default: Some(false), ..device("fone", AUDIO_OUTPUT, &["SET_DEFAULT", "SET_LEVEL"]) },
        ]),
    };
    std::fs::create_dir(dir.join("home")).unwrap();
    let agent = Agent::with_home(Box::new(fake), dir.join("home"));
    agent.start_watching();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let deck = Arc::new(Deck::open(&dir));
    tokio::spawn(server::serve(server::Context::new(agent, auth.clone(), deck, port), listener));
    Setup { port, log, auth, dir, awake }
}

impl Setup {
    async fn raw(&self, method: &str, path: &str, headers: &str, body: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
        let length = body.len();
        let text =
            format!("{method} {path} HTTP/1.1\r\n{headers}Connection: close\r\nContent-Length: {length}\r\n\r\n{body}");
        stream.write_all(text.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        let status = reply[9..12].parse().unwrap();
        let body = reply.split_once("\r\n\r\n").unwrap().1;
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }

    async fn local(&self, method: &str, path: &str) -> (u16, Value) {
        self.raw(method, path, "Host: localhost\r\n", "").await
    }

    async fn pair(&self) -> String {
        let pin = self.local("POST", "/setup/new-pin").await.1["pin"].as_str().unwrap().to_string();
        let (status, reply) = self.raw("POST", "/pair", "Host: x\r\n", &json!({ "pin": pin }).to_string()).await;
        assert_eq!(status, 200);
        reply["token"].as_str().unwrap().into()
    }

    async fn call(&self, token: &str, method: &str, path: &str, body: Value) -> (u16, Value) {
        let headers = format!("Host: x\r\nAuthorization: Bearer {token}\r\n");
        self.raw(method, path, &headers, &body.to_string()).await
    }

    fn last(&self) -> String {
        self.log.lock().unwrap().last().cloned().unwrap_or_default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn setup_is_only_for_this_computers_user() {
    let s = start().await;
    assert_eq!(s.local("GET", "/setup").await.0, 200);
    for headers in [
        "Host: evil.example\r\n",
        "Host: localhost.evil.example\r\n",
        "Host: localhost\r\nOrigin: https://evil.example\r\n",
        "Host: localhost\r\nOrigin: null\r\n",
    ] {
        assert_eq!(s.raw("GET", "/setup", headers, "").await.0, 403, "{headers}");
        assert_eq!(s.raw("POST", "/setup/new-pin", headers, "").await.0, 403, "{headers}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_phone_route_needs_a_token() {
    let s = start().await;
    for (method, path) in [
        ("GET", "/apps/installed"),
        ("GET", "/devices"),
        ("POST", "/files/browse"),
        ("GET", "/deck"),
        ("PUT", "/deck"),
        ("POST", "/deck/run"),
        ("GET", "/obs"),
    ] {
        assert_eq!(s.raw(method, path, "Host: x\r\n", "{}").await.0, 401, "{path}");
    }
    assert!(s.log.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn identify_proves_who_this_computer_is() {
    let s = start_with_tokens("telefone-um\ntelefone-dois").await;
    let features = s.local("GET", "/health").await.1["features"].clone();
    assert!(features.as_array().unwrap().contains(&json!("identify")));
    let ask = |body: Value| {
        let s = &s;
        async move { s.raw("POST", "/identify", "Host: x\r\n", &body.to_string()).await }
    };
    // Computed with another implementation: HMAC(hex(SHA-256(token)), nonce).
    let one = "2b32dbfa01036deb3cd9bd2653f57f2ffd375be112052f9345dd4265aa37ff95";
    let two = "91afd05f35e4ded10064dcf477ae8ac691d3dd98f0c260f25863ec0163e37439";
    let two_upper = "95d12332813d3c2a6349d189f7a7d7038fa3690b15a5231d781f14364fcb39ed";
    let nonce = "0123456789abcdef".repeat(2);
    assert_eq!(ask(json!({ "nonce": nonce })).await, (200, json!({ "proofs": [one, two] })));

    let id = s.auth.paired()[0].id.clone();
    s.raw("POST", "/setup/revoke", "Host: localhost\r\n", &json!({ "id": id }).to_string()).await;
    assert_eq!(ask(json!({ "nonce": nonce })).await.1, json!({ "proofs": [two] }));
    let upper = nonce.to_uppercase();
    assert_eq!(ask(json!({ "nonce": upper })).await.1, json!({ "proofs": [two_upper] }), "used exactly as sent");

    assert_eq!(ask(json!({ "nonce": "a".repeat(128) })).await.0, 200);
    for bad in ["".into(), "a".repeat(31), "a".repeat(129), "g".repeat(32), "é".repeat(16)] {
        let (status, reply) = ask(json!({ "nonce": bad })).await;
        assert_eq!((status, reply.get("proofs")), (400, None), "{bad}");
        assert_eq!(reply["message"], "Código de verificação inválido");
    }
    assert_eq!(ask(json!({})).await.0, 400);
    assert_eq!(ask(json!({ "nonce": 1 })).await.0, 400);
}

#[tokio::test(flavor = "multi_thread")]
async fn deck_opens_applications_projects_and_addresses() {
    let s = start().await;
    let token = s.pair().await;
    let run = |kind: &str, value: &str, extra: &str| {
        let steps = json!({ "actions": [{ "type": kind, "value": value, "extra": extra }] });
        let (s, token) = (&s, &token);
        async move { s.call(token, "POST", "/deck/run", steps).await.0 }
    };
    assert_eq!(run("open", "-n", "").await, 500);
    assert_eq!(run("open", "/apps/Code", "relative").await, 500);
    assert_eq!(run("open", "/apps/Code", &s.dir.join("missing").to_string_lossy()).await, 500);
    for url in ["file:///etc/passwd", "javascript:alert(1)", "-a Calculator", "https://a b", "https://a\"b"] {
        assert_eq!(run("website", url, "").await, 500, "{url}");
    }
    assert!(s.log.lock().unwrap().is_empty(), "refused steps do nothing");

    let folder = s.dir.to_string_lossy().into_owned();
    assert_eq!(run("open", " /apps/Code ", &folder).await, 200);
    assert_eq!(s.last(), format!("open /apps/Code {:?}", Some(&folder)));
    assert_eq!(run("website", "https://example.com/?a=1&b=2", "").await, 200);
    assert_eq!(s.last(), "url https://example.com/?a=1&b=2");
}

#[tokio::test(flavor = "multi_thread")]
async fn deck_controls_volume_microphone_and_the_default_output() {
    let s = start().await;
    let token = s.pair().await;
    let run = |kind: &str, value: &str| {
        let steps = json!({ "actions": [{ "type": kind, "value": value }] });
        let (s, token) = (&s, &token);
        async move { s.call(token, "POST", "/deck/run", steps).await.0 }
    };
    let state = |id: &'static str| {
        let (s, token) = (&s, &token);
        async move {
            let reply = s.call(token, "GET", "/devices", json!({})).await.1;
            let device = reply["devices"].as_array().unwrap().iter().find(|d| d["id"] == id).unwrap().clone();
            (device["level"].as_i64().unwrap(), device["muted"].as_bool(), device["isDefault"] == true)
        }
    };
    assert_eq!(run("volume", "mute").await, 200);
    assert_eq!(state("out").await, (50, Some(true), true));
    assert_eq!(run("volume", "+2000000000").await, 200);
    assert_eq!(state("out").await, (100, Some(false), true), "a new level unmutes");
    // This microphone has no mute switch, so its level is used.
    assert_eq!(run("mic", "mute").await, 200);
    assert_eq!(state("in").await, (0, None, true));
    assert_eq!(run("mic", "mute").await, 200);
    assert_eq!(state("in").await, (75, None, true));
    assert_eq!(run("mic", "-5").await, 200);
    assert_eq!(state("in").await, (70, None, true));

    assert_eq!(run("output", "other").await, 500);
    assert_eq!(run("input", "in").await, 500, "this device cannot be chosen");
    assert_eq!(run("output", "fone").await, 200);
    assert_eq!(run("volume", "30").await, 200);
    assert_eq!(state("fone").await, (30, None, true));
    assert_eq!(state("out").await, (100, Some(false), false));
}

#[tokio::test(flavor = "multi_thread")]
async fn websocket_pushes_ignores_messages_and_ends_on_revocation() {
    let s = start().await;
    let token = s.pair().await;
    let url = format!("ws://127.0.0.1:{}/ws?token={token}", s.port);
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    async fn next<S>(ws: &mut S) -> Option<Value>
    where
        S: StreamExt<Item = std::result::Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
    {
        loop {
            match tokio::time::timeout(Duration::from_secs(5), ws.next()).await.expect("message in time")? {
                Ok(Message::Text(text)) => return serde_json::from_str(&text).ok(),
                Ok(Message::Close(_)) | Err(_) => return None,
                _ => {}
            }
        }
    }
    let hello = next(&mut ws).await.unwrap();
    assert_eq!(hello["type"], "apps");
    let apps = hello["apps"].as_array().unwrap();
    let active: Vec<_> = apps.iter().map(|a| a["isActive"] == true && a["isVisible"] == true).collect();
    assert_eq!(active, [true, false, false, false]);
    assert_eq!((&apps[0]["appName"], &apps[0]["bundlePath"]), (&json!("Code"), &json!("/apps/Code")));
    assert!(apps[0].get("iconBase64").is_none() && hello.get("audio").is_none(), "absent values are omitted, not null");
    assert_eq!(next(&mut ws).await.unwrap()["type"], "audio");

    for message in [
        r#"{"type":"launch","id":"1","launch":{"target":"Code","stableWindowId":"b","pid":10}}"#,
        r#"{"type":"hotkey","id":"2","hotkey":{"keys":"primary+shift+m"}}"#,
        r#"{"type":"volume","volume":"loud"}"#,
        r#"{"type":"ping","id":"3"}"#,
        "not json",
    ] {
        ws.send(Message::text(message)).await.unwrap();
    }
    ws.send(Message::binary(vec![0, 255])).await.unwrap();
    let steps = json!({ "actions": [{ "type": "volume", "value": "12" }, { "type": "mic", "value": "mute" }] });
    assert_eq!(s.call(&token, "POST", "/deck/run", steps).await.0, 200);
    let silent = json!({ "volumeLevel": 12, "volumeMuted": false, "micMuted": true, "micLevel": 0 });
    let (mut icons, mut audio, mut alive) = (false, false, false);
    while !(icons && audio && alive) {
        let message = next(&mut ws).await.unwrap();
        match message["type"].as_str().unwrap() {
            "apps" => icons |= message["apps"][0]["iconBase64"] == "AQID",
            "audio" => audio |= message["audio"] == silent,
            "alive" => alive = message["ok"] == true,
            other => panic!("unexpected {other}"),
        }
    }
    assert_eq!(*s.log.lock().unwrap(), ["out Level(12)", "in Level(0)"], "messages from the phone do nothing");

    let id = s.auth.paired()[0].id.clone();
    let body = json!({ "id": id }).to_string();
    assert_eq!(s.raw("POST", "/setup/revoke", "Host: localhost\r\n", &body).await.0, 200);
    while next(&mut ws).await.is_some() {}
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    assert_eq!(next(&mut ws).await.unwrap()["message"], "Unauthorized");
}

#[tokio::test(flavor = "multi_thread")]
async fn deck_is_shared_between_phones() {
    let s = start().await;
    let (one, two) = (s.pair().await, s.pair().await);
    let url = format!("ws://127.0.0.1:{}/ws?token={two}", s.port);
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();

    let picture = "A".repeat(600_000); // larger than any other request may be
    let profiles = json!([{"id":"p","name":"Geral","pages":[{"id":"1","image":picture}]}]);
    let save = json!({"revision":0,"profiles":profiles});
    let (status, saved) = s.call(&one, "PUT", "/deck", save.clone()).await;
    assert_eq!((status, &saved["revision"]), (200, &json!(1)));
    assert_eq!(s.call(&two, "GET", "/deck", json!({})).await.1["profiles"], profiles);
    assert_eq!(s.call(&two, "PUT", "/deck", save).await.0, 409, "an old copy cannot replace a newer one");

    loop {
        let message = tokio::time::timeout(Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
        let Message::Text(text) = message else { continue };
        let message: Value = serde_json::from_str(&text).unwrap();
        if message["type"] == "deck" {
            assert_eq!(message["deckRevision"], 1);
            break;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn deck_key_runs_its_steps_in_order() {
    let s = start().await;
    let token = s.pair().await;
    let run = |actions: Value| s.call(&token, "POST", "/deck/run", json!({ "actions": actions }));
    let steps = json!([
        {"type":"open","value":"/apps/Mail"}, {"type":"delay","value":"20"}, {"type":"keys","value":"primary+n"},
        {"type":"website","value":"https://example.com"}, {"type":"volume","value":"+5"}, {"type":"volume","value":"mute"},
        {"type":"close","value":"/apps/Code"}
    ]);
    assert_eq!(run(steps).await.0, 200);
    let log = s.log.lock().unwrap().clone();
    assert_eq!(
        log,
        [
            "open /apps/Mail None",
            "keys Char('n')",
            "url https://example.com",
            "out Level(55)",
            "out Muted(true)",
            "quit Code"
        ]
    );
    let first = json!({"type":"open","value":"/apps/Mail"});
    for last in [
        json!({"type":"keys","value":"primary+nope"}),
        json!({"type":"volume","value":"loud"}),
        json!({"type":"website","value":""}),
        json!({"type":"delay","value":"30001"}),
        json!({"type":"delay","value":u64::MAX.to_string()}),
        json!({"type":"future","value":"x"}),
    ] {
        assert_eq!(run(json!([first, last])).await.0, 500, "{last}");
    }
    let wrapping = json!({"type":"delay","value":u64::MAX.to_string()});
    let one = json!({"type":"delay","value":"1"});
    assert_eq!(run(json!([first, wrapping, one])).await.0, 500, "the sum must not wrap");
    assert_eq!(s.log.lock().unwrap().len(), log.len(), "an invalid key does nothing");

    // A shortcut whose path differs from the window's is found by the name in `extra`.
    let close = |extra: &str| run(json!([{"type":"close","value":"C:\\Links\\Chrome.lnk","extra":extra}]));
    for missing in ["", "  ", "Chrome", "Knowledge Base"] {
        assert_eq!(close(missing).await.0, 200, "closing a closed application is harmless: {missing:?}");
    }
    assert_eq!(s.log.lock().unwrap().len(), log.len(), "only an exact name closes");
    assert_eq!(close("google chrome").await.0, 200);
    assert_eq!(s.last(), "quit Google Chrome");
}

#[tokio::test(flavor = "multi_thread")]
async fn deck_text_is_typed_as_written() {
    let s = start().await;
    let token = s.pair().await;
    let features = s.local("GET", "/health").await.1["features"].clone();
    assert!(["text", "sounds"].iter().all(|f| features.as_array().unwrap().contains(&json!(f))), "{features}");
    let run = |actions: Value| s.call(&token, "POST", "/deck/run", json!({ "actions": actions }));
    let text = |value: &str| json!({"type":"text","value":value});
    let steps = json!([text("  ação 😀\r\n\tfim\n "), {"type":"keys","value":"primary+s"}, text(&"é".repeat(2000))]);
    assert_eq!(run(steps).await.0, 200);
    let log = s.log.lock().unwrap().clone();
    assert_eq!(log[..2], ["text \"  ação 😀\\n\\tfim\\n \"", "keys Char('s')"]);
    assert_eq!(log[2].chars().count(), 2000 + "text \"\"".len());
    for bad in ["", "a\rb", "\u{1b}[31m", "\0", &"é".repeat(2001)] {
        assert_eq!(run(json!([text("ok"), text(bad)])).await.0, 500, "{bad:?}");
    }
    assert_eq!(s.log.lock().unwrap().len(), log.len(), "an invalid key does nothing");
}

#[tokio::test(flavor = "multi_thread")]
async fn deck_sends_http_requests() {
    let s = start().await;
    let token = s.pair().await;
    let features = s.local("GET", "/health").await.1["features"].clone();
    assert!(features.as_array().unwrap().contains(&json!("http")));
    let hits = Arc::new(Mutex::new(Vec::new()));
    let seen = hits.clone();
    let hook = |headers: axum::http::HeaderMap, body: String| async move {
        seen.lock().unwrap().push(format!("{} {body}", headers["x-key"].to_str().unwrap()));
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/hook", listener.local_addr().unwrap());
    let router = axum::Router::new().route("/hook", axum::routing::post(hook));
    tokio::spawn(async move { axum::serve(listener, router).await });

    let run = |actions: Value| s.call(&token, "POST", "/deck/run", json!({ "actions": actions }));
    let extra = json!({"method":"POST","headers":["X-Key: segredo"],"body":"{\"on\":true}"}).to_string();
    let good = json!({"type":"http","value":url,"extra":extra});
    let (status, reply) = run(json!([good, {"type":"http","value":"file:///segredo"}])).await;
    assert_eq!(status, 500);
    assert!(!reply.to_string().contains("segredo") && hits.lock().unwrap().is_empty(), "an invalid key does nothing");
    assert_eq!(run(json!([good])).await.0, 200);
    assert_eq!(*hits.lock().unwrap(), ["segredo {\"on\":true}"]);
    let (status, reply) = run(json!([{"type":"http","value":url}])).await;
    assert_eq!((status, &reply["message"]), (500, &json!("O endereço respondeu com o erro 405.")));
}

#[tokio::test(flavor = "multi_thread")]
async fn deck_locks_and_suspends_after_answering() {
    let s = start().await;
    let token = s.pair().await;
    let features = s.local("GET", "/health").await.1["features"].clone();
    assert!(features.as_array().unwrap().contains(&json!("system")));
    let run = |actions: Value| s.call(&token, "POST", "/deck/run", json!({ "actions": actions }));
    let system = |value: &str| json!({"type":"system","value":value});
    let mail = json!({"type":"open","value":"/apps/Mail"});
    let log = || s.log.lock().unwrap().clone();

    for (steps, reason) in [
        (json!([mail, system("sleep"), mail]), "última ação"),
        (json!([mail, system("hibernate")]), "Ação do sistema desconhecida"),
        (json!([mail, system("")]), "Ação do sistema desconhecida"),
    ] {
        let (status, reply) = run(steps).await;
        assert_eq!(status, 500);
        assert!(reply["message"].as_str().unwrap().contains(reason), "{reply}");
    }
    *s.awake.lock().unwrap() = Some("sem suspensão".into());
    let (status, reply) = run(json!([mail, system("sleep")])).await;
    assert_eq!((status, reply["message"].as_str()), (500, Some("sem suspensão")));
    assert!(log().is_empty(), "a key that cannot suspend does nothing");
    *s.awake.lock().unwrap() = None;

    assert_eq!(run(json!([system("lock"), mail])).await.0, 200);
    assert_eq!(log(), ["lock", "open /apps/Mail None"]);
    assert_eq!(run(json!([system("lock"), system("sleep")])).await.0, 200);
    assert_eq!(run(json!([system("sleep")])).await.0, 200, "a second tap is harmless");
    assert_eq!(log().last().unwrap(), "lock", "the answer comes before the computer sleeps");
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(log()[2..], ["lock", "suspend"], "two taps suspend once");
}

#[tokio::test(flavor = "multi_thread")]
async fn deck_sounds_toggle_overlap_and_stay_inside_home() {
    let s = start().await;
    let token = s.pair().await;
    let home = s.dir.join("home");
    for n in 0..9 {
        std::fs::write(home.join(format!("{n}.wav")), "").unwrap();
    }
    for file in ["home/a.MP3", "home/broken.wav", "home/notes.txt", "out.wav"] {
        std::fs::write(s.dir.join(file), "").unwrap();
    }
    let run = |actions: Value| s.call(&token, "POST", "/deck/run", json!({ "actions": actions }));
    let sound = |name: &str| json!({"type":"sound","value":home.join(name)});
    let stop = json!({"type":"stop_sounds"});
    let wait = |count: usize| {
        let log = s.log.clone();
        async move {
            for _ in 0..400 {
                if log.lock().unwrap().len() >= count {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let mut found = log.lock().unwrap().clone();
            assert_eq!(found.len(), count, "{found:?}");
            found.sort();
            found
        }
    };

    assert_eq!(run(json!([stop])).await.0, 200, "nothing to stop is not an error");
    assert_eq!(run(json!([sound("a.MP3")])).await.0, 200);
    assert_eq!(run(json!([sound("0.wav")])).await.0, 200, "different files overlap");
    assert_eq!(*s.log.lock().unwrap(), ["play a.MP3", "play 0.wav"]);
    assert_eq!(run(json!([sound("a.MP3")])).await.0, 200, "the same file stops");
    assert_eq!(wait(3).await[2], "stop a.MP3");
    assert_eq!(run(json!([sound("a.MP3"), stop])).await.0, 200);
    wait(6).await;

    let (status, reply) = run(json!([sound("broken.wav")])).await;
    assert_eq!(status, 500);
    assert!(reply.to_string().contains("não toca"), "{reply}");

    #[allow(unused_mut)]
    let mut refused = vec!["notes.txt", "missing.wav", "../out.wav"];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(s.dir.join("out.wav"), home.join("escape.wav")).unwrap();
        refused.push("escape.wav");
    }
    for bad in refused {
        assert_eq!(run(json!([sound("1.wav"), sound(bad)])).await.0, 500, "{bad}");
    }
    assert_eq!(s.log.lock().unwrap().len(), 6, "an invalid key does nothing");

    let eight: Vec<Value> = (0..8).map(|n| sound(&format!("{n}.wav"))).collect();
    assert_eq!(run(json!(eight)).await.0, 200);
    assert_eq!(run(json!([sound("8.wav")])).await.0, 500, "too many at once");
    assert_eq!(run(json!([stop, sound("8.wav"), stop])).await.0, 200);
    wait(6 + 16 + 2).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn browsing_filters_by_extension_and_lists_a_file_once() {
    let s = start().await;
    let token = s.pair().await;
    let home = s.dir.join("home");
    std::fs::create_dir(home.join("Music")).unwrap();
    for file in ["b.mp3", "c.WAV", "notes.txt"] {
        std::fs::write(home.join(file), "").unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(home.join("b.mp3"), home.join("a.mp3")).unwrap();
    let names = |body: Value| async {
        let (status, reply) = s.call(&token, "POST", "/files/browse", body).await;
        assert_eq!(status, 200, "{reply}");
        let entries = reply["entries"].as_array().unwrap().clone();
        entries.iter().map(|e| e["name"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(names(json!({"extensions":["mp3","wav"]})).await, ["Music", "b.mp3", "c.WAV"]);
    assert_eq!(names(json!({"path":null})).await, ["Music", "b.mp3", "c.WAV", "notes.txt"]);
}
