//! OBS Studio through its own WebSocket server (obs-websocket 5, part of OBS since version 28).
//! Port and password come from OBS's settings file, so the user has nothing to type. The password
//! never leaves this module.
use crate::logging::log;
use crate::model::{Obs, ObsInput};
use crate::Result;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tungstenite::{Message, WebSocket};

const TIMEOUT: Duration = Duration::from_secs(3);
const REFRESH_INTERVAL: Duration = Duration::from_secs(1);
const RETRY_INTERVAL: Duration = Duration::from_secs(5);
/// OBS may show a notification for each refused password, so insisting would annoy the user.
const REFUSED_INTERVAL: Duration = Duration::from_secs(60);

const NOT_FOUND: &str = "OBS não encontrado neste computador. Instale o OBS 28 ou mais novo e abra-o uma vez.";
const DISABLED: &str =
    "Ligue o controle no OBS: menu Ferramentas > Configurações do servidor WebSocket > Ativar servidor WebSocket.";
const CLOSED: &str = "O OBS está fechado. Abra o OBS no computador e tente de novo.";
const NO_ANSWER: &str = "O OBS não respondeu. Confira se ele está aberto e tente de novo.";
/// The command was sent and may have worked: repeating a toggle would undo it.
const UNKNOWN_RESULT: &str = "O OBS não respondeu a tempo. Confira nele se funcionou antes de repetir.";
const WRONG_PASSWORD: &str = "O OBS recusou a senha. Feche e abra o OBS e tente de novo.";
const NOT_READY: &str = "O OBS ainda está carregando. Tente de novo em instantes.";

// Message types and status codes of the obs-websocket protocol.
const HELLO: u64 = 0;
const IDENTIFY: u64 = 1;
const IDENTIFIED: u64 = 2;
const REQUEST: u64 = 6;
const BATCH: u64 = 8;
const CLOSE_WRONG_PASSWORD: u16 = 4009;
const SUCCESS: u64 = 100;
const OBS_NOT_READY: u64 = 207;
const NOT_RUNNING: u64 = 501;
const NO_SUCH_NAME: u64 = 600;
const WRONG_KIND: u64 = 602;
const UNAVAILABLE: u64 = 604;

struct Settings {
    enabled: bool,
    port: u16,
    password: String,
}

/// Folders that may hold `obs-studio`. `config` is the system's configuration folder when it is
/// not the usual one inside `home`.
pub fn config_dirs(os: &str, home: &Path, config: Option<PathBuf>) -> Vec<PathBuf> {
    let usual = |path: &str| config.clone().unwrap_or_else(|| home.join(path));
    match os {
        "macos" => vec![usual("Library/Application Support")],
        "windows" => vec![usual("AppData/Roaming")],
        _ => vec![
            usual(".config"),
            home.join(".var/app/com.obsproject.Studio/config"),
            home.join("snap/obs-studio/current/.config"),
        ],
    }
}

/// The configuration folder this system names in the environment, if any.
pub fn system_config_dir() -> Option<PathBuf> {
    let key = match std::env::consts::OS {
        "windows" => "APPDATA",
        "linux" => "XDG_CONFIG_HOME",
        _ => return None,
    };
    std::env::var_os(key).map(PathBuf::from).filter(|p| p.is_absolute())
}

fn read_settings(dir: &Path) -> Option<Settings> {
    let dir = dir.join("obs-studio");
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
    match read("plugin_config/obs-websocket/config.json") {
        Some(text) => {
            let value: Value = serde_json::from_str(&text).unwrap_or_default();
            Some(Settings {
                enabled: value["server_enabled"] == true,
                port: value["server_port"].as_u64().and_then(|p| p.try_into().ok()).unwrap_or(4455),
                password: value["server_password"].as_str().unwrap_or_default().into(),
            })
        }
        None => parse_ini(&read("global.ini")?),
    }
}

/// OBS 28 to 30 kept the same settings in `global.ini`.
fn parse_ini(text: &str) -> Option<Settings> {
    let mut section = text.lines().skip_while(|l| l.trim_start_matches('\u{feff}') != "[OBSWebSocket]");
    section.next()?;
    let mut settings = Settings { enabled: false, port: 4455, password: String::new() };
    for (key, value) in section.take_while(|l| !l.starts_with('[')).filter_map(|l| l.split_once('=')) {
        match key {
            "ServerEnabled" => settings.enabled = value == "true",
            "ServerPort" => settings.port = value.parse().unwrap_or(4455),
            // The only escape a one-line password can have.
            "ServerPassword" => settings.password = value.replace("\\\\", "\\"),
            _ => {}
        }
    }
    Some(settings)
}

/// Proof that the password is known, without sending it.
fn authentication(password: &str, salt: &str, challenge: &str) -> String {
    let hash = |text: String| STANDARD.encode(Sha256::digest(text));
    hash(hash(format!("{password}{salt}")) + challenge)
}

struct Connection {
    socket: WebSocket<TcpStream>,
    last_id: u64,
}

impl Connection {
    fn open(settings: &Settings) -> Result<Self> {
        let stream =
            TcpStream::connect_timeout(&([127, 0, 0, 1], settings.port).into(), TIMEOUT).map_err(|_| CLOSED)?;
        let ready = stream.set_read_timeout(Some(TIMEOUT)).and(stream.set_write_timeout(Some(TIMEOUT)));
        ready.and(stream.set_nodelay(true)).map_err(|_| NO_ANSWER)?;
        let url = format!("ws://127.0.0.1:{}", settings.port);
        let (socket, _) = tungstenite::client(url, stream).map_err(|_| NO_ANSWER)?;
        let mut connection = Connection { socket, last_id: 0 };
        let hello = connection.receive(|op, _| op == HELLO)?;
        let mut identify = json!({ "rpcVersion": 1, "eventSubscriptions": 0 });
        if let (Some(salt), Some(challenge)) =
            (hello["authentication"]["salt"].as_str(), hello["authentication"]["challenge"].as_str())
        {
            identify["authentication"] = authentication(&settings.password, salt, challenge).into();
        }
        connection.send(IDENTIFY, identify)?;
        connection.receive(|op, _| op == IDENTIFIED)?;
        Ok(connection)
    }

    fn send(&mut self, op: u64, data: Value) -> Result<()> {
        let message = Message::text(json!({ "op": op, "d": data }).to_string());
        self.socket.send(message).map_err(|_| NO_ANSWER.into())
    }

    /// Waits for one message and ignores the others.
    fn receive(&mut self, wanted: impl Fn(u64, &Value) -> bool) -> Result<Value> {
        let deadline = Instant::now() + TIMEOUT;
        while Instant::now() < deadline {
            match self.socket.read().map_err(|_| NO_ANSWER)? {
                Message::Text(text) => {
                    let mut message: Value = serde_json::from_str(&text).map_err(|_| NO_ANSWER)?;
                    let data = message.get_mut("d").map(Value::take).unwrap_or_default();
                    if message["op"].as_u64().is_some_and(|op| wanted(op, &data)) {
                        return Ok(data);
                    }
                }
                Message::Close(Some(frame)) if u16::from(frame.code) == CLOSE_WRONG_PASSWORD => {
                    return Err(WRONG_PASSWORD.into())
                }
                _ => {}
            }
        }
        Err(NO_ANSWER.into())
    }

    fn exchange(&mut self, op: u64, mut data: Value) -> Result<Value> {
        self.last_id += 1;
        let id = self.last_id.to_string();
        data["requestId"] = id.as_str().into();
        self.send(op, data)?;
        self.receive(|reply, data| reply == op + 1 && data["requestId"] == id.as_str())
    }

    /// The status code and the data of one answer.
    fn outcome(mut answer: Value) -> Result<(u64, Value)> {
        match answer["requestStatus"]["code"].as_u64() {
            Some(OBS_NOT_READY) => Err(NOT_READY.into()),
            Some(code) => Ok((code, answer["responseData"].take())),
            None => Err(NO_ANSWER.into()),
        }
    }

    fn request(&mut self, kind: &str, data: Value) -> Result<(u64, Value)> {
        Self::outcome(self.exchange(REQUEST, json!({ "requestType": kind, "requestData": data }))?)
    }

    /// Several requests in one message, answered in the same order.
    fn batch(&mut self, requests: Vec<Value>) -> Result<Vec<(u64, Value)>> {
        let count = requests.len();
        if count == 0 {
            return Ok(Vec::new());
        }
        let mut reply = self.exchange(BATCH, json!({ "haltOnFailure": false, "requests": requests }))?;
        let Value::Array(answers) = reply["results"].take() else { return Err(NO_ANSWER.into()) };
        if answers.len() != count {
            return Err(NO_ANSWER.into());
        }
        answers.into_iter().map(Self::outcome).collect()
    }

    fn state(&mut self, with_sources: bool) -> Result<Obs> {
        let kinds = ["GetSceneList", "GetInputList", "GetRecordStatus", "GetStreamStatus", "GetVirtualCamStatus"];
        let general = self.batch(kinds.map(|kind| json!({ "requestType": kind })).to_vec())?;
        let [scenes, inputs, record, stream, camera] = [0, 1, 2, 3, 4].map(|n| &general[n].1);
        let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
        let name = |value: &Value| value.as_str().map(String::from);

        let mut order = list(&scenes["scenes"]);
        order.sort_by_key(|s| std::cmp::Reverse(s["sceneIndex"].as_i64()));
        let scene_names: Vec<String> = order.iter().filter_map(|s| name(&s["sceneName"])).collect();
        let mut input_names: Vec<String> =
            list(&inputs["inputs"]).iter().filter_map(|i| name(&i["inputName"])).collect();
        // OBS lists inputs in no particular order.
        input_names.sort_by_key(|n| n.to_lowercase());

        let mutes = input_names.iter().map(|n| json!({"requestType":"GetInputMute","requestData":{"inputName":n}}));
        let mutes = self.batch(mutes.collect())?;
        let sources = if with_sources {
            let items =
                scene_names.iter().map(|n| json!({"requestType":"GetSceneItemList","requestData":{"sceneName":n}}));
            let items = self.batch(items.collect())?;
            let names: BTreeSet<String> = items
                .iter()
                .flat_map(|(_, data)| list(&data["sceneItems"]))
                .filter_map(|item| name(&item["sourceName"]))
                .collect();
            Some(names.into_iter().collect())
        } else {
            None
        };
        Ok(Obs {
            scene: name(&scenes["currentProgramSceneName"]),
            scenes: scene_names,
            sources,
            // Inputs without audio have no mute state.
            inputs: input_names
                .into_iter()
                .zip(mutes)
                .filter_map(|(name, (_, data))| Some(ObsInput { name, muted: data["inputMuted"].as_bool()? }))
                .collect(),
            recording: record["outputActive"] == true,
            recording_paused: record["outputPaused"] == true,
            streaming: stream["outputActive"] == true,
            virtual_camera: camera["outputActive"] == true,
        })
    }

    fn run(&mut self, command: &str, target: &str) -> Result<()> {
        let (kind, data) = match command {
            "scene" => ("SetCurrentProgramScene", json!({ "sceneName": target })),
            "mute" => ("ToggleInputMute", json!({ "inputName": target })),
            "source" => return self.toggle_source(target),
            "record" => ("ToggleRecord", Value::Null),
            "record_pause" => {
                // OBS accepts this without a recording and does nothing.
                if self.request("GetRecordStatus", Value::Null)?.1["outputActive"] != true {
                    return Err("O OBS não está gravando.".into());
                }
                ("ToggleRecordPause", Value::Null)
            }
            "stream" => ("ToggleStream", Value::Null),
            "virtual_camera" => ("ToggleVirtualCam", Value::Null),
            _ => ("SaveReplayBuffer", Value::Null),
        };
        let answer = self.request(kind, data);
        let (code, _) = answer.map_err(|e| if e == NO_ANSWER { UNKNOWN_RESULT.into() } else { e })?;
        match (command, code) {
            (_, SUCCESS) => Ok(()),
            ("scene", NO_SUCH_NAME | WRONG_KIND) => {
                Err(format!("A cena “{target}” não existe mais no OBS. Edite a tecla."))
            }
            ("mute", NO_SUCH_NAME | WRONG_KIND) => {
                Err(format!("O som “{target}” não existe mais no OBS. Edite a tecla."))
            }
            ("mute", UNAVAILABLE) => Err(format!("“{target}” não tem som no OBS. Edite a tecla.")),
            ("replay_save", NOT_RUNNING | UNAVAILABLE) => {
                Err("O buffer de replay está parado. Inicie o buffer de replay no OBS e tente de novo.".into())
            }
            ("virtual_camera", UNAVAILABLE) => Err("A câmera virtual não está disponível no OBS.".into()),
            _ => Err(refused(code)),
        }
    }

    /// Shows or hides a source in the scene on air.
    fn toggle_source(&mut self, target: &str) -> Result<()> {
        let scenes = self.request("GetSceneList", Value::Null)?.1;
        let scene = scenes["currentProgramSceneName"].as_str().ok_or(NOT_READY)?;
        let items = self.request("GetSceneItemList", json!({ "sceneName": scene }))?.1;
        let mut items = items["sceneItems"].as_array().cloned().unwrap_or_default();
        items.retain(|item| item["sourceName"] == target);
        if items.is_empty() {
            return Err(format!("A fonte “{target}” não está na cena atual do OBS (“{scene}”)."));
        }
        // The same source can be in a scene more than once: its copies follow each other.
        let show = !items.iter().any(|item| item["sceneItemEnabled"] == true);
        for item in items {
            let data = json!({ "sceneName": scene, "sceneItemId": item["sceneItemId"], "sceneItemEnabled": show });
            let (code, _) = self.request("SetSceneItemEnabled", data)?;
            if code != SUCCESS {
                return Err(refused(code));
            }
        }
        Ok(())
    }
}

fn refused(code: u64) -> String {
    format!("O OBS não aceitou o comando (código {code}).")
}

/// What can be known about a deck step before running it.
pub fn check(command: &str, target: &str) -> Result<()> {
    match command {
        "scene" | "mute" | "source" if target.is_empty() => Err("Ação incompleta. Edite a tecla.".into()),
        "scene" | "mute" | "source" | "record" | "record_pause" | "stream" | "virtual_camera" | "replay_save" => Ok(()),
        _ => Err("Ação do OBS desconhecida. Atualize o Control Desk no computador.".into()),
    }
}

pub struct ObsControl {
    config_dirs: Vec<PathBuf>,
    /// Showing or hiding a source reads before it writes, so commands do not overlap.
    one_at_a_time: Mutex<()>,
    /// Kept up to date only while a phone listens. `None` when OBS cannot be reached.
    pub state: watch::Sender<Option<Obs>>,
    refresh: Mutex<Option<Sender<()>>>,
}

impl ObsControl {
    pub fn new(config_dirs: Vec<PathBuf>) -> Arc<Self> {
        Arc::new(ObsControl {
            config_dirs,
            one_at_a_time: Mutex::default(),
            state: watch::channel(None).0,
            refresh: Mutex::default(),
        })
    }

    /// The settings are read every time because the user may change them at any moment.
    fn connect(&self) -> Result<Connection> {
        let found: Vec<Settings> = self.config_dirs.iter().filter_map(|dir| read_settings(dir)).collect();
        let mut error = if found.is_empty() { NOT_FOUND } else { DISABLED }.to_string();
        // More than one OBS may be installed on Linux; the one that is open answers.
        for (n, settings) in found.iter().filter(|s| s.enabled).enumerate() {
            match Connection::open(settings) {
                Ok(connection) => return Ok(connection),
                Err(e) if n == 0 => error = e,
                Err(_) => {}
            }
        }
        Err(error)
    }

    pub fn snapshot(&self) -> Result<Obs> {
        self.connect()?.state(true)
    }

    pub fn run(&self, command: &str, target: &str) -> Result<()> {
        let _guard = self.one_at_a_time.lock().unwrap();
        let result = self.connect().and_then(|mut connection| connection.run(command, target));
        self.nudge();
        result
    }

    /// Asks for a fresh state now: a phone has just arrived or something was changed.
    pub fn nudge(&self) {
        if let Some(sender) = self.refresh.lock().unwrap().as_ref() {
            let _ = sender.send(());
        }
    }

    pub fn start_watching(self: &Arc<Self>) {
        let (sender, receiver) = channel();
        *self.refresh.lock().unwrap() = Some(sender);
        let control = Arc::downgrade(self);
        std::thread::spawn(move || {
            let mut connection = None;
            let mut last_error = String::new();
            // Without phones there is nothing to do until `nudge`.
            let mut wait = None;
            loop {
                let woken = match wait {
                    Some(time) => receiver.recv_timeout(time),
                    None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
                };
                if let Err(RecvTimeoutError::Disconnected) = woken {
                    return;
                }
                while receiver.try_recv().is_ok() {}
                let Some(control) = control.upgrade() else { return };
                wait = if control.state.receiver_count() == 0 {
                    connection = None;
                    control.publish(None);
                    None
                } else {
                    Some(control.update(&mut connection, &mut last_error))
                };
            }
        });
    }

    /// Publishes the current state and returns how long to wait before the next time.
    fn update(&self, connection: &mut Option<Connection>, last_error: &mut String) -> Duration {
        let open = match connection.take() {
            Some(open) => Ok(open),
            None => self.connect(),
        };
        let result = open.and_then(|mut open| {
            let state = open.state(false);
            // Still loading or changing the scene collection: the connection is good.
            if state.is_ok() || state.as_ref().is_err_and(|e| e == NOT_READY) {
                *connection = Some(open);
            }
            state
        });
        match result {
            Ok(state) => {
                self.publish(Some(state));
                last_error.clear();
                REFRESH_INTERVAL
            }
            Err(error) if error == NOT_READY => REFRESH_INTERVAL,
            Err(error) => {
                self.publish(None);
                let wait = if error == WRONG_PASSWORD { REFUSED_INTERVAL } else { RETRY_INTERVAL };
                if error != *last_error {
                    log(&format!("[obs] {error}"));
                    *last_error = error;
                }
                wait
            }
        }
    }

    fn publish(&self, state: Option<Obs>) {
        self.state.send_if_modified(|current| {
            let changed = *current != state;
            *current = state;
            changed
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Expected value computed with Python's hashlib and base64.
    #[test]
    fn authentication_matches_the_protocol() {
        let expected = "R5T/fCN2DOO9G6ys1I+ynJzXVCFJrNZu0MRQ4P3tB+k=";
        assert_eq!(authentication("senha é \\ 1", "sal+/=", "desafio=="), expected);
    }

    #[test]
    fn settings_are_looked_for_where_each_system_keeps_them() {
        let home = Path::new("/h");
        let find = |os, config: Option<&str>| config_dirs(os, home, config.map(PathBuf::from));
        assert_eq!(find("macos", None), [home.join("Library/Application Support")]);
        assert_eq!(find("windows", None), [home.join("AppData/Roaming")]);
        assert_eq!(find("windows", Some("/roaming")), [Path::new("/roaming")]);
        let sandboxed =
            [home.join(".var/app/com.obsproject.Studio/config"), home.join("snap/obs-studio/current/.config")];
        assert_eq!(find("linux", None), [&[home.join(".config")], &sandboxed[..]].concat());
        assert_eq!(find("linux", Some("/xdg")), [&[PathBuf::from("/xdg")], &sandboxed[..]].concat());
    }

    #[test]
    fn global_ini_is_read_like_obs_does() {
        let text = "\u{feff}[General]\r\nServerPort=1\r\n\r\n[OBSWebSocket]\r\nServerEnabled=true\r\nServerPort=4460\r\nServerPassword= a=b\\\\c \r\n\r\n[Other]\r\nServerPort=2\r\n";
        let settings = parse_ini(text).unwrap();
        assert_eq!((settings.enabled, settings.port, settings.password.as_str()), (true, 4460, " a=b\\c "));
        assert!(parse_ini("[General]\nServerEnabled=true\n").is_none());
        let settings = parse_ini("[OBSWebSocket]\nFirstLoad=false").unwrap();
        assert_eq!((settings.enabled, settings.port), (false, 4455));
    }
}
