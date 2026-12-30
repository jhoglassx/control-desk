//! OBS control against a simulated obs-websocket server, written from its protocol document.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use sha2::{Digest, Sha256};
use tokio::task::{JoinHandle, JoinSet};
use tokio_tungstenite::tungstenite::protocol::{frame::coding::CloseCode, CloseFrame};

const PASSWORD: &str = "s3nha-secreta";

struct Item {
    id: u64,
    source: &'static str,
    enabled: bool,
}

struct Studio {
    /// Bottom of the list first, as OBS numbers them.
    scenes: Vec<(&'static str, Vec<Item>)>,
    scene: String,
    /// `None` for inputs without audio.
    inputs: Vec<(&'static str, Option<bool>)>,
    recording: bool,
    paused: bool,
    streaming: bool,
    camera: Option<bool>,
    replay: bool,
    ready: bool,
    /// Requests that change something, in order.
    done: Vec<String>,
}

struct FakeObs {
    port: u16,
    studio: Arc<Mutex<Studio>>,
    task: JoinHandle<()>,
}

/// Dropping the server closes its connections, like quitting OBS.
impl Drop for FakeObs {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Studio {
    fn answer(&mut self, request: &Value) -> Value {
        let kind = request["requestType"].as_str().unwrap();
        let result = if self.ready { self.perform(kind, &request["requestData"]) } else { Err(207) };
        let mut reply = json!({"requestType": kind, "requestId": request["requestId"]});
        reply["requestStatus"] = json!({"result": result.is_ok(), "code": result.as_ref().err().unwrap_or(&100)});
        if let Ok(data @ Value::Object(_)) = result {
            reply["responseData"] = data;
        }
        reply
    }

    fn perform(&mut self, kind: &str, data: &Value) -> std::result::Result<Value, u64> {
        if !kind.starts_with("Get") {
            self.done.push(format!("{kind} {data}"));
        }
        let input = self.inputs.iter_mut().find(|(name, _)| data["inputName"] == *name);
        let scene = self.scenes.iter_mut().find(|(name, _)| data["sceneName"] == *name);
        Ok(match kind {
            "GetSceneList" => {
                let list = self.scenes.iter().enumerate();
                let list: Vec<Value> = list.map(|(n, (name, _))| json!({"sceneIndex": n, "sceneName": name})).collect();
                json!({"currentProgramSceneName": self.scene, "scenes": list})
            }
            "SetCurrentProgramScene" => {
                self.scene = scene.ok_or(600u64)?.0.into();
                Value::Null
            }
            "GetSceneItemList" => {
                let items = scene.ok_or(600u64)?.1.iter();
                let items =
                    items.map(|i| json!({"sceneItemId": i.id, "sourceName": i.source, "sceneItemEnabled": i.enabled}));
                json!({"sceneItems": items.collect::<Vec<_>>()})
            }
            "SetSceneItemEnabled" => {
                let items = &mut scene.ok_or(600u64)?.1;
                let item = items.iter_mut().find(|i| data["sceneItemId"] == i.id).ok_or(600u64)?;
                item.enabled = data["sceneItemEnabled"].as_bool().ok_or(401u64)?;
                Value::Null
            }
            "GetInputList" => {
                json!({"inputs": self.inputs.iter().map(|(n, _)| json!({"inputName": n})).collect::<Vec<_>>()})
            }
            "GetInputMute" => json!({"inputMuted": input.ok_or(600u64)?.1.ok_or(604u64)?}),
            "ToggleInputMute" => {
                let muted = input.ok_or(600u64)?.1.as_mut().ok_or(604u64)?;
                *muted = !*muted;
                json!({"inputMuted": *muted})
            }
            "GetRecordStatus" => json!({"outputActive": self.recording, "outputPaused": self.paused}),
            "ToggleRecord" => {
                self.recording = !self.recording;
                json!({"outputActive": self.recording})
            }
            // Succeeds even without a recording, as OBS does.
            "ToggleRecordPause" => {
                self.paused = self.recording && !self.paused;
                json!({"outputPaused": self.paused})
            }
            "GetStreamStatus" => json!({"outputActive": self.streaming}),
            "ToggleStream" => {
                self.streaming = !self.streaming;
                json!({"outputActive": self.streaming})
            }
            "GetVirtualCamStatus" => json!({"outputActive": self.camera.ok_or(604u64)?}),
            "ToggleVirtualCam" => {
                let on = self.camera.as_mut().ok_or(604u64)?;
                *on = !*on;
                json!({"outputActive": *on})
            }
            "SaveReplayBuffer" if self.replay => Value::Null,
            "SaveReplayBuffer" => return Err(501),
            _ => return Err(204),
        })
    }
}

async fn serve_client(stream: TcpStream, password: Option<&str>, studio: Arc<Mutex<Studio>>) -> Option<()> {
    let mut ws = tokio_tungstenite::accept_async(stream).await.ok()?;
    let sha = |text: String| STANDARD.encode(Sha256::digest(text));
    let mut hello = json!({"obsWebSocketVersion": "5.5.0", "rpcVersion": 1});
    let mut expected = None;
    if let Some(password) = password {
        hello["authentication"] = json!({"challenge": "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=", "salt": "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI="});
        let secret = sha(format!("{password}lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI="));
        expected = Some(sha(format!("{secret}+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=")));
    }
    ws.send(Message::text(json!({"op": 0, "d": hello}).to_string())).await.ok()?;
    let mut identified = false;
    loop {
        let Message::Text(text) = ws.next().await?.ok()? else { continue };
        let message: Value = serde_json::from_str(&text).unwrap();
        let data = &message["d"];
        let reply = match message["op"].as_u64().unwrap() {
            1 if data["authentication"].as_str() != expected.as_deref() => {
                let frame = CloseFrame { code: CloseCode::from(4009), reason: "Authentication failed.".into() };
                ws.close(Some(frame)).await.ok()?;
                while ws.next().await?.is_ok() {}
                return None;
            }
            1 => {
                assert_eq!((&data["rpcVersion"], &data["eventSubscriptions"]), (&json!(1), &json!(0)));
                identified = true;
                json!({"op": 2, "d": {"negotiatedRpcVersion": 1}})
            }
            6 if identified => {
                // Neither an event nor another request's answer may be taken for this one.
                let event = json!({"op": 5, "d": {"eventType": "ExitStarted", "eventIntent": 1}});
                let other =
                    json!({"op": 7, "d": {"requestId": "other", "requestStatus": {"result": false, "code": 600}}});
                for noise in [event, other] {
                    ws.send(Message::text(noise.to_string())).await.ok()?;
                }
                json!({"op": 7, "d": studio.lock().unwrap().answer(data)})
            }
            8 if identified => {
                let requests = data["requests"].as_array().unwrap();
                let results: Vec<Value> = {
                    let mut studio = studio.lock().unwrap();
                    requests.iter().map(|r| studio.answer(r)).collect()
                };
                json!({"op": 9, "d": {"requestId": data["requestId"], "results": results}})
            }
            other => panic!("unexpected message {other}"),
        };
        ws.send(Message::text(reply.to_string())).await.ok()?;
    }
}

impl FakeObs {
    async fn start(password: Option<&'static str>) -> Self {
        let item = |id, source| Item { id, source, enabled: true };
        let studio = Arc::new(Mutex::new(Studio {
            scenes: vec![
                (" Pausa ", vec![item(1, "Tela")]),
                ("Jogo", vec![item(1, "Webcam"), item(2, "Tela"), item(3, "Webcam")]),
            ],
            scene: "Jogo".into(),
            inputs: vec![("Mic", Some(false)), ("Texto", None), ("Desktop", Some(true))],
            recording: false,
            paused: false,
            streaming: false,
            camera: Some(false),
            replay: true,
            ready: true,
            done: Vec::new(),
        }));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let shared = studio.clone();
        let task = tokio::spawn(async move {
            let mut clients = JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                clients.spawn(serve_client(stream, password, shared.clone()));
            }
        });
        FakeObs { port, studio, task }
    }

    fn change(&self, change: impl FnOnce(&mut Studio)) {
        change(&mut self.studio.lock().unwrap());
    }

    fn done(&self) -> Vec<String> {
        std::mem::take(&mut self.studio.lock().unwrap().done)
    }
}

impl Setup {
    fn write_obs(&self, file: &str, text: &str) {
        let config = match std::env::consts::OS {
            "macos" => "Library/Application Support",
            "windows" => "AppData/Roaming",
            _ => ".config",
        };
        let path = self.dir.join("home").join(config).join("obs-studio").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn configure_obs(&self, enabled: bool, port: u16, password: &str) {
        let settings =
            json!({"server_enabled": enabled, "server_port": port, "auth_required": true, "server_password": password});
        self.write_obs("plugin_config/obs-websocket/config.json", &settings.to_string());
    }

    /// Runs one step and returns the error message, if any. The password must never be in it.
    async fn obs_step(&self, token: &str, command: &str, target: &str) -> std::result::Result<(), String> {
        let step = json!({"type": "obs", "value": command, "extra": target});
        outcome(self.call(token, "POST", "/deck/run", json!({ "actions": [step] })).await).map(|_| ())
    }

    async fn obs(&self, token: &str) -> std::result::Result<Value, String> {
        outcome(self.call(token, "GET", "/obs", json!({})).await)
    }

    async fn phone(&self, token: &str) -> Phone {
        let url = format!("ws://127.0.0.1:{}/ws?token={token}", self.port);
        Phone(tokio_tungstenite::connect_async(&url).await.unwrap().0)
    }
}

fn outcome((status, reply): (u16, Value)) -> std::result::Result<Value, String> {
    assert!(!reply.to_string().contains(PASSWORD), "the password leaked");
    if status == 200 {
        Ok(reply)
    } else {
        Err(reply["message"].as_str().unwrap().into())
    }
}

struct Phone(tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>);

impl Phone {
    async fn next_obs(&mut self) -> Value {
        loop {
            let message = tokio::time::timeout(Duration::from_secs(10), self.0.next()).await.expect("message in time");
            let Message::Text(text) = message.unwrap().unwrap() else { continue };
            assert!(!text.contains(PASSWORD), "the password leaked");
            let message: Value = serde_json::from_str(&text).unwrap();
            if message["type"] == "obs" {
                assert_eq!(message["ok"], true);
                return message;
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn obs_state_and_every_command() {
    let s = start().await;
    let token = s.pair().await;
    let obs = FakeObs::start(Some(PASSWORD)).await;
    s.configure_obs(true, obs.port, PASSWORD);
    assert_eq!(s.raw("GET", "/obs", "Host: x\r\n", "").await.0, 401);
    let features = s.local("GET", "/health").await.1["features"].clone();
    assert!(features.as_array().unwrap().contains(&json!("obs")));

    let expected = json!({
        "scenes": ["Jogo", " Pausa "], "scene": "Jogo", "sources": ["Tela", "Webcam"],
        "inputs": [{"name": "Desktop", "muted": true}, {"name": "Mic", "muted": false}],
        "recording": false, "recordingPaused": false, "streaming": false, "virtualCamera": false
    });
    assert_eq!(s.obs(&token).await.unwrap(), expected);
    obs.change(|o| o.camera = None);
    assert_eq!(s.obs(&token).await.unwrap(), expected, "a computer without virtual camera");
    obs.change(|o| o.camera = Some(false));

    for (command, target, request) in [
        ("scene", " Pausa ", r#"SetCurrentProgramScene {"sceneName":" Pausa "}"#),
        ("scene", "Jogo", r#"SetCurrentProgramScene {"sceneName":"Jogo"}"#),
        ("mute", "Mic", r#"ToggleInputMute {"inputName":"Mic"}"#),
        ("record", "", "ToggleRecord null"),
        ("record_pause", "", "ToggleRecordPause null"),
        ("stream", "", "ToggleStream null"),
        ("virtual_camera", "", "ToggleVirtualCam null"),
        ("replay_save", "", "SaveReplayBuffer null"),
    ] {
        assert_eq!(s.obs_step(&token, command, target).await, Ok(()), "{command}");
        assert_eq!(obs.done(), [request]);
    }
    let now = s.obs(&token).await.unwrap();
    for field in ["recording", "recordingPaused", "streaming", "virtualCamera"] {
        assert_eq!(now[field], true, "{field}");
    }
    assert_eq!(now["inputs"][1], json!({"name": "Mic", "muted": true}));

    // Both copies follow each other, in the scene on air only.
    obs.change(|o| o.scenes[1].1[0].enabled = false);
    for shown in [false, true] {
        assert_eq!(s.obs_step(&token, "source", "Webcam").await, Ok(()));
        let scenes = &obs.studio.lock().unwrap().scenes;
        assert_eq!(scenes[1].1.iter().map(|i| i.enabled).collect::<Vec<_>>(), [shown, true, shown]);
        assert!(scenes[0].1[0].enabled);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn obs_errors_say_what_to_do() {
    let s = start().await;
    let token = s.pair().await;
    let obs = FakeObs::start(Some(PASSWORD)).await;
    let step = |command: &'static str, target: &'static str| {
        let (s, token) = (&s, &token);
        async move { s.obs_step(token, command, target).await.expect_err(command) }
    };
    assert!(step("record", "").await.contains("OBS não encontrado"));
    s.configure_obs(false, obs.port, PASSWORD);
    assert!(step("record", "").await.contains("Ativar servidor WebSocket"));
    assert!(s.obs(&token).await.unwrap_err().contains("Ativar servidor WebSocket"));
    s.configure_obs(true, obs.port, "outra");
    assert!(step("record", "").await.contains("senha"));
    let unused = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    s.configure_obs(true, unused, PASSWORD);
    assert!(step("record", "").await.contains("fechado"));

    s.configure_obs(true, obs.port, PASSWORD);
    obs.change(|o| {
        o.replay = false;
        o.camera = None;
    });
    for (command, target, expected) in [
        ("scene", "Pausa", "A cena “Pausa” não existe"),
        ("mute", "Nada", "O som “Nada” não existe"),
        ("mute", "Texto", "não tem som"),
        ("source", "Nada", "não está na cena atual"),
        ("record_pause", "", "não está gravando"),
        ("replay_save", "", "Inicie o buffer de replay"),
        ("virtual_camera", "", "câmera virtual"),
    ] {
        let message = step(command, target).await;
        assert!(message.contains(expected), "{command}: {message}");
    }
    obs.change(|o| o.ready = false);
    assert!(step("source", "Webcam").await.contains("carregando"));
    assert!(s.obs(&token).await.unwrap_err().contains("carregando"));
    obs.change(|o| o.ready = true);

    // Refused before the first step runs, or stopped at the step that failed.
    obs.done();
    let run = |steps: Value| s.call(&token, "POST", "/deck/run", json!({ "actions": steps }));
    let record = json!({"type": "obs", "value": "record"});
    for bad in [json!({"type": "obs", "value": "explode"}), json!({"type": "obs", "value": "scene"})] {
        assert_eq!(run(json!([record, bad])).await.0, 500);
    }
    assert!(obs.done().is_empty(), "an invalid key does nothing");
    let missing = json!({"type": "obs", "value": "scene", "extra": "Nada"});
    assert_eq!(run(json!([record, missing, {"type": "keys", "value": "a"}])).await.0, 500);
    assert!(obs.studio.lock().unwrap().recording && s.log.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn obs_without_password_and_with_the_older_settings_file() {
    let s = start().await;
    let token = s.pair().await;
    let (open, protected) = (FakeObs::start(None).await, FakeObs::start(Some(PASSWORD)).await);
    let ini = format!(
        "\u{feff}[General]\nPre19Defaults=false\n\n[OBSWebSocket]\nServerEnabled=true\nServerPort={}\nAuthRequired=true\nServerPassword={PASSWORD}\n",
        protected.port
    );
    s.write_obs("global.ini", &ini);
    assert_eq!(s.obs_step(&token, "record", "").await, Ok(()));
    assert_eq!(protected.done(), ["ToggleRecord null"]);
    s.configure_obs(true, open.port, "");
    assert_eq!(s.obs_step(&token, "stream", "").await, Ok(()));
    assert_eq!(open.done(), ["ToggleStream null"], "the newer file wins");
}

#[tokio::test(flavor = "multi_thread")]
async fn obs_changes_reach_connected_phones() {
    let s = start().await;
    let token = s.pair().await;
    let obs = FakeObs::start(Some(PASSWORD)).await;
    s.configure_obs(true, obs.port, PASSWORD);

    let mut phone = s.phone(&token).await;
    let first = phone.next_obs().await;
    assert_eq!((&first["obs"]["scene"], &first["obs"]["recording"]), (&json!("Jogo"), &json!(false)));
    assert!(first["obs"].get("sources").is_none(), "absent values are omitted, not null");
    let mut second = s.phone(&token).await;
    assert_eq!(second.next_obs().await, first, "known state follows the greeting");

    assert_eq!(s.obs_step(&token, "record", "").await, Ok(()));
    assert_eq!(phone.next_obs().await["obs"]["recording"], true);
    // While the scene collection changes, the last state stays.
    obs.change(|o| o.ready = false);
    assert!(s.obs_step(&token, "record", "").await.is_err());
    obs.change(|o| {
        o.ready = true;
        o.scene = " Pausa ".into();
        o.inputs.clear();
    });
    let changed = phone.next_obs().await;
    assert_eq!((&changed["obs"]["scene"], &changed["obs"]["inputs"]), (&json!(" Pausa "), &json!([])));

    drop(obs);
    assert!(phone.next_obs().await.get("obs").is_none());
    let error = s.obs_step(&token, "record", "").await.unwrap_err();
    assert!(error.contains("fechado"), "{error}");

    // The next message is the new OBS: its absence was announced only once.
    let reopened = FakeObs::start(None).await;
    reopened.change(|o| o.streaming = true);
    s.configure_obs(true, reopened.port, PASSWORD);
    assert_eq!(s.obs_step(&token, "mute", "Mic").await, Ok(()));
    assert_eq!(phone.next_obs().await["obs"]["streaming"], true);
}
