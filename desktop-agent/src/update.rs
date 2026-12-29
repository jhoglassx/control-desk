//! One-click updates from the project's GitHub releases.
//!
//! The installer comes over HTTPS from this repository only and must match the SHA-256 GitHub
//! publishes for it. Nothing is installed until the user presses the button on this computer.
use crate::logging::log;
use crate::{files, process, Result, VERSION};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/jhoglassx/control-desk/releases/latest";
const DOWNLOADS: &str = "https://github.com/jhoglassx/control-desk/releases/download/";
const TAG: &str = "agent-v";
const PACKAGE: &str = if cfg!(target_os = "macos") {
    "ControlDesk-Mac.dmg"
} else if cfg!(windows) {
    "ControlDesk-Windows.exe"
} else {
    "ControlDesk-Ubuntu.deb"
};

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: String,
}

struct State {
    release: Option<Release>,
    step: &'static str,
    message: String,
}

static STATE: Mutex<State> = Mutex::new(State { release: None, step: "idle", message: String::new() });

fn set(step: &'static str, message: &str) {
    let mut state = STATE.lock().unwrap();
    state.step = step;
    state.message = message.into();
}

/// What the settings page shows.
pub fn view() -> Value {
    let state = STATE.lock().unwrap();
    json!({
        "supported": installed(), "step": state.step, "message": state.message,
        "version": state.release.as_ref().map(|r| &r.version),
    })
}

fn parts(version: &str) -> Option<(u32, u32, u32, bool)> {
    let (numbers, stable) = version.split_once('-').map_or((version, true), |(n, _)| (n, false));
    let mut numbers = numbers.split('.').map(|n| n.parse().ok());
    let parsed = (numbers.next()??, numbers.next()??, numbers.next()??, stable);
    numbers.next().is_none().then_some(parsed)
}

pub fn newer(candidate: &str, current: &str) -> bool {
    matches!((parts(candidate), parts(current)), (Some(a), Some(b)) if a > b)
}

fn parse(text: &str) -> Result<Option<Release>> {
    let value: Value = serde_json::from_str(text).map_err(|_| "Resposta inválida do servidor de versões")?;
    if value["message"] == "Not Found" {
        return Ok(None); // nothing published yet
    }
    let tag = value["tag_name"].as_str().ok_or("O servidor de versões está ocupado. Tente mais tarde.")?;
    let Some(version) = tag.strip_prefix(TAG) else { return Ok(None) };
    if parts(version).is_none() {
        return Ok(None);
    }
    let assets = value["assets"].as_array().map(Vec::as_slice).unwrap_or_default();
    let Some(asset) = assets.iter().find(|a| a["name"] == PACKAGE) else { return Ok(None) };
    let url = asset["browser_download_url"].as_str().unwrap_or_default();
    let sha256 = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or_default();
    if !url.starts_with(DOWNLOADS) || sha256.len() != 64 {
        return Err("A versão publicada não pôde ser verificada".into());
    }
    Ok(Some(Release { version: version.into(), url: url.into(), sha256: sha256.to_lowercase() }))
}

fn curl(args: &[&str], timeout: Duration) -> Result<String> {
    let program = if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\curl.exe")
    } else {
        "/usr/bin/curl".into()
    };
    let https = ["--proto", "=https", "--proto-redir", "=https", "-sSL", "-A", "control-desk-agent"];
    process::run(&program.to_string_lossy(), &[&https[..], args].concat(), timeout)
}

/// Looks for a newer version. `Ok(None)` means this one is current.
pub fn check() -> Result<Option<Release>> {
    if matches!(STATE.lock().unwrap().step, "downloading" | "installing") {
        return Err("Uma atualização já está em andamento".into());
    }
    let text = curl(&["--max-time", "20", LATEST], Duration::from_secs(25))
        .map_err(|_| "Não foi possível procurar atualizações. Verifique a internet.")?;
    let release = parse(&text)?.filter(|r| newer(&r.version, VERSION));
    let mut state = STATE.lock().unwrap();
    state.step = if release.is_some() { "available" } else { "current" };
    state.message.clear();
    state.release = release.clone();
    Ok(release)
}

fn verify(file: &Path, sha256: &str) -> Result<()> {
    let mut hash = Sha256::new();
    let mut source = std::fs::File::open(file).map_err(|e| e.to_string())?;
    std::io::copy(&mut source, &mut hash).map_err(|e| e.to_string())?;
    let found: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if found == sha256 {
        Ok(())
    } else {
        Err("O arquivo baixado não confere com o publicado. Nada foi alterado.".into())
    }
}

/// Starts the update; progress is read through [`view`].
pub fn start() -> Result<()> {
    if !installed() {
        return Err("Esta cópia não foi instalada pelo instalador".into());
    }
    let release = {
        let mut state = STATE.lock().unwrap();
        if matches!(state.step, "downloading" | "installing") {
            return Ok(());
        }
        let release = state.release.clone().ok_or("Nenhuma atualização disponível")?;
        state.step = "downloading";
        state.message.clear();
        release
    };
    std::thread::spawn(move || {
        let result = download(&release).and_then(|package| {
            set("installing", "");
            install(&package)
        });
        match result {
            Ok(()) => log(&format!("[update] versão {} instalada", release.version)),
            Err(error) => {
                log("[update] a atualização falhou");
                set("failed", &error);
            }
        }
    });
    Ok(())
}

fn download(release: &Release) -> Result<PathBuf> {
    let dir = files::data_dir().join("update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(PACKAGE);
    let limits = ["--fail", "--max-filesize", "200000000", "--max-time", "900", "-o"];
    curl(&[&limits[..], &[&file.to_string_lossy(), &release.url]].concat(), Duration::from_secs(910))
        .map_err(|_| "O download falhou. Verifique a internet e tente de novo.")?;
    verify(&file, &release.sha256)?;
    Ok(file)
}

/// Whether this copy came from the installer; development builds never replace themselves.
pub fn installed() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    #[cfg(target_os = "macos")]
    return bundle(&exe).is_some_and(|app| app.starts_with("/Applications") || app.starts_with(files::home()));
    #[cfg(target_os = "linux")]
    return exe.starts_with("/usr/bin");
    #[cfg(windows)]
    return exe.parent().is_some_and(|dir| dir.join("unins000.exe").exists());
}

/// Tells the user once per version, by opening the settings page.
pub fn watch(open_settings: impl Fn() + Send + 'static) {
    if !installed() {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        let seen = files::data_dir().join("update-seen");
        loop {
            if let Ok(Some(release)) = check() {
                if std::fs::read_to_string(&seen).is_ok_and(|v| v == release.version) {
                    // Already announced; the button stays on the settings page.
                } else if std::fs::write(&seen, &release.version).is_ok() {
                    open_settings();
                }
            }
            std::thread::sleep(Duration::from_secs(12 * 3600));
        }
    });
}

/// The `.app` that contains this executable.
#[cfg(target_os = "macos")]
pub fn bundle(exe: &Path) -> Option<PathBuf> {
    let app = exe.parent()?.parent()?.parent()?;
    app.extension().is_some_and(|e| e == "app").then(|| app.into())
}

#[cfg(target_os = "macos")]
fn install(package: &Path) -> Result<()> {
    let app = std::env::current_exe().ok().and_then(|e| bundle(&e)).ok_or("Instalação não encontrada")?;
    replace_app(package, &app)?;
    if team(&app).is_none() {
        // Without a developer certificate macOS ties the permission to the old build and keeps
        // showing it as granted. Clearing this app's own entry lets "Permitir" work again.
        let args = ["reset", "Accessibility", "com.controldesk.agent2"];
        let _ = process::run("/usr/bin/tccutil", &args, Duration::from_secs(10));
    }
    // The new version asks this one to close.
    let app = app.to_string_lossy();
    process::run("/usr/bin/open", &["-n", &app, "--args", "run"], Duration::from_secs(20)).map(|_| ())
}

#[cfg(target_os = "macos")]
fn team(app: &Path) -> Option<String> {
    // codesign writes this report to stderr.
    let output = std::process::Command::new("/usr/bin/codesign").args(["-dv", "--verbose=2"]).arg(app).output().ok()?;
    let text = String::from_utf8_lossy(&output.stderr).into_owned();
    let team = text.lines().find_map(|l| l.strip_prefix("TeamIdentifier="))?.to_string();
    (team.len() == 10 && team.chars().all(|c| c.is_ascii_alphanumeric())).then_some(team)
}

/// Copies the new app beside the old one, checks it, and only then swaps them.
#[cfg(target_os = "macos")]
fn replace_app(package: &Path, app: &Path) -> Result<()> {
    let long = Duration::from_secs(120);
    let mount = package.with_extension("volume");
    std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    let (fresh, old) = (app.with_extension("new"), app.with_extension("old"));
    let (package, volume) = (package.to_string_lossy(), mount.to_string_lossy());
    let attach = ["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", &volume, &package];
    process::run("/usr/bin/hdiutil", &attach, long).map_err(|_| "O instalador baixado não pôde ser aberto")?;
    let copied = (|| {
        let _ = std::fs::remove_dir_all(&fresh);
        let source = mount.join("Control Desk.app");
        process::run("/usr/bin/ditto", &[&source.to_string_lossy(), &fresh.to_string_lossy()], long)
            .map_err(|_| "Sem permissão para atualizar a pasta Aplicativos. Baixe o instalador e arraste de novo.")?;
        let mut check = vec!["--verify".to_string(), "--deep".into(), "--strict".into()];
        if let Some(team) = team(app) {
            check.push(format!("-R=anchor apple generic and certificate leaf[subject.OU] = \"{team}\""));
        }
        check.push(fresh.to_string_lossy().into_owned());
        let check: Vec<&str> = check.iter().map(String::as_str).collect();
        process::run("/usr/bin/codesign", &check, long).map_err(|_| "A assinatura da nova versão é inválida")?;
        Ok(())
    })();
    let _ = process::run("/usr/bin/hdiutil", &["detach", "-force", &volume], long);
    let swapped = copied.and_then(|()| {
        let _ = std::fs::remove_dir_all(&old);
        std::fs::rename(app, &old).map_err(|_| "Sem permissão para trocar o aplicativo")?;
        std::fs::rename(&fresh, app).map_err(|_| {
            let _ = std::fs::rename(&old, app);
            "Não foi possível trocar o aplicativo. A versão atual foi mantida.".to_string()
        })
    });
    let _ = std::fs::remove_dir_all(if swapped.is_ok() { &old } else { &fresh });
    swapped
}

/// Windows asks for confirmation, then the installer closes this version and opens the new one.
#[cfg(windows)]
fn install(package: &Path) -> Result<()> {
    crate::platform::windows::execute(&package.to_string_lossy(), Some("/SILENT /SUPPRESSMSGBOXES /NORESTART"))
        .map_err(|_| "A atualização foi cancelada".into())
}

/// Ubuntu asks for the user's password in its own window.
#[cfg(target_os = "linux")]
fn install(package: &Path) -> Result<()> {
    let package = package.to_string_lossy();
    process::run("pkexec", &["apt-get", "install", "-y", &package], Duration::from_secs(900))
        .map_err(|_| "A atualização foi cancelada ou não pôde ser instalada")?;
    process::spawn_detached(std::process::Command::new("/usr/bin/control-desk-agent").arg("run"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_ordered() {
        assert!(newer("2.0.0", "2.0.0-alpha.1"));
        assert!(newer("2.10.0", "2.9.9"));
        for (candidate, current) in [("2.0.0", "2.0.0"), ("1.9.9", "2.0.0"), ("2.1.0-beta", "2.1.0"), ("x", "2.0.0")] {
            assert!(!newer(candidate, current), "{candidate} {current}");
        }
    }

    fn release(tag: &str, url: &str, digest: &str) -> String {
        json!({ "tag_name": tag, "assets": [{ "name": PACKAGE, "browser_download_url": url, "digest": digest }] })
            .to_string()
    }

    #[test]
    fn only_verifiable_packages_of_this_project_are_accepted() {
        let digest = format!("sha256:{}", "a".repeat(64));
        let url = format!("{DOWNLOADS}agent-v2.1.0/{PACKAGE}");
        assert_eq!(parse(&release("agent-v2.1.0", &url, &digest)).unwrap().unwrap().version, "2.1.0");
        assert_eq!(parse(&release("app-v9.0.0", &url, &digest)).unwrap(), None);
        assert_eq!(parse(r#"{"tag_name":"agent-v2.1.0","assets":[]}"#).unwrap(), None);
        assert!(parse(&release("agent-v2.1.0", "https://evil.example/x", &digest)).is_err());
        assert!(parse(&release("agent-v2.1.0", &url, "")).is_err());
        assert!(parse("<html>").is_err());
        assert_eq!(parse(r#"{"message":"Not Found"}"#).unwrap(), None);
        assert!(parse(r#"{"message":"API rate limit exceeded"}"#).is_err());
    }

    #[test]
    fn altered_downloads_are_refused() {
        let file = std::env::temp_dir().join(format!("cd-update-{}", std::process::id()));
        std::fs::write(&file, "abc").unwrap();
        assert!(verify(&file, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
        assert!(verify(&file, &"0".repeat(64)).is_err());
        std::fs::remove_file(file).unwrap();
    }

    /// Needs two packages from `packaging/macos/build-dmg.sh`; see `packaging/macos/test-update.sh`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "needs a disk image"]
    fn swaps_the_mac_app_and_keeps_the_old_one_on_failure() {
        let (dmg, app) = (std::env::var("TEST_DMG").unwrap(), PathBuf::from(std::env::var("TEST_APP").unwrap()));
        let marker = app.join("Contents/old-version");
        std::fs::write(&marker, "").unwrap();
        let broken = std::env::temp_dir().join("cd-broken.dmg");
        std::fs::write(&broken, "not an image").unwrap();
        assert!(replace_app(&broken, &app).is_err());
        assert!(marker.exists(), "a bad package changes nothing");
        replace_app(Path::new(&dmg), &app).unwrap();
        assert!(!marker.exists() && app.join("Contents/MacOS/control-desk-agent").exists());
        assert!(!app.with_extension("old").exists() && !app.with_extension("new").exists());
    }
}
