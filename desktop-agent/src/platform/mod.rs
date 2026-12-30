//! The complete surface each operating system has to provide. Rules live in `agent`.
use crate::keys::Combo;
use crate::model::{App, Device};
use crate::Result;
use std::path::Path;
use std::time::Duration;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod windows;

pub trait Platform: Send + Sync + 'static {
    fn os_name(&self) -> &'static str;
    /// Whether window control is available; `None` when the system has no such requirement.
    fn window_access(&self) -> Option<bool>;
    /// Opens the system's own request. The settings page explains the steps; the returned text is
    /// only for something it cannot know in advance.
    fn request_window_access(&self) -> Result<String>;
    /// One row per window, plus one row for each running app without windows.
    fn windows(&self) -> Result<Vec<App>>;
    /// Dock, taskbar or GNOME favourites, in order.
    fn pinned(&self) -> Vec<App>;
    fn installed(&self) -> Vec<(String, String)>;
    /// PNG for an application path.
    fn icon(&self, path: &str) -> Option<Vec<u8>>;
    fn focus_window(&self, window: &App) -> Result<()>;
    fn close_window(&self, window: &App) -> Result<()>;
    /// Opens an application by path or name, optionally with a project or document.
    fn open_app(&self, target: &str, project: Option<&str>) -> Result<()>;
    /// Asks an application to quit with all its windows, letting it prompt for unsaved work.
    fn quit_app(&self, app: &App) -> Result<()>;
    /// `browser` is one of `chrome`, `safari`, `firefox` or `edge`; `url` is already validated.
    fn open_url(&self, url: &str, browser: Option<&str>) -> Result<()>;
    fn send_keys(&self, combo: &Combo) -> Result<()>;
    /// Types into the focused window whatever its keyboard layout. `text` comes from `keys::text`.
    fn type_text(&self, text: &str) -> Result<()>;
    /// Plays a file to its end or until `stopped`, on a thread of its own that this call occupies.
    /// Calls `started` once it is playing. The sound must not outlive the agent.
    fn play_sound(&self, path: &Path, started: &dyn Fn(), stopped: &dyn Fn() -> bool) -> Result<()>;
    fn audio_devices(&self) -> Result<Vec<Device>>;
    fn audio_action(&self, device: &Device, action: AudioAction) -> Result<()>;
    fn cameras(&self) -> Result<Vec<Device>>;
    fn camera_action(&self, device: &Device, action: &str, value: Option<bool>) -> Result<()>;
    /// Succeeds once the lock screen has taken over, or was accepted where that cannot be known.
    fn lock(&self) -> Result<()>;
    /// Whether `suspend` can work right now, without asking the user for anything.
    fn check_suspend(&self) -> Result<()>;
    /// Normal sleep: never hibernation, and never past what `check_suspend` refuses.
    fn suspend(&self) -> Result<()>;
    fn audio_interval(&self) -> Duration {
        Duration::from_millis(300)
    }
}

pub const SUSPEND_BLOCKED: &str =
    "Um aplicativo está impedindo o computador de suspender. Feche-o ou espere ele terminar.";
pub const SUSPEND_UNSUPPORTED: &str = "Este computador não oferece suspensão ou ela está desativada nele.";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AudioAction {
    Level(i32),
    Muted(bool),
    Default,
}

pub fn native() -> Result<Box<dyn Platform>> {
    #[cfg(target_os = "macos")]
    return Ok(Box::new(macos::Mac::new()));
    #[cfg(target_os = "linux")]
    return Ok(Box::new(linux::Linux::new()));
    #[cfg(windows)]
    return Ok(Box::new(windows::Windows::new()));
    #[allow(unreachable_code)]
    Err("Sistema não suportado".into())
}

pub const CAMERA_MODES: [&str; 9] = [
    "FOCUS_LOCKED",
    "FOCUS_AUTO",
    "FOCUS_CONTINUOUS",
    "EXPOSURE_LOCKED",
    "EXPOSURE_AUTO",
    "EXPOSURE_CONTINUOUS",
    "WHITE_BALANCE_LOCKED",
    "WHITE_BALANCE_AUTO",
    "WHITE_BALANCE_CONTINUOUS",
];
