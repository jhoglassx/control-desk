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
        ax_window_index: Some(1),
        stable_window_id: Some(id.into()),
        window_count: Some(1),
        is_active: active,
        is_visible: true,
        monitor_index: 1,
        dock_index: -1,
        bundle_path: Some(format!("/apps/{app}")),
        ..Default::default()
    }
}

fn device(id: &str, kind: &str, capabilities: &[&str]) -> Device {
    Device {
        id: id.into(),
        name: id.into(),
        kind: kind.into(),
        adapter: "fake".into(),
        capabilities: capabilities.iter().map(|c| c.to_string()).collect(),
        muted: capabilities.contains(&"SET_MUTED").then_some(false),
        level: Some(50),
        is_default: Some(true),
        ..Default::default()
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
    fn pinned(&self) -> Vec<App> {
        ["Code", "Mail"]
            .map(|n| App {
                name: n.into(),
                app_name: n.into(),
                bundle_path: Some(format!("/apps/{n}")),
                ..Default::default()
            })
            .to_vec()
    }
    fn installed(&self) -> Vec<(String, String)> {
        vec![("Mail".into(), "/apps/Mail".into())]
    }
    fn icon(&self, _: &str) -> Option<Vec<u8>> {
        Some(vec![1, 2, 3])
    }
    fn focus_window(&self, w: &App) -> Result<()> {
        self.note(format!("focus {}", w.stable_window_id.as_deref().unwrap()))
    }
    fn close_window(&self, w: &App) -> Result<()> {
        self.windows.lock().unwrap().retain(|x| x.stable_window_id != w.stable_window_id);
        self.note(format!("close {}", w.stable_window_id.as_deref().unwrap()))
    }
    fn open_app(&self, target: &str, project: Option<&str>) -> Result<()> {
        self.note(format!("open {target} {project:?}"))
    }
    fn quit_app(&self, app: &App) -> Result<()> {
        self.note(format!("quit {}", app.app_name))
    }
    fn open_url(&self, url: &str, browser: Option<&str>) -> Result<()> {
        self.note(format!("url {url} {browser:?}"))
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
        for d in self.audio.lock().unwrap().iter_mut().filter(|d| d.id == target.id) {
            match action {
                AudioAction::Level(level) => d.level = Some(level),
                AudioAction::Muted(muted) => d.muted = Some(muted),
                AudioAction::Default => {}
            }
        }
        self.note(format!("{} {action:?}", target.id))
    }
    fn cameras(&self) -> Result<Vec<Device>> {
        Err("sem câmera".into())
    }
    fn camera_action(&self, _: &Device, _: &str, _: Option<bool>) -> Result<()> {
        Ok(())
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
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cd-server-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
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
        ("GET", "/apps/running"),
        ("GET", "/apps/installed"),
        ("GET", "/devices"),
        ("GET", "/system/audio"),
        ("POST", "/apps/launch"),
        ("POST", "/apps/close"),
        ("POST", "/files/browse"),
        ("POST", "/browser/open"),
        ("POST", "/browser/close"),
        ("POST", "/browser/tabs/switch"),
        ("POST", "/devices/actions"),
        ("POST", "/system/volume"),
        ("POST", "/system/mic"),
        ("POST", "/input/hotkey"),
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
async fn lists_windows_with_pins_and_icons() {
    let s = start().await;
    let token = s.pair().await;
    let (status, reply) = s.call(&token, "GET", "/apps/running?icons=1", json!({})).await;
    assert_eq!(status, 200);
    let apps = reply["apps"].as_array().unwrap();
    assert_eq!(apps.len(), 5);
    assert_eq!((&apps[0]["isDockPinned"], &apps[0]["dockIndex"]), (&json!(true), &json!(0)));
    assert_eq!(apps[0]["iconBase64"], "AQID");
    assert_eq!((&apps[4]["appName"], &apps[4]["isVisible"]), (&json!("Mail"), &json!(false)));
    assert!(apps[4].get("pid").is_none(), "absent values are omitted, not null");
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_reach_exactly_the_requested_window() {
    let s = start().await;
    let token = s.pair().await;
    let launch = |body| s.call(&token, "POST", "/apps/launch", body);
    let close = |body| s.call(&token, "POST", "/apps/close", body);

    assert_eq!(launch(json!({"target":"Code","stableWindowId":"b","pid":10})).await.0, 200);
    assert_eq!(s.last(), "focus b");
    assert_eq!(launch(json!({"target":"Code","pid":10,"windowTitle":"one"})).await.0, 200);
    assert_eq!(s.last(), "focus a");

    let before = s.log.lock().unwrap().len();
    assert_eq!(launch(json!({"target":"Code","stableWindowId":"gone","pid":10})).await.0, 500);
    assert_eq!(launch(json!({"target":"Code","stableWindowId":"b","pid":99})).await.0, 500);
    assert_eq!(close(json!({"target":"Code"})).await.0, 500, "two windows are ambiguous");
    assert_eq!(launch(json!({"target":"-n"})).await.0, 500);
    assert_eq!(launch(json!({"target":"Code","projectPath":"relative"})).await.0, 500);
    assert_eq!(s.log.lock().unwrap().len(), before, "refused commands do nothing");

    let folder = std::env::temp_dir().to_string_lossy().into_owned();
    let body = json!({"target":"Code","bundlePath":"/apps/Code","projectPath":folder,"stableWindowId":"b"});
    assert_eq!(launch(body).await.0, 200);
    assert!(s.last().starts_with("open /apps/Code Some("), "a project opens instead of focusing");

    let (_, reply) = close(json!({"target":"Code","stableWindowId":"b","pid":10})).await;
    assert_eq!(s.last(), "close b");
    assert_eq!(reply["apps"].as_array().unwrap().len(), 4);
    assert_eq!(close(json!({"target":"Code"})).await.0, 200);
    assert_eq!(s.last(), "quit Code");
}

#[tokio::test(flavor = "multi_thread")]
async fn browser_input_cannot_become_a_command() {
    let s = start().await;
    let token = s.pair().await;
    for url in ["file:///etc/passwd", "javascript:alert(1)", "-a Calculator", "https://a b", "https://a\"b"] {
        assert_eq!(s.call(&token, "POST", "/browser/open", json!({ "url": url })).await.0, 500, "{url}");
    }
    let attack = json!({"browser":"Finder\" to quit\ndo shell script \"id"});
    assert_eq!(s.call(&token, "POST", "/browser/close", attack).await.0, 500);
    assert!(s.log.lock().unwrap().is_empty());
    let good = json!({"url":"https://example.com/?a=1&b=2","browser":"chrome"});
    assert_eq!(s.call(&token, "POST", "/browser/open", good).await.0, 200);
    assert_eq!(s.last(), "url https://example.com/?a=1&b=2 Some(\"chrome\")");
    assert_eq!(s.call(&token, "POST", "/browser/tabs/switch", json!({"action":"next"})).await.0, 200);
    assert_eq!(s.last(), "keys Tab");
    assert_eq!(s.call(&token, "POST", "/browser/close", json!({})).await.0, 200);
    assert_eq!(s.last(), "quit Google Chrome");
    let before = s.log.lock().unwrap().len();
    assert_eq!(s.call(&token, "POST", "/browser/close", json!({"browser":"edge"})).await.0, 200);
    assert_eq!(s.log.lock().unwrap().len(), before, "another application is never closed");
}

#[tokio::test(flavor = "multi_thread")]
async fn audio_levels_and_mute() {
    let s = start().await;
    let token = s.pair().await;
    let audio = || async { s.call(&token, "GET", "/system/audio", json!({})).await.1 };
    s.call(&token, "POST", "/system/volume", json!({"mute":true})).await;
    assert_eq!(audio().await["volumeMuted"], true);
    s.call(&token, "POST", "/system/volume", json!({"delta":2000000000})).await;
    let now = audio().await;
    assert_eq!((&now["volumeLevel"], &now["volumeMuted"]), (&json!(100), &json!(false)));
    // This microphone has no mute switch, so its level is used.
    s.call(&token, "POST", "/system/mic", json!({"toggle":true})).await;
    assert_eq!(audio().await["micMuted"], true);
    s.call(&token, "POST", "/system/mic", json!({"toggle":true})).await;
    assert_eq!(audio().await["micLevel"], 75);
    let action = json!({"deviceId":"out","action":"SET_LEVEL","level":30});
    let (status, reply) = s.call(&token, "POST", "/devices/actions", action).await;
    assert_eq!((status, &reply["device"]["level"]), (200, &json!(30)));
    let action = json!({"deviceId":"other","action":"SET_LEVEL","level":30});
    assert_eq!(s.call(&token, "POST", "/devices/actions", action).await.0, 500);
}

#[tokio::test(flavor = "multi_thread")]
async fn websocket_snapshot_commands_updates_and_revocation() {
    let s = start().await;
    let token = s.pair().await;
    let url = format!("ws://127.0.0.1:{}/ws?token={token}", s.port);
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    async fn next<S>(ws: &mut S) -> Option<Value>
    where
        S: StreamExt<Item = std::result::Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
    {
        loop {
            match tokio::time::timeout(Duration::from_secs(5), ws.next()).await.expect("reply in time")? {
                Ok(Message::Text(text)) => return serde_json::from_str(&text).ok(),
                Ok(Message::Close(_)) | Err(_) => return None,
                _ => {}
            }
        }
    }
    let hello = next(&mut ws).await.unwrap();
    assert_eq!((&hello["type"], &hello["accessibilityEnabled"]), (&json!("apps"), &json!(true)));
    assert_eq!(next(&mut ws).await.unwrap()["type"], "audio");

    let mut replies = Vec::new();
    for message in [
        r#"{"type":"launch","id":"1","launch":{"target":"Code","stableWindowId":"b","pid":10}}"#,
        r#"{"type":"close","id":"2","close":{"target":"Code","stableWindowId":"gone"}}"#,
        r#"{"type":"hotkey","id":"3","hotkey":{"keys":"primary+shift+m"}}"#,
        r#"{"type":"volume","id":"4","volume":{"level":12}}"#,
        "not json",
        r#"{"type":"ping","id":"5"}"#,
    ] {
        ws.send(Message::text(message)).await.unwrap();
    }
    let mut pushed_level = Value::Null;
    while !replies.iter().any(|r: &Value| r["id"] == "5") || pushed_level != 12 {
        let message = next(&mut ws).await.unwrap();
        if message["type"] == "audio" {
            pushed_level = message["audio"]["volumeLevel"].clone();
        }
        replies.push(message);
    }
    let kind = |id: &str| replies.iter().find(|r| r["id"] == id).unwrap()["type"].clone();
    assert_eq!([kind("1"), kind("2"), kind("3"), kind("4"), kind("5")], ["ack", "error", "ack", "ack", "pong"]);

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
            "url https://example.com None",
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
