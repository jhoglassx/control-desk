//! Linux: X11 (EWMH) directly, GNOME on Wayland through a small shell extension.
//! Sound uses `pactl`, which talks to both PulseAudio and PipeWire (Ubuntu's default).
use super::{AudioAction, Platform};
use crate::keys::{Combo, Key, Modifier};
use crate::model::*;
use crate::{files, process, Result};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SHORT: Duration = Duration::from_secs(3);
const EXTENSION: &str = "control-desk@controldesk.com";

/// One window as either backend reports it, before it is matched to an installed application.
#[derive(serde::Deserialize, Default, Debug, Clone)]
struct RawWindow {
    id: String,
    pid: i32,
    title: String,
    app: String,
    desktop: Option<String>,
    active: bool,
    minimized: bool,
    monitor: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct DesktopEntry {
    path: String,
    name: String,
    exec: String,
    icon: String,
    wm_class: String,
    visible: bool,
}

pub struct Linux {
    wayland: bool,
    apps: Mutex<Option<(Instant, Vec<DesktopEntry>)>>,
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

fn data_dirs() -> Vec<PathBuf> {
    let home =
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| files::home().join(".local/share"));
    let system = env("XDG_DATA_DIRS");
    let system = if system.is_empty() { "/usr/local/share:/usr/share".into() } else { system };
    let mut dirs = vec![home.clone(), home.join("flatpak/exports/share")];
    dirs.extend(system.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    dirs.extend(["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop", "/usr/share"].map(PathBuf::from));
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

fn parse_desktop(path: &str, text: &str, locale: &str) -> Option<DesktopEntry> {
    let mut values: HashMap<&str, &str> = HashMap::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
        } else if let Some((key, value)) = line.split_once('=').filter(|_| inside) {
            values.entry(key.trim()).or_insert(value.trim());
        }
    }
    let get = |key: &str| values.get(key).copied().unwrap_or("");
    let language = locale.split(['_', '.']).next().unwrap_or("");
    let region = locale.split('.').next().unwrap_or("");
    let name = [format!("Name[{region}]"), format!("Name[{language}]"), "Name".into()]
        .iter()
        .find_map(|k| values.get(k.as_str()).copied())?;
    if get("Type") != "Application" || get("Hidden") == "true" {
        return None;
    }
    Some(DesktopEntry {
        path: path.into(),
        name: name.into(),
        exec: get("Exec").into(),
        icon: get("Icon").into(),
        wm_class: get("StartupWMClass").into(),
        visible: get("NoDisplay") != "true" && !get("Exec").is_empty(),
    })
}

fn desktop_id(path: &str) -> String {
    Path::new(path).file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// `Exec` program name, looking through wrappers such as `env` and snap's launcher.
fn program(exec: &str) -> String {
    let word = exec.split_whitespace().find(|w| *w != "env" && !w.contains('=')).unwrap_or("");
    word.trim_matches('"').rsplit('/').next().unwrap_or("").to_lowercase()
}

/// Matches a window class to its launcher, from the most to the least reliable clue.
fn match_entry<'a>(entries: &'a [DesktopEntry], class: &str, process: &str) -> Option<&'a DesktopEntry> {
    let class = class.to_lowercase();
    let process = process.to_lowercase();
    let named = |test: &dyn Fn(&DesktopEntry) -> bool| entries.iter().find(|e| test(e));
    if !class.is_empty() {
        let found = named(&|e| e.wm_class.to_lowercase() == class)
            .or_else(|| named(&|e| desktop_id(&e.path) == class))
            .or_else(|| named(&|e| desktop_id(&e.path).rsplit(['.', '_']).next() == Some(class.as_str())))
            .or_else(|| named(&|e| program(&e.exec) == class));
        if found.is_some() {
            return found;
        }
    }
    if process.is_empty() {
        None
    } else {
        named(&|e| program(&e.exec) == process)
    }
}

impl Linux {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let wayland = env("XDG_SESSION_TYPE") == "wayland" || !env("WAYLAND_DISPLAY").is_empty();
        Linux { wayland, apps: Mutex::default() }
    }

    fn entries(&self) -> Vec<DesktopEntry> {
        let mut cache = self.apps.lock().unwrap();
        if cache.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(20)) {
            let locale = env("LANG");
            let mut found: Vec<DesktopEntry> = Vec::new();
            for dir in data_dirs() {
                let Ok(list) = std::fs::read_dir(dir.join("applications")) else { continue };
                for path in list.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")) {
                    let text = std::fs::read(&path).unwrap_or_default();
                    let path = path.to_string_lossy();
                    // An entry in an earlier directory overrides one with the same ID.
                    if found.iter().any(|e| desktop_id(&e.path) == desktop_id(&path)) {
                        continue;
                    }
                    found.extend(parse_desktop(&path, &String::from_utf8_lossy(&text), &locale));
                }
            }
            *cache = Some((Instant::now(), found));
        }
        cache.as_ref().unwrap().1.clone()
    }

    fn raw_windows(&self) -> Result<Vec<RawWindow>> {
        if self.wayland {
            let text: String = gnome("List", &())?;
            serde_json::from_str(&text).map_err(|_| "Resposta inválida da extensão do GNOME".into())
        } else {
            x11::windows()
        }
    }
}

/// Calls the extension over the session bus.
fn gnome<A, R>(method: &str, arguments: &A) -> Result<R>
where
    A: serde::Serialize + zbus::zvariant::DynamicType,
    R: serde::de::DeserializeOwned + zbus::zvariant::Type,
{
    static BUS: Mutex<Option<zbus::blocking::Connection>> = Mutex::new(None);
    let bus = {
        let mut cached = BUS.lock().unwrap();
        if cached.is_none() {
            let connection = zbus::blocking::connection::Builder::session()
                .and_then(|b| b.method_timeout(SHORT).build())
                .map_err(|_| "Sessão gráfica indisponível")?;
            *cached = Some(connection);
        }
        cached.clone().unwrap()
    };
    let name = "com.controldesk.Shell";
    let reply = bus.call_method(Some(name), "/com/controldesk/Shell", Some(name), method, arguments);
    let reply = reply.map_err(|_| "A extensão Control Desk do GNOME não está ativa. Abra a configuração do agente.")?;
    reply.body().deserialize::<R>().map_err(|e| e.to_string())
}

fn gnome_version() -> Option<u32> {
    let text = process::run("gnome-shell", &["--version"], SHORT).ok()?;
    text.split_whitespace().last()?.split('.').next()?.parse().ok()
}

/// GNOME 45 changed how extensions are loaded; the body is the same.
fn extension_files(version: u32) -> [(&'static str, String); 2] {
    let body = include_str!("../../assets/gnome-extension.js");
    let script = if version >= 45 {
        let imports =
            ["Clutter", "Gio", "GLib", "Meta", "Shell"].map(|m| format!("import {m} from 'gi://{m}';\n")).concat();
        let main = "import * as Main from 'resource:///org/gnome/shell/ui/main.js';\n";
        format!("{imports}{main}\n{body}\nexport default Bridge;\n")
    } else {
        let imports = "const {Clutter, Gio, GLib, Meta, Shell} = imports.gi;\nconst Main = imports.ui.main;\n";
        format!("{imports}\n{body}\nfunction init() {{\n    return new Bridge();\n}}\n")
    };
    let metadata = serde_json::json!({
        "uuid": EXTENSION, "name": "Control Desk", "version": 1, "url": "https://github.com/jhoglassx/control-desk",
        "description": "Permite que o Control Desk liste e controle janelas.", "shell-version": [version.to_string()],
    });
    [("extension.js", script), ("metadata.json", metadata.to_string())]
}

impl Platform for Linux {
    fn os_name(&self) -> &'static str {
        "linux"
    }

    fn window_access(&self) -> Option<bool> {
        if self.wayland {
            Some(gnome::<_, String>("List", &()).is_ok())
        } else {
            Some(x11::available())
        }
    }

    fn request_window_access(&self) -> Result<String> {
        if !self.wayland {
            return Err("Não foi possível falar com o servidor X11 desta sessão".into());
        }
        if !env("XDG_CURRENT_DESKTOP").to_lowercase().contains("gnome") {
            return Err(
                "Este ambiente não permite controlar janelas. Na tela de login, escolha a opção com Xorg ou X11."
                    .into(),
            );
        }
        let version = gnome_version().ok_or("Não foi possível identificar a versão do GNOME")?;
        let base =
            std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| files::home().join(".local/share"));
        let dir = base.join("gnome-shell/extensions").join(EXTENSION);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for (name, text) in extension_files(version) {
            std::fs::write(dir.join(name), text).map_err(|e| e.to_string())?;
        }
        if process::run("gnome-extensions", &["enable", EXTENSION], SHORT).is_err() {
            // The running shell has not seen the new extension yet; enable it for the next login.
            let get = ["get", "org.gnome.shell", "enabled-extensions"];
            let current = parse_list(&process::run("gsettings", &get, SHORT)?);
            if !current.iter().any(|e| e == EXTENSION) {
                let all: Vec<String> =
                    current.iter().map(String::as_str).chain([EXTENSION]).map(|e| format!("'{e}'")).collect();
                let value = format!("[{}]", all.join(", "));
                process::run("gsettings", &["set", "org.gnome.shell", "enabled-extensions", &value], SHORT)?;
            }
        }
        if self.window_access() != Some(true) {
            // GNOME loads extensions at login. It asks the user before closing the session.
            let _ = process::spawn_detached(Command::new("gnome-session-quit").arg("--logout"));
        }
        Ok(String::new())
    }

    fn windows(&self) -> Result<Vec<App>> {
        let raw = match self.raw_windows() {
            Ok(raw) => raw,
            // Without the extension, pins, launching, audio and media still work.
            Err(_) if self.wayland => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let entries = self.entries();
        let mut counts: HashMap<i32, i32> = HashMap::new();
        for window in &raw {
            *counts.entry(window.pid).or_default() += 1;
        }
        let mut positions: HashMap<i32, i32> = HashMap::new();
        Ok(raw
            .into_iter()
            .map(|w| {
                let process = std::fs::read_link(format!("/proc/{}/exe", w.pid))
                    .ok()
                    .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .unwrap_or_default();
                let entry = match &w.desktop {
                    Some(path) => entries.iter().find(|e| e.path == *path),
                    None => match_entry(&entries, &w.app, &process),
                };
                let app_name = entry.map(|e| e.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| {
                    if w.app.is_empty() {
                        if process.is_empty() {
                            "Aplicativo".into()
                        } else {
                            process
                        }
                    } else {
                        w.app.clone()
                    }
                });
                let index = positions.entry(w.pid).and_modify(|i| *i += 1).or_insert(0);
                let title = Some(w.title).filter(|t| !t.is_empty());
                App {
                    name: match &title {
                        Some(t) if *t != app_name => format!("{app_name} · {t}"),
                        _ if w.minimized => format!("{app_name} · min"),
                        _ => app_name.clone(),
                    },
                    app_name,
                    pid: Some(w.pid).filter(|p| *p > 0),
                    window_title: title,
                    window_index: Some(*index),
                    ax_window_index: Some(*index + 1),
                    window_number: Some(*index + 1),
                    stable_window_id: Some(w.id),
                    window_count: counts.get(&w.pid).copied(),
                    is_active: w.active,
                    is_visible: true,
                    monitor_index: w.monitor.max(1),
                    dock_index: -1,
                    bundle_path: w.desktop.or_else(|| entry.map(|e| e.path.clone())),
                    ..Default::default()
                }
            })
            .collect())
    }

    fn pinned(&self) -> Vec<App> {
        let raw = process::run("gsettings", &["get", "org.gnome.shell", "favorite-apps"], SHORT).unwrap_or_default();
        let entries = self.entries();
        parse_list(&raw)
            .iter()
            .filter_map(|id| entries.iter().find(|e| desktop_id(&e.path) == desktop_id(id)))
            .map(|e| App {
                name: e.name.clone(),
                app_name: e.name.clone(),
                bundle_path: Some(e.path.clone()),
                dock_index: -1,
                ..Default::default()
            })
            .collect()
    }

    fn installed(&self) -> Vec<(String, String)> {
        self.entries().into_iter().filter(|e| e.visible).map(|e| (e.name, e.path)).collect()
    }

    fn icon(&self, path: &str) -> Option<Vec<u8>> {
        let entry = self.entries().into_iter().find(|e| e.path == path)?;
        render_icon(&find_icon(&entry.icon, &data_dirs())?)
    }

    fn focus_window(&self, window: &App) -> Result<()> {
        let id = window.stable_window_id.as_deref().unwrap_or("");
        if !self.wayland {
            return x11::focus(id);
        }
        if gnome::<_, bool>("Focus", &(id,))? {
            Ok(())
        } else {
            Err("A janela não está mais disponível. Atualize a lista.".into())
        }
    }

    fn close_window(&self, window: &App) -> Result<()> {
        let id = window.stable_window_id.as_deref().unwrap_or("");
        if !self.wayland {
            return x11::close(id);
        }
        if gnome::<_, bool>("Close", &(id,))? {
            Ok(())
        } else {
            Err("A janela não está mais disponível. Atualize a lista.".into())
        }
    }

    fn open_app(&self, target: &str, project: Option<&str>) -> Result<()> {
        let entries = self.entries();
        let wanted = target.to_lowercase();
        let entry = entries
            .iter()
            .find(|e| e.path == target)
            .or_else(|| entries.iter().find(|e| e.name.to_lowercase() == wanted))
            .or_else(|| entries.iter().find(|e| desktop_id(&e.path) == wanted.trim_end_matches(".desktop")))
            .or_else(|| match_entry(&entries, target, target));
        let mut command = Command::new("gio");
        match entry {
            Some(entry) => command.args(["launch", &entry.path]).args(project),
            None if Path::new(target).is_absolute() && Path::new(target).is_file() => {
                command = Command::new(target);
                command.args(project)
            }
            None => return Err("Aplicativo não encontrado. Atualize o atalho.".into()),
        };
        process::spawn_detached(&mut command)
    }

    fn quit_app(&self, app: &App) -> Result<()> {
        // Closing the window lets the application ask about unsaved work.
        if app.stable_window_id.is_some() {
            if app.pid.is_none() {
                return self.close_window(app);
            }
            let mut outcome = Ok(());
            for window in self.windows()?.iter().filter(|w| w.pid == app.pid) {
                outcome = outcome.and(self.close_window(window));
            }
            return outcome;
        }
        let pid = app.pid.filter(|p| *p > 1).ok_or("Aplicativo sem processo")?;
        process::run("kill", &["-TERM", &pid.to_string()], SHORT).map(|_| ())
    }

    fn open_url(&self, url: &str, browser: Option<&str>) -> Result<()> {
        let candidates: &[&str] = match browser {
            None => &[],
            Some("firefox") => &["firefox"],
            Some("edge") => &["microsoft-edge", "microsoft-edge-stable"],
            Some("safari") => return Err("O Safari só existe no Mac".into()),
            _ => &["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"],
        };
        let found = candidates.iter().find(|name| {
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|d| d.join(name).is_file())
        });
        if !candidates.is_empty() && found.is_none() {
            return Err("Este navegador não está instalado".into());
        }
        process::spawn_detached(Command::new(found.unwrap_or(&"xdg-open")).arg(url))
    }

    fn send_keys(&self, combo: &Combo) -> Result<()> {
        let mut symbols: Vec<u32> = combo
            .modifiers
            .iter()
            .map(|m| match m {
                Modifier::Shift => 0xffe1,
                Modifier::Ctrl => 0xffe3,
                Modifier::Alt => 0xffe9,
                Modifier::Meta => 0xffeb,
            })
            .collect();
        symbols.push(keysym(combo.key));
        if self.wayland {
            gnome::<_, bool>("Keys", &(symbols,)).map(|_| ())
        } else {
            x11::keys(&symbols)
        }
    }

    fn audio_devices(&self) -> Result<Vec<Device>> {
        let mut devices = Vec::new();
        for direction in ["sink", "source"] {
            let default = pactl(&[&format!("get-default-{direction}")])?;
            let raw = pactl(&["--format=json", "list", &format!("{direction}s")])?;
            devices.extend(parse_audio(&raw, direction, &default)?);
        }
        Ok(devices)
    }

    fn audio_action(&self, device: &Device, action: AudioAction) -> Result<()> {
        let direction = if device.kind == AUDIO_INPUT { "source" } else { "sink" };
        let name = device.id.strip_prefix(&format!("linux.pulse:{direction}:")).ok_or("Dispositivo inválido")?;
        if name.starts_with(['-', '@']) {
            return Err("Dispositivo inválido".into());
        }
        let (verb, value) = match action {
            AudioAction::Default => (format!("set-default-{direction}"), None),
            AudioAction::Muted(muted) => (format!("set-{direction}-mute"), Some((muted as u8).to_string())),
            AudioAction::Level(level) => (format!("set-{direction}-volume"), Some(format!("{level}%"))),
        };
        let mut args = vec![verb.as_str(), name];
        args.extend(value.as_deref());
        pactl(&args).map(|_| ())
    }

    fn cameras(&self) -> Result<Vec<Device>> {
        camera::list()
    }

    fn camera_action(&self, device: &Device, action: &str, value: Option<bool>) -> Result<()> {
        camera::act(device, action, value)
    }

    fn audio_interval(&self) -> Duration {
        Duration::from_secs(1) // each reading starts processes
    }
}

fn pactl(args: &[&str]) -> Result<String> {
    process::run("pactl", args, SHORT).map_err(|e| {
        if e.contains("os error 2") {
            "Instale o pacote pulseaudio-utils para controlar o áudio".into()
        } else {
            e
        }
    })
}

/// GVariant string list, e.g. `['a.desktop', 'b.desktop']`.
fn parse_list(raw: &str) -> Vec<String> {
    raw.split('\'').skip(1).step_by(2).map(String::from).collect()
}

fn parse_audio(raw: &str, direction: &str, default: &str) -> Result<Vec<Device>> {
    let rows: Vec<serde_json::Value> =
        serde_json::from_str(raw).map_err(|_| "Resposta inválida do servidor de áudio")?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            let name = row["name"].as_str()?;
            if direction == "source" && name.ends_with(".monitor") {
                return None;
            }
            let levels: Vec<i32> = row["volume"]
                .as_object()
                .into_iter()
                .flat_map(|channels| channels.values())
                .filter_map(|c| c["value_percent"].as_str()?.trim_end_matches('%').parse().ok())
                .collect();
            let average = levels.iter().sum::<i32>().checked_div(levels.len() as i32);
            Some(Device {
                id: format!("linux.pulse:{direction}:{name}"),
                name: row["description"].as_str().unwrap_or(name).into(),
                kind: if direction == "sink" { AUDIO_OUTPUT } else { AUDIO_INPUT }.into(),
                adapter: "linux.pulse".into(),
                capabilities: ["SET_DEFAULT", "SET_MUTED", "SET_LEVEL"].map(String::from).to_vec(),
                muted: row["mute"].as_bool(),
                level: average.map(|l| l.clamp(0, 100)),
                is_default: Some(name == default),
                ..Default::default()
            })
        })
        .collect())
}

fn find_icon(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    if name.starts_with('/') {
        return Some(PathBuf::from(name)).filter(|p| p.is_file());
    }
    let theme =
        process::run("gsettings", &["get", "org.gnome.desktop.interface", "icon-theme"], SHORT).unwrap_or_default();
    let theme = theme.trim_matches('\'').to_string();
    let mut themes = vec![theme.as_str(), "Yaru", "hicolor", "Adwaita", "breeze"];
    themes.retain(|t| !t.is_empty() && !t.contains('/'));
    let sizes = ["128x128", "96x96", "256x256", "scalable", "512x512", "64x64", "48x48"];
    for theme in themes {
        for dir in dirs {
            for size in sizes {
                for extension in ["png", "svg"] {
                    let path = dir.join(format!("icons/{theme}/{size}/apps/{name}.{extension}"));
                    if path.is_file() {
                        return Some(path);
                    }
                }
            }
        }
    }
    let pixmaps = Path::new("/usr/share/pixmaps");
    ["png", "svg"].iter().map(|e| pixmaps.join(format!("{name}.{e}"))).find(|p| p.is_file())
}

/// Every icon becomes a 72 px PNG; raster files go through the same renderer as SVG.
fn render_icon(path: &Path) -> Option<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    let data = std::fs::read(path).ok()?;
    let mut target = tiny_skia::Pixmap::new(72, 72)?;
    if data.starts_with(b"\x89PNG") {
        let source = tiny_skia::Pixmap::decode_png(&data).ok()?;
        let scale = 72.0 / source.width().max(source.height()) as f32;
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
        target.draw_pixmap(0, 0, source.as_ref(), &paint, tiny_skia::Transform::from_scale(scale, scale), None);
    } else {
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).ok()?;
        let scale = 72.0 / tree.size().width().max(tree.size().height());
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut target.as_mut());
    }
    target.encode_png().ok()
}

fn keysym(key: Key) -> u32 {
    match key {
        Key::Char(c) => c as u32,
        Key::Function(n) => 0xffbd + n as u32,
        Key::Enter => 0xff0d,
        Key::Escape => 0xff1b,
        Key::Tab => 0xff09,
        Key::Space => 0x20,
        Key::Backspace => 0xff08,
        Key::Delete => 0xffff,
        Key::Home => 0xff50,
        Key::Left => 0xff51,
        Key::Up => 0xff52,
        Key::Right => 0xff53,
        Key::Down => 0xff54,
        Key::PageUp => 0xff55,
        Key::PageDown => 0xff56,
        Key::End => 0xff57,
        Key::PlayPause => 0x1008_ff14,
        Key::PreviousTrack => 0x1008_ff16,
        Key::NextTrack => 0x1008_ff17,
    }
}

mod x11 {
    use super::{RawWindow, Result};
    use std::collections::HashMap;
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt as _;
    use x11rb::protocol::xproto::{
        Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, Window, KEY_PRESS_EVENT, KEY_RELEASE_EVENT,
    };
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;

    struct Display {
        connection: RustConnection,
        root: Window,
    }

    fn fail<E: std::fmt::Display>(error: E) -> String {
        format!("X11: {error}")
    }

    impl Display {
        fn open() -> Result<Self> {
            let (connection, screen) = x11rb::connect(None).map_err(fail)?;
            let root = connection.setup().roots[screen].root;
            Ok(Display { connection, root })
        }

        fn atom(&self, name: &str) -> Result<Atom> {
            Ok(self.connection.intern_atom(false, name.as_bytes()).map_err(fail)?.reply().map_err(fail)?.atom)
        }

        fn values(&self, window: Window, name: &str) -> Vec<u32> {
            let read = || {
                let property = self.atom(name).ok()?;
                let cookie = self.connection.get_property(false, window, property, AtomEnum::ANY, 0, 4096).ok()?;
                let reply = cookie.reply().ok()?;
                let values = reply.value32()?.collect();
                Some(values)
            };
            read().unwrap_or_default()
        }

        fn bytes(&self, window: Window, property: Atom) -> Vec<u8> {
            let cookie = self.connection.get_property(false, window, property, AtomEnum::ANY, 0, 4096);
            cookie.ok().and_then(|c| c.reply().ok()).map(|r| r.value).unwrap_or_default()
        }

        /// Window managers act on these root messages; source 2 means "a pager, on behalf of the user".
        fn request(&self, window: Window, name: &str, data: [u32; 5]) -> Result<()> {
            let event = ClientMessageEvent::new(32, window, self.atom(name)?, data);
            let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
            self.connection.send_event(false, self.root, mask, event).map_err(fail)?.check().map_err(fail)
        }

        fn existing(&self, id: &str) -> Result<Window> {
            let window = id.parse::<u32>().map_err(|_| "Janela inválida")?;
            if self.values(self.root, "_NET_CLIENT_LIST").contains(&window) {
                return Ok(window);
            }
            Err("A janela não está mais disponível. Atualize a lista.".into())
        }
    }

    pub fn available() -> bool {
        Display::open().is_ok_and(|d| !d.values(d.root, "_NET_SUPPORTED").is_empty())
    }

    pub fn windows() -> Result<Vec<RawWindow>> {
        let display = Display::open()?;
        let active = display.values(display.root, "_NET_ACTIVE_WINDOW").first().copied();
        let title_atom = display.atom("_NET_WM_NAME")?;
        let skip = display.atom("_NET_WM_STATE_SKIP_TASKBAR")?;
        let hidden = display.atom("_NET_WM_STATE_HIDDEN")?;
        let kinds: Vec<Atom> = ["DOCK", "DESKTOP", "SPLASH", "MENU", "TOOLBAR"]
            .iter()
            .map(|k| display.atom(&format!("_NET_WM_WINDOW_TYPE_{k}")))
            .collect::<Result<_>>()?;
        let monitors = display.connection.randr_get_monitors(display.root, true).ok().and_then(|c| c.reply().ok());
        let monitors = monitors.map(|m| m.monitors).unwrap_or_default();
        let mut rows = Vec::new();
        for window in display.values(display.root, "_NET_CLIENT_LIST") {
            let state = display.values(window, "_NET_WM_STATE");
            let kind = display.values(window, "_NET_WM_WINDOW_TYPE");
            if state.contains(&skip) || kind.iter().any(|k| kinds.contains(k)) {
                continue;
            }
            let mut title = display.bytes(window, title_atom);
            if title.is_empty() {
                title = display.bytes(window, AtomEnum::WM_NAME.into());
            }
            let class = display.bytes(window, AtomEnum::WM_CLASS.into());
            let class = class.split(|b| *b == 0).nth(1).map(|c| String::from_utf8_lossy(c).into_owned());
            let geometry = display.connection.get_geometry(window).ok().and_then(|c| c.reply().ok());
            let position =
                display.connection.translate_coordinates(window, display.root, 0, 0).ok().and_then(|c| c.reply().ok());
            let monitor = geometry.zip(position).and_then(|(g, p)| {
                let (x, y) = (p.dst_x as i32 + g.width as i32 / 2, p.dst_y as i32 + g.height as i32 / 2);
                monitors.iter().position(|m| {
                    let (left, top) = (m.x as i32, m.y as i32);
                    (left..left + m.width as i32).contains(&x) && (top..top + m.height as i32).contains(&y)
                })
            });
            rows.push(RawWindow {
                id: window.to_string(),
                pid: display.values(window, "_NET_WM_PID").first().map_or(0, |p| *p as i32),
                title: String::from_utf8_lossy(&title).into_owned(),
                app: class.unwrap_or_default(),
                desktop: None,
                active: active == Some(window),
                minimized: state.contains(&hidden),
                monitor: monitor.map_or(1, |m| m as i32 + 1),
            });
        }
        Ok(rows)
    }

    pub fn focus(id: &str) -> Result<()> {
        let display = Display::open()?;
        let window = display.existing(id)?;
        display.request(window, "_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0])
    }

    pub fn close(id: &str) -> Result<()> {
        let display = Display::open()?;
        let window = display.existing(id)?;
        display.request(window, "_NET_CLOSE_WINDOW", [0, 2, 0, 0, 0])
    }

    pub fn keys(symbols: &[u32]) -> Result<()> {
        let display = Display::open()?;
        let setup = display.connection.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let mapping =
            display.connection.get_keyboard_mapping(first, last - first + 1).map_err(fail)?.reply().map_err(fail)?;
        let mut codes: HashMap<u32, u8> = HashMap::new();
        // Only the unshifted level: the shortcut itself says whether Shift is held.
        for (index, symbols) in mapping.keysyms.chunks(mapping.keysyms_per_keycode as usize).enumerate() {
            codes.entry(symbols[0]).or_insert(first + index as u8);
        }
        let codes: Vec<u8> = symbols
            .iter()
            .map(|s| codes.get(s).copied().ok_or("Tecla não disponível neste layout de teclado"))
            .collect::<std::result::Result<_, _>>()?;
        let press = |kind, code| -> Result<()> {
            display
                .connection
                .xtest_fake_input(kind, code, 0, x11rb::NONE, 0, 0, 0)
                .map_err(fail)?
                .check()
                .map_err(fail)
        };
        for code in &codes {
            press(KEY_PRESS_EVENT, *code)?;
        }
        for code in codes.iter().rev() {
            press(KEY_RELEASE_EVENT, *code)?;
        }
        Ok(())
    }
}

/// V4L2 through `v4l2-ctl`: privacy switch, focus, exposure and white balance when the driver has them.
mod camera {
    use super::*;

    /// (mode prefix, settings key, control names, value when automatic, value when locked)
    const MODES: [(&str, &str, [&str; 2], &str, &str); 3] = [
        ("FOCUS", "focusMode", ["focus_automatic_continuous", "focus_auto"], "1", "0"),
        ("EXPOSURE", "exposureMode", ["auto_exposure", "exposure_auto"], "3", "1"),
        ("WHITE_BALANCE", "whiteBalanceMode", ["white_balance_automatic", "white_balance_temperature_auto"], "1", "0"),
    ];

    fn control<'a>(controls: &'a BTreeMap<String, String>, names: &[&str; 2]) -> Option<(&'a String, &'a String)> {
        names.iter().find_map(|n| controls.get_key_value(*n))
    }

    /// `name 0x... (bool) : default=1 value=1`; inactive or read-only controls are skipped.
    pub fn parse(raw: &str) -> BTreeMap<String, String> {
        raw.lines()
            .filter(|l| {
                l.contains(" 0x") && !l.contains("read-only") && !l.contains("inactive") && !l.contains("disabled")
            })
            .filter_map(|line| {
                let value = line.split("value=").nth(1)?.split_whitespace().next()?;
                Some((line.split_whitespace().next()?.to_string(), value.to_string()))
            })
            .collect()
    }

    fn nodes() -> Vec<(String, String, String)> {
        let Ok(entries) = std::fs::read_dir("/sys/class/video4linux") else { return Vec::new() };
        let links: Vec<PathBuf> =
            std::fs::read_dir("/dev/v4l/by-id").into_iter().flatten().flatten().map(|e| e.path()).collect();
        let mut nodes: Vec<_> = entries
            .flatten()
            .filter(|e| std::fs::read_to_string(e.path().join("index")).is_ok_and(|i| i.trim() == "0"))
            .map(|e| {
                let node = e.file_name().to_string_lossy().into_owned();
                let device = format!("/dev/{node}");
                let stable = links
                    .iter()
                    .find(|l| std::fs::canonicalize(l).is_ok_and(|p| p == Path::new(&device)))
                    .and_then(|l| l.file_name())
                    .map_or(node, |n| n.to_string_lossy().into_owned());
                let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default().trim().to_string();
                (format!("linux.v4l2:{stable}"), name, device)
            })
            .collect();
        nodes.sort();
        nodes
    }

    pub fn describe(id: String, name: String, controls: &BTreeMap<String, String>, notice: Option<String>) -> Device {
        let mut capabilities = Vec::new();
        let mut settings = BTreeMap::new();
        let privacy = controls.get("privacy");
        if privacy.is_some() {
            capabilities.push("SET_ENABLED".to_string());
        }
        for (prefix, key, names, _, locked) in MODES {
            if let Some((_, value)) = control(controls, &names) {
                capabilities.extend([format!("{prefix}_LOCKED"), format!("{prefix}_CONTINUOUS")]);
                settings.insert(key.into(), if value == locked { "locked" } else { "continuous" }.into());
            }
        }
        let notice =
            notice.or_else(|| capabilities.is_empty().then(|| "O driver desta câmera não oferece controles.".into()));
        Device {
            id,
            name,
            kind: CAMERA.into(),
            adapter: "linux.v4l2".into(),
            capabilities,
            enabled: privacy.map(|p| p == "0"),
            notice,
            settings,
            ..Default::default()
        }
    }

    pub fn list() -> Result<Vec<Device>> {
        Ok(nodes()
            .into_iter()
            .map(|(id, name, device)| match process::run("v4l2-ctl", &["-d", &device, "--list-ctrls"], SHORT) {
                Ok(raw) => describe(id, name, &parse(&raw), None),
                Err(_) => describe(
                    id,
                    name,
                    &BTreeMap::new(),
                    Some("Instale o pacote v4l-utils para controlar a câmera.".into()),
                ),
            })
            .collect())
    }

    pub fn act(device: &Device, action: &str, value: Option<bool>) -> Result<()> {
        let (_, _, node) = nodes().into_iter().find(|n| n.0 == device.id).ok_or("Câmera removida")?;
        let controls = parse(&process::run("v4l2-ctl", &["-d", &node, "--list-ctrls"], SHORT)?);
        let setting = if action == "SET_ENABLED" {
            format!("privacy={}", if value == Some(true) { 0 } else { 1 })
        } else {
            let (prefix, mode) = action.rsplit_once('_').ok_or("Ação de câmera inválida")?;
            let (_, _, names, auto, locked) =
                MODES.into_iter().find(|m| m.0 == prefix).ok_or("Ação de câmera inválida")?;
            let (name, _) = control(&controls, &names).ok_or("Controle indisponível nesta câmera")?;
            format!("{name}={}", if mode == "LOCKED" { locked } else { auto })
        };
        process::run("v4l2-ctl", &["-d", &node, "--set-ctrl", &setting], SHORT).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, exec: &str, class: &str) -> DesktopEntry {
        DesktopEntry {
            path: path.into(),
            name: "x".into(),
            exec: exec.into(),
            wm_class: class.into(),
            visible: true,
            ..Default::default()
        }
    }

    #[test]
    fn desktop_files_use_the_users_language_and_ignore_actions() {
        let text = "[Desktop Entry]\nType=Application\nName=Files\nName[pt_BR]=Arquivos\nExec=nautilus %U\n[Desktop Action new]\nName=New\nExec=bad\n";
        let parsed = parse_desktop("/a/org.gnome.Nautilus.desktop", text, "pt_BR.UTF-8").unwrap();
        assert_eq!((parsed.name.as_str(), parsed.exec.as_str(), parsed.visible), ("Arquivos", "nautilus %U", true));
        assert!(parse_desktop("/a", "[Desktop Entry]\nType=Link\nName=x", "C").is_none());
    }

    #[test]
    fn windows_match_their_launcher() {
        let entries = [
            entry("/a/google-chrome.desktop", "/usr/bin/google-chrome-stable %U", ""),
            entry("/a/code.desktop", "/usr/share/code/code %F", "Code"),
            entry("/a/org.gnome.TextEditor.desktop", "gnome-text-editor", ""),
        ];
        let path = |class, process| match_entry(&entries, class, process).map(|e| e.path.as_str());
        assert_eq!(path("Google-chrome", ""), Some("/a/google-chrome.desktop"));
        assert_eq!(path("Code", ""), Some("/a/code.desktop"));
        assert_eq!(path("texteditor", ""), Some("/a/org.gnome.TextEditor.desktop"));
        assert_eq!(path("other", "gnome-text-editor"), Some("/a/org.gnome.TextEditor.desktop"));
        assert_eq!(path("other", ""), None);
    }

    #[test]
    fn parses_pulse_and_camera_output() {
        let raw = r#"[{"name":"out","description":"Fone","mute":false,"volume":{"l":{"value_percent":"40%"},"r":{"value_percent":"60%"}}}]"#;
        let device = &parse_audio(raw, "sink", "out").unwrap()[0];
        assert_eq!((device.level, device.muted, device.is_default), (Some(50), Some(false), Some(true)));
        assert!(parse_audio(&raw.replace("\"out\"", "\"x.monitor\""), "source", "").unwrap().is_empty());
        let controls = camera::parse("  focus_automatic_continuous 0x009a090c (bool) : default=1 value=1\n  auto_exposure 0x009a0901 (menu) : min=0 max=3 default=3 value=1 (Manual Mode)\n  privacy 0x009a0910 (bool) : default=0 value=0 flags=read-only\n");
        let camera = camera::describe("id".into(), "Cam".into(), &controls, None);
        assert_eq!(camera.settings["focusMode"], "continuous");
        assert_eq!(camera.settings["exposureMode"], "locked");
        assert_eq!(camera.enabled, None);
    }

    #[test]
    fn lists_and_extension_variants() {
        assert_eq!(parse_list("['a.desktop', 'b.desktop']"), ["a.desktop", "b.desktop"]);
        assert!(parse_list("@as []").is_empty());
        assert!(extension_files(46)[0].1.contains("export default Bridge"));
        assert!(extension_files(42)[0].1.contains("function init()"));
    }
}
