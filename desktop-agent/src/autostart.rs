//! Start with the user's session, without administrator rights.
use crate::{process, Result};
use std::time::Duration;

#[cfg(target_os = "macos")]
fn plist() -> std::path::PathBuf {
    crate::files::home().join("Library/LaunchAgents/com.controldesk.agent2.plist")
}

/// Stops the 1.x agent, which uses the same port. Its app and data stay where they are, and
/// renaming the file back restores it.
#[cfg(target_os = "macos")]
pub fn retire_previous_agent() -> bool {
    let old = crate::files::home().join("Library/LaunchAgents/com.controldesk.agent.plist");
    let Ok(uid) = process::run("/usr/bin/id", &["-u"], Duration::from_secs(3)) else { return false };
    let service = format!("gui/{uid}/com.controldesk.agent");
    let stopped = process::run("/bin/launchctl", &["bootout", &service], Duration::from_secs(10)).is_ok();
    stopped && std::fs::rename(&old, old.with_extension("plist.old")).is_ok()
}

#[cfg(target_os = "linux")]
fn desktop() -> std::path::PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(Into::into);
    config.unwrap_or_else(|| crate::files::home().join(".config")).join("autostart/control-desk-agent.desktop")
}

#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn enabled() -> bool {
    #[cfg(target_os = "macos")]
    return plist().exists();
    #[cfg(target_os = "linux")]
    return desktop().exists();
    #[cfg(windows)]
    return process::run("reg", &["query", RUN_KEY, "/v", "ControlDeskAgent"], Duration::from_secs(3)).is_ok();
}

pub fn set(on: bool) -> Result<()> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Linux adds this suffix when an update has already replaced the running file.
    let exe = exe.to_str().ok_or("Caminho do agente inválido")?.trim_end_matches(" (deleted)");
    if exe.contains(['"', '<', '>', '&', '\n', '%', '\\']) && !cfg!(windows) {
        return Err("Mova o agente para uma pasta sem caracteres especiais".into());
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        #[cfg(target_os = "linux")]
        let _ = (process::run as fn(_, _, _) -> _, Duration::ZERO);
        #[cfg(target_os = "macos")]
        let (path, text) = (
            plist(),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.controldesk.agent2</string>
  <key>ProgramArguments</key><array><string>{exe}</string><string>run</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
  <key>LimitLoadToSessionType</key><string>Aqua</string>
</dict></plist>
"#
            ),
        );
        #[cfg(target_os = "linux")]
        let (path, text) = (desktop(), format!(
            "[Desktop Entry]\nType=Application\nName=Control Desk Agent\nExec=\"{exe}\" run\nTryExec={exe}\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"
        ));
        if on {
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            return std::fs::write(path, text).map_err(|e| e.to_string());
        }
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
    #[cfg(windows)]
    {
        let command = format!("\"{exe}\" run");
        let add = ["add", RUN_KEY, "/v", "ControlDeskAgent", "/t", "REG_SZ", "/d", &command, "/f"];
        let delete = ["delete", RUN_KEY, "/v", "ControlDeskAgent", "/f"];
        if !on && !enabled() {
            return Ok(());
        }
        process::run("reg", if on { &add[..] } else { &delete[..] }, Duration::from_secs(5)).map(|_| ())
    }
}
