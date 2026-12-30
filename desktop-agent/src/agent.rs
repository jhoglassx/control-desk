//! Behaviour shared by the three systems: which window a command means, pins, icons and audio.
use crate::keys;
use crate::logging::log;
use crate::model::*;
use crate::obs::{self, ObsControl};
use crate::platform::{AudioAction, Platform, CAMERA_MODES};
use crate::sounds::Sounds;
use crate::{files, http, Result};
use base64::Engine;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::watch;

const WINDOW_INTERVAL: Duration = Duration::from_millis(500);
const PIN_INTERVAL: Duration = Duration::from_secs(5);
const GONE: &str = "A janela selecionada não está mais disponível. Atualize a lista.";
/// System shells and the agent itself are neither listed nor closed.
const HIDDEN: [&str; 14] = [
    "controldeskagent",
    "control desk agent",
    "control-desk-agent",
    "dock",
    "loginwindow",
    "window server",
    "systemuiserver",
    "control center",
    "notificationcenter",
    "spotlight",
    "wallpaper",
    "windowmanager",
    "program manager",
    "gnome shell",
];
const PROTECTED: [&str; 3] = ["finder", "explorer", "windows explorer"];

pub struct Agent {
    platform: Arc<dyn Platform>,
    home: PathBuf,
    sounds: Sounds,
    /// Shortcuts and text from different phones never mix.
    keyboard: Mutex<()>,
    icons: Mutex<HashMap<String, Option<String>>>,
    pins: Mutex<Option<(Instant, Vec<App>)>>,
    device_lock: Mutex<()>,
    suspending: Mutex<Option<SystemTime>>,
    pub apps: watch::Sender<Arc<Vec<App>>>,
    pub audio: watch::Sender<Option<Audio>>,
    pub obs: Arc<ObsControl>,
    refresh: Mutex<Option<Sender<()>>>,
}

fn same_app(a: &App, b: &App) -> bool {
    match (&a.bundle_path, &b.bundle_path) {
        (Some(x), Some(y)) => {
            x.trim_end_matches(['/', '\\']).to_lowercase() == y.trim_end_matches(['/', '\\']).to_lowercase()
        }
        _ => a.app_name.to_lowercase() == b.app_name.to_lowercase(),
    }
}

const MAX_STEPS: usize = 50;
const MAX_WAIT_MS: u64 = 30_000;
/// Lets the phone receive its answer before the network goes away.
const SUSPEND_DELAY: Duration = Duration::from_secs(1);
/// Taps this close together are one request.
const SUSPEND_REPEAT: Duration = Duration::from_secs(10);

enum LevelChange {
    Toggle,
    By(i32),
    To(i32),
}

/// `mute` toggles, `+5` and `-5` are relative and `40` is a level.
fn level_change(value: &str) -> Result<LevelChange> {
    let number = value.parse::<i32>().map_err(|_| "Volume inválido");
    match value.as_bytes().first() {
        _ if value == "mute" => Ok(LevelChange::Toggle),
        Some(b'+' | b'-') => Ok(LevelChange::By(number?)),
        _ => Ok(LevelChange::To(number?)),
    }
}

impl Agent {
    pub fn new(platform: Box<dyn Platform>) -> Arc<Self> {
        Self::build(platform, files::home(), obs::system_config_dir())
    }

    /// `home` limits the files a phone can reach and is where the settings of OBS are looked for.
    pub fn with_home(platform: Box<dyn Platform>, home: PathBuf) -> Arc<Self> {
        Self::build(platform, home, None)
    }

    fn build(platform: Box<dyn Platform>, home: PathBuf, config_dir: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Agent {
            obs: ObsControl::new(obs::config_dirs(std::env::consts::OS, &home, config_dir)),
            platform: platform.into(),
            home,
            sounds: Sounds::default(),
            keyboard: Mutex::default(),
            icons: Mutex::default(),
            pins: Mutex::default(),
            device_lock: Mutex::default(),
            suspending: Mutex::default(),
            apps: watch::channel(Arc::new(Vec::new())).0,
            audio: watch::channel(None).0,
            refresh: Mutex::default(),
        })
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Publishes changes only while a phone is connected.
    pub fn start_watching(self: &Arc<Self>) {
        self.obs.start_watching();
        let (sender, receiver) = channel();
        *self.refresh.lock().unwrap() = Some(sender);
        let agent = Arc::downgrade(self);
        std::thread::spawn(move || {
            let mut last_error = String::new();
            loop {
                if let Err(RecvTimeoutError::Disconnected) = receiver.recv_timeout(WINDOW_INTERVAL) {
                    return;
                }
                while receiver.try_recv().is_ok() {}
                let Some(agent) = agent.upgrade() else { return };
                if agent.apps.receiver_count() == 0 {
                    continue;
                }
                match agent.running(false) {
                    Ok(apps) => agent.publish_apps(apps),
                    Err(error) if error != last_error => {
                        log("[windows] falha ao listar janelas");
                        last_error = error;
                    }
                    Err(_) => {}
                }
            }
        });
        let agent = Arc::downgrade(self);
        std::thread::spawn(move || loop {
            let Some(strong) = agent.upgrade() else { return };
            let interval = strong.platform.audio_interval();
            if strong.audio.receiver_count() > 0 {
                strong.publish_audio();
            }
            drop(strong);
            std::thread::sleep(interval);
        });
    }

    fn publish_apps(&self, apps: Vec<App>) {
        self.apps.send_if_modified(|current| {
            let changed = **current != apps;
            if changed {
                *current = Arc::new(apps);
            }
            changed
        });
    }

    fn publish_audio(&self) {
        if let Ok(audio) = self.audio() {
            self.audio.send_if_modified(|current| {
                let changed = current.as_ref() != Some(&audio);
                *current = Some(audio);
                changed
            });
        }
    }

    fn nudge(&self) {
        if let Some(sender) = self.refresh.lock().unwrap().as_ref() {
            let _ = sender.send(());
        }
    }

    // ---- applications ----

    pub fn running(self: &Arc<Self>, wait_for_icons: bool) -> Result<Vec<App>> {
        let mut apps = self.merge_pins(self.windows()?);
        let mut active_seen = false;
        for app in &mut apps {
            app.is_active &= !active_seen;
            active_seen |= app.is_active;
        }
        self.attach_icons(&mut apps, wait_for_icons);
        Ok(apps)
    }

    fn windows(&self) -> Result<Vec<App>> {
        let mut apps = self.platform.windows()?;
        apps.retain(|a| !HIDDEN.contains(&a.app_name.to_lowercase().as_str()));
        Ok(apps)
    }

    fn merge_pins(&self, mut apps: Vec<App>) -> Vec<App> {
        let pins = {
            let mut cache = self.pins.lock().unwrap();
            if cache.as_ref().is_none_or(|(at, _)| at.elapsed() > PIN_INTERVAL) {
                *cache = Some((Instant::now(), self.platform.pinned()));
            }
            cache.as_ref().unwrap().1.clone()
        };
        for (index, mut pin) in pins.into_iter().enumerate() {
            let mut running = false;
            for app in apps.iter_mut().filter(|a| same_app(a, &pin)) {
                running = true;
                app.is_dock_pinned = true;
                app.dock_index = index as i32;
            }
            if !running {
                pin.is_dock_pinned = true;
                pin.dock_index = index as i32;
                apps.push(pin);
            }
        }
        apps
    }

    fn encode_icon(&self, path: &str) -> Option<String> {
        let icon = self.platform.icon(path).map(|png| base64::engine::general_purpose::STANDARD.encode(png));
        self.icons.lock().unwrap().insert(path.to_string(), icon.clone());
        icon
    }

    fn attach_icons(self: &Arc<Self>, apps: &mut [App], wait: bool) {
        let mut missing = HashSet::new();
        for app in apps.iter_mut() {
            let Some(path) = app.bundle_path.clone() else { continue };
            let cached = self.icons.lock().unwrap().get(&path).cloned();
            app.icon_base64 = match cached {
                Some(icon) => icon,
                None if wait => self.encode_icon(&path),
                None => {
                    missing.insert(path);
                    None
                }
            };
        }
        if !missing.is_empty() {
            // Reserve the entries so the next refresh does not start the same work again.
            let mut icons = self.icons.lock().unwrap();
            for path in &missing {
                icons.insert(path.clone(), None);
            }
            drop(icons);
            let agent = self.clone();
            std::thread::spawn(move || {
                for path in missing {
                    agent.encode_icon(&path);
                }
                agent.nudge();
            });
        }
    }

    pub fn installed(&self) -> Vec<InstalledApp> {
        let mut seen = HashSet::new();
        let mut apps: Vec<InstalledApp> = self
            .platform
            .installed()
            .into_iter()
            .filter(|(_, path)| seen.insert(path.to_lowercase()))
            .map(|(name, bundle_path)| {
                let cached = self.icons.lock().unwrap().get(&bundle_path).cloned().flatten();
                InstalledApp { icon_base64: cached.or_else(|| self.encode_icon(&bundle_path)), name, bundle_path }
            })
            .collect();
        apps.sort_by_key(|a| a.name.to_lowercase());
        apps
    }

    /// Finds the exact window a command refers to. A sibling is never used in its place.
    fn find_window(
        &self,
        id: Option<&str>,
        pid: Option<i32>,
        index: Option<i32>,
        title: Option<&str>,
    ) -> Result<Option<App>> {
        let id = id.filter(|v| !v.is_empty());
        let title = title.filter(|v| !v.is_empty());
        let index = index.filter(|v| *v > 0);
        let windows: Vec<App> = self.windows()?.into_iter().filter(|w| w.stable_window_id.is_some()).collect();
        if let Some(id) = id {
            let found = windows
                .into_iter()
                .find(|w| w.stable_window_id.as_deref() == Some(id) && (pid.is_none() || w.pid == pid));
            return found.map(Some).ok_or(GONE.into());
        }
        let Some(pid) = pid.filter(|p| *p > 0) else { return Ok(None) };
        if index.is_none() && title.is_none() {
            return Ok(None);
        }
        let own: Vec<App> = windows.into_iter().filter(|w| w.pid == Some(pid)).collect();
        if own.is_empty() {
            return Ok(None);
        }
        let mut matching = own.into_iter().filter(|w| {
            title.is_none_or(|t| w.window_title.as_deref() == Some(t))
                && index.is_none_or(|i| w.ax_window_index == Some(i))
        });
        match (matching.next(), matching.next()) {
            (Some(window), None) => Ok(Some(window)),
            _ => Err(GONE.into()),
        }
    }

    pub fn launch(&self, request: &LaunchRequest) -> Result<()> {
        let project = request.project_path.as_deref().map(str::trim).filter(|p| !p.is_empty());
        let target = request.target.trim();
        let path = request.bundle_path.as_deref().map(str::trim).filter(|p| !p.is_empty()).unwrap_or(target);
        if path.is_empty() {
            return Err("Nenhum aplicativo informado".into());
        }
        if path.starts_with('-') || project.is_some_and(|p| !Path::new(p).is_absolute()) {
            return Err("Caminho inválido".into());
        }
        if project.is_none() {
            let window = self.find_window(
                request.stable_window_id.as_deref(),
                request.pid,
                request.ax_window_index,
                request.window_title.as_deref(),
            )?;
            if let Some(window) = window {
                self.platform.focus_window(&window)?;
                self.nudge();
                return Ok(());
            }
        }
        if project.is_some_and(|p| !Path::new(p).exists()) {
            return Err("O projeto ou documento não foi encontrado".into());
        }
        self.platform.open_app(path, project)?;
        self.nudge();
        Ok(())
    }

    pub fn close(&self, request: &CloseRequest) -> Result<()> {
        let name = request.target.trim().to_lowercase();
        if name.is_empty() || HIDDEN.contains(&name.as_str()) {
            return Ok(());
        }
        let window = self.find_window(
            request.stable_window_id.as_deref(),
            request.pid,
            request.ax_window_index,
            request.window_title.as_deref(),
        )?;
        if let Some(window) = window {
            self.platform.close_window(&window)?;
        } else {
            if PROTECTED.contains(&name.as_str()) {
                return Ok(());
            }
            let running = self.windows()?;
            let mut own = running
                .iter()
                .filter(|a| a.app_name.to_lowercase() == name && request.pid.is_none_or(|p| a.pid == Some(p)));
            match (own.next(), own.next()) {
                (Some(app), None) => self.platform.quit_app(app)?,
                (None, _) => {}
                _ => return Err("Há mais de uma janela aberta. Escolha qual fechar.".into()),
            }
        }
        self.nudge();
        Ok(())
    }

    // ---- browser ----

    fn browser_id(name: Option<&str>) -> Result<Option<&'static str>> {
        Ok(match name.map(|n| n.trim().to_lowercase()).as_deref() {
            None | Some("") => None,
            Some("chrome") => Some("chrome"),
            Some("safari") => Some("safari"),
            Some("firefox") => Some("firefox"),
            Some("edge") => Some("edge"),
            Some(_) => return Err("Navegador não suportado".into()),
        })
    }

    fn browser_windows(&self, browser: Option<&str>) -> Result<Vec<App>> {
        let names: &[&str] = match Self::browser_id(browser)?.unwrap_or("chrome") {
            "chrome" => &["chrome", "chromium"],
            "edge" => &["microsoft edge"],
            "firefox" => &["firefox"],
            _ => &["safari"],
        };
        let mut windows = self.windows()?;
        windows.retain(|a| names.iter().any(|n| a.app_name.to_lowercase().contains(n)));
        Ok(windows)
    }

    pub fn open_url(&self, request: &BrowserOpenRequest) -> Result<()> {
        let url = request.url.trim();
        let lower = url.to_lowercase();
        let valid = (lower.starts_with("https://") || lower.starts_with("http://"))
            && !url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"');
        if !valid {
            return Err("Informe um endereço http ou https válido".into());
        }
        self.platform.open_url(url, Self::browser_id(request.browser.as_deref())?)
    }

    pub fn close_browser(&self, request: &BrowserCloseRequest) -> Result<()> {
        let mut done = HashSet::new();
        for app in self.browser_windows(request.browser.as_deref())? {
            if done.insert(app.pid) {
                self.platform.quit_app(&app)?;
            }
        }
        self.nudge();
        Ok(())
    }

    pub fn switch_tab(&self, request: &TabRequest) -> Result<()> {
        let windows = self.browser_windows(request.browser.as_deref())?;
        let action = request.action.as_deref().unwrap_or("select");
        let window = if action == "select" {
            let title = request.value.as_deref().map(str::trim).filter(|t| !t.is_empty());
            let title = title.ok_or("Informe o título da aba")?;
            windows.iter().find(|w| w.window_title.as_deref().is_some_and(|t| t.contains(title)))
        } else {
            windows.iter().find(|w| w.is_active).or(windows.first())
        };
        let window = window.filter(|w| w.stable_window_id.is_some()).ok_or(GONE)?;
        self.platform.focus_window(window)?;
        let combo = match action {
            "select" => None,
            "next" => Some("ctrl+tab"),
            "prev" => Some("ctrl+shift+tab"),
            _ => return Err("Ação de aba desconhecida".into()),
        };
        if let Some(combo) = combo {
            std::thread::sleep(Duration::from_millis(120));
            self.press(combo)?;
        }
        self.nudge();
        Ok(())
    }

    pub fn hotkey(&self, request: &HotkeyRequest) -> Result<()> {
        self.press(&request.keys)
    }

    fn press(&self, combo: &str) -> Result<()> {
        let combo = keys::parse(combo)?;
        let _one_at_a_time = self.keyboard.lock().unwrap();
        self.platform.send_keys(&combo)
    }

    // ---- deck ----

    /// Runs the steps of one key in order and stops at the first failure. Everything that can be
    /// checked beforehand is, so a mistyped last step does not leave the others half done.
    pub fn run_deck(&self, actions: &[DeckAction]) -> Result<()> {
        if actions.len() > MAX_STEPS {
            return Err(format!("Uma tecla pode ter até {MAX_STEPS} ações"));
        }
        let mut waiting = 0u64;
        for (index, action) in actions.iter().enumerate() {
            let value = action.value.trim();
            match action.kind.as_str() {
                "delay" => waiting = waiting.saturating_add(value.parse::<u64>().map_err(|_| "Pausa inválida")?),
                "keys" => {
                    keys::parse(value)?;
                }
                "text" => {
                    keys::text(&action.value)?;
                }
                "sound" => {
                    files::sound(&self.home, &action.value)?;
                }
                "stop_sounds" => {}
                "obs" => obs::check(value, &action.extra)?,
                "http" => {
                    http::config(value, &action.extra)?;
                }
                "system" => match value {
                    "lock" => {}
                    "sleep" if index + 1 < actions.len() => {
                        return Err("Suspender precisa ser a última ação da tecla.".into())
                    }
                    "sleep" => self.platform.check_suspend()?,
                    _ => return Err("Ação do sistema desconhecida. Atualize o Control Desk no computador.".into()),
                },
                "volume" | "mic" => {
                    level_change(value)?;
                }
                "open" | "close" | "website" | "output" | "input" if !value.is_empty() => {}
                "open" | "close" | "website" | "output" | "input" => {
                    return Err("Ação incompleta. Edite a tecla.".into())
                }
                _ => return Err("Ação desconhecida. Atualize o Control Desk no computador.".into()),
            }
        }
        if waiting > MAX_WAIT_MS {
            return Err(format!("As pausas de uma tecla somam no máximo {} segundos", MAX_WAIT_MS / 1000));
        }
        actions.iter().try_for_each(|action| self.run_step(action))
    }

    fn run_step(&self, action: &DeckAction) -> Result<()> {
        let value = action.value.trim();
        match action.kind.as_str() {
            "delay" => {
                std::thread::sleep(Duration::from_millis(value.parse().unwrap_or(0)));
                Ok(())
            }
            "open" => self.launch(&LaunchRequest {
                target: value.into(),
                project_path: Some(action.extra.clone()),
                ..Default::default()
            }),
            "close" => self.close_every_window(value, action.extra.trim()),
            "website" => self.open_url(&BrowserOpenRequest { url: value.into(), browser: None }),
            "keys" => self.press(value),
            "text" => {
                let text = keys::text(&action.value)?;
                let _one_at_a_time = self.keyboard.lock().unwrap();
                self.platform.type_text(&text)
            }
            "sound" => self.sounds.toggle(&self.platform, files::sound(&self.home, &action.value)?),
            "stop_sounds" => {
                self.sounds.stop_all();
                Ok(())
            }
            "obs" => self.obs.run(value, &action.extra),
            "http" => http::send(value, &action.extra),
            "system" if value == "lock" => self.platform.lock(),
            "system" => self.suspend_soon(),
            "volume" | "mic" => {
                let device = self.default_device(if action.kind == "mic" { AUDIO_INPUT } else { AUDIO_OUTPUT })?;
                let current = device.level.unwrap_or(0);
                match level_change(value)? {
                    LevelChange::Toggle => {
                        let muted = device.muted == Some(true) || device.level.is_some_and(|l| l <= 1);
                        self.set_audio(&device, None, Some(!muted))
                    }
                    LevelChange::By(delta) => self.set_audio(&device, Some(current.saturating_add(delta)), None),
                    LevelChange::To(level) => self.set_audio(&device, Some(level), None),
                }
            }
            _ => {
                let request =
                    DeviceActionRequest { device_id: value.into(), action: "SET_DEFAULT".into(), ..Default::default() };
                self.device_action(&request).map(|_| ())
            }
        }
    }

    fn suspend_soon(&self) -> Result<()> {
        // The steps before this one may have taken a while or started something that blocks it.
        self.platform.check_suspend()?;
        let mut asked = self.suspending.lock().unwrap();
        // Wall clock: a second tap must not wait out the sleep and suspend the computer again.
        if asked.is_some_and(|at| at.elapsed().is_ok_and(|e| e < SUSPEND_REPEAT)) {
            return Ok(());
        }
        *asked = Some(SystemTime::now());
        let platform = self.platform.clone();
        std::thread::spawn(move || {
            std::thread::sleep(SUSPEND_DELAY);
            if let Err(error) = platform.suspend() {
                log(&format!("[system] falha ao suspender: {error}"));
            }
        });
        Ok(())
    }

    /// `target` is an application path or name; `display_name`, when sent, also identifies it,
    /// because some shortcuts lead to a different path than their windows. System shells are left alone.
    /// An application that is already closed is not an error: the next steps of the key still run.
    fn close_every_window(&self, target: &str, display_name: &str) -> Result<()> {
        let wanted = App { app_name: target.into(), bundle_path: Some(target.into()), ..Default::default() };
        let (target, display_name) = (target.to_lowercase(), display_name.to_lowercase());
        let windows = self.windows()?;
        let blind = windows.is_empty() && self.platform.window_access() == Some(false);
        let mut done = HashSet::new();
        let mut outcome = Ok(());
        for app in windows {
            let name = app.app_name.to_lowercase();
            if !(same_app(&app, &wanted) || name == target || (!display_name.is_empty() && name == display_name)) {
                continue;
            }
            // Store apps on Windows share one process, so the path is part of the identity.
            if !PROTECTED.contains(&name.as_str())
                && (app.pid.is_none() || done.insert((app.pid, app.bundle_path.clone())))
            {
                outcome = outcome.and(self.platform.quit_app(&app));
            }
        }
        if blind {
            return Err("Sem acesso às janelas. Libere o acesso no computador e tente de novo.".into());
        }
        self.nudge();
        outcome
    }

    // ---- audio ----

    fn default_device(&self, kind: &str) -> Result<Device> {
        self.platform
            .audio_devices()?
            .into_iter()
            .find(|d| d.kind == kind && d.is_default == Some(true))
            .ok_or("Nenhum dispositivo de áudio padrão".into())
    }

    pub fn audio(&self) -> Result<Audio> {
        let devices = self.platform.audio_devices()?;
        let find = |kind| devices.iter().find(|d| d.kind == kind && d.is_default == Some(true));
        let level = |d: Option<&Device>| d.map_or(0, |d| d.level.unwrap_or(100));
        let output = find(AUDIO_OUTPUT);
        let input = find(AUDIO_INPUT);
        let mic = level(input);
        let mic_muted = mic <= 1 || input.and_then(|d| d.muted).unwrap_or(false);
        Ok(Audio {
            volume_level: level(output),
            volume_muted: output.and_then(|d| d.muted).unwrap_or(false),
            mic_muted,
            mic_level: if mic_muted { 0 } else { mic },
        })
    }

    pub fn set_volume(&self, request: &VolumeRequest) -> Result<()> {
        let device = self.default_device(AUDIO_OUTPUT)?;
        let level = request.level.or(request.delta.map(|d| device.level.unwrap_or(0).saturating_add(d)));
        self.set_audio(&device, level, request.mute)
    }

    pub fn set_mic(&self, request: &MicRequest) -> Result<()> {
        let device = self.default_device(AUDIO_INPUT)?;
        let current = device.level.unwrap_or(0);
        let muted = device.muted == Some(true) || (device.level.is_some() && current <= 1);
        let level = request.level.or(request.input_delta.map(|d| current.saturating_add(d)));
        let mute = request.mute.or(request.toggle.then_some(!muted));
        self.set_audio(&device, level, mute)
    }

    /// Setting a level always unmutes, unless the same request asks for mute.
    fn set_audio(&self, device: &Device, level: Option<i32>, mute: Option<bool>) -> Result<()> {
        let can = |c: &str| device.capabilities.iter().any(|x| x == c);
        let mut level = level.map(|l| l.clamp(0, 100));
        let mute = mute.or(level.map(|_| false));
        if mute.is_some() && !can("SET_MUTED") {
            // Hardware without a mute switch: silence it through its level.
            level = match (mute, level) {
                (Some(true), _) => Some(0),
                (_, None) if device.level.unwrap_or(0) <= 1 => Some(75),
                (_, level) => level,
            };
        } else if mute == Some(false) && level.is_none() && device.level.is_some_and(|l| l <= 1) {
            level = Some(75);
        }
        if level.is_some() && !can("SET_LEVEL") {
            return Err(format!("{} não permite ajustar o volume", device.name));
        }
        if let Some(level) = level {
            self.platform.audio_action(device, AudioAction::Level(level))?;
        }
        if let Some(mute) = mute.filter(|m| can("SET_MUTED") && device.muted != Some(*m)) {
            self.platform.audio_action(device, AudioAction::Muted(mute))?;
        }
        if self.audio.receiver_count() > 0 {
            self.publish_audio();
        }
        Ok(())
    }

    // ---- devices ----

    pub fn devices(&self) -> DeviceCatalog {
        let mut catalog = DeviceCatalog::default();
        for (name, result) in [("camera", self.platform.cameras()), ("audio", self.platform.audio_devices())] {
            match result {
                Ok(devices) => catalog.devices.extend(devices),
                Err(error) => {
                    catalog.diagnostics.insert(name.into(), error);
                }
            }
        }
        catalog
    }

    fn device(&self, id: &str) -> Result<Device> {
        // Listing cameras is slow on some systems, so an audio device does not wait for them.
        let find = |list: Result<Vec<Device>>| list.ok()?.into_iter().find(|d| d.id == id);
        find(self.platform.audio_devices())
            .or_else(|| find(self.platform.cameras()))
            .ok_or("Dispositivo indisponível; nenhum outro foi selecionado.".into())
    }

    /// Runs an action and confirms it by reading the device back.
    pub fn device_action(&self, request: &DeviceActionRequest) -> Result<Device> {
        let _one_at_a_time = self.device_lock.lock().unwrap();
        let device = self.device(&request.device_id)?;
        let action = request.action.as_str();
        if !device.capabilities.iter().any(|c| c == action) {
            return Err("Ação não suportada pelo dispositivo ou sem permissão".into());
        }
        let flag = || request.boolean_value.ok_or("Informe o estado desejado");
        if device.kind == CAMERA {
            let value = if action == "SET_ENABLED" { Some(flag()?) } else { None };
            self.platform.camera_action(&device, action, value)?;
        } else {
            let action = match action {
                "SET_MUTED" => AudioAction::Muted(flag()?),
                "SET_LEVEL" => match request.level {
                    Some(level @ 0..=100) => AudioAction::Level(level),
                    _ => return Err("Nível deve estar entre 0 e 100".into()),
                },
                "SET_DEFAULT" => AudioAction::Default,
                _ => return Err("Ação desconhecida".into()),
            };
            self.platform.audio_action(&device, action)?;
        }
        for _ in 0..6 {
            if let Ok(updated) = self.device(&request.device_id) {
                if confirmed(&updated, request) {
                    return Ok(updated);
                }
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        Err("O comando foi enviado, mas o estado do dispositivo não foi confirmado. Atualize antes de tentar novamente.".into())
    }
}

fn confirmed(device: &Device, request: &DeviceActionRequest) -> bool {
    let action = request.action.as_str();
    match action {
        "SET_ENABLED" => device.enabled == request.boolean_value,
        "SET_MUTED" => device.muted == request.boolean_value,
        "SET_LEVEL" => matches!((device.level, request.level), (Some(a), Some(b)) if (a - b).abs() <= 2),
        "SET_DEFAULT" => device.is_default == Some(true),
        "REQUEST_CAMERA_ACCESS" => device.settings.get("authorization").is_some_and(|v| v == "authorized"),
        _ if CAMERA_MODES.contains(&action) => {
            let (group, mode) = action.rsplit_once('_').unwrap();
            let key = match group {
                "FOCUS" => "focusMode",
                "EXPOSURE" => "exposureMode",
                _ => "whiteBalanceMode",
            };
            device.settings.get(key).is_some_and(|v| *v == mode.to_lowercase())
        }
        _ => false,
    }
}
