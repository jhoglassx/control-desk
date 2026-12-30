#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use control_desk_agent::agent::Agent;
use control_desk_agent::auth::Auth;
use control_desk_agent::logging::log;
use control_desk_agent::{autostart, files, logging, platform, process, server, update, Result, VERSION};
use std::sync::Arc;
use std::time::Duration;

const HELP: &str = "Control Desk Agent

  control-desk-agent            inicia o agente e abre a tela de configuração
  control-desk-agent run        inicia sem abrir a configuração
  control-desk-agent autostart on|off
  control-desk-agent allow-windows  pede ou instala a permissão de controlar janelas
  control-desk-agent windows    mostra o que o agente enxerga (diagnóstico)
  control-desk-agent version

Variáveis: CONTROL_DESK_PORT (8741), CONTROL_DESK_BIND (0.0.0.0), CONTROL_DESK_HOME";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run(true),
        ["run"] => run(false),
        ["autostart", "on"] => autostart::set(true),
        ["autostart", "off"] => autostart::set(false),
        ["allow-windows"] => platform::native().and_then(|p| p.request_window_access()).map(|text| println!("{text}")),
        ["windows"] => diagnose(),
        ["version"] | ["--version"] => {
            println!("{VERSION}");
            Ok(())
        }
        _ => {
            println!("{HELP}");
            Ok(())
        }
    };
    if let Err(error) = result {
        log(&format!("[agent] {error}"));
        std::process::exit(1);
    }
}

fn diagnose() -> Result<()> {
    let agent = Agent::new(platform::native()?);
    println!("sistema: {}  acesso às janelas: {:?}", agent.platform().os_name(), agent.platform().window_access());
    for app in agent.running(true)? {
        println!(
            "{} {} id={} monitor={} fixo={} ícone={}",
            if app.is_active { "*" } else { " " },
            app.name,
            app.stable_window_id.as_deref().unwrap_or("-"),
            app.monitor_index,
            app.is_dock_pinned,
            app.icon_base64.is_some(),
        );
    }
    let catalog = agent.devices();
    for device in catalog.devices {
        println!(
            "  {} [{}] nível={:?} mudo={:?} padrão={:?} {:?}",
            device.name, device.kind, device.level, device.muted, device.is_default, device.capabilities
        );
    }
    println!("  avisos: {:?}", catalog.diagnostics);
    Ok(())
}

fn open_settings(port: u16) {
    let url = format!("http://127.0.0.1:{port}/");
    if let Ok(platform) = platform::native() {
        let _ = platform.open_url(&url, None);
    }
}

/// Calls the agent that already owns the port, if any.
fn ask(port: u16, method: &str, path: &str) -> Option<serde_json::Value> {
    use std::io::{Read, Write};
    let address = ([127, 0, 0, 1], port).into();
    let mut stream = std::net::TcpStream::connect_timeout(&address, Duration::from_millis(500)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let request = format!("{method} {path} HTTP/1.0\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;
    let mut text = String::new();
    let _ = stream.take(16_384).read_to_string(&mut text);
    serde_json::from_str(text.split_once("\r\n\r\n")?.1).ok()
}

/// Makes room for this version. Returns false when the agent already running should stay.
fn take_over(port: u16) -> bool {
    let Some(health) = ask(port, "GET", "/health").filter(|h| h["windowListerVersion"].is_number()) else {
        return true;
    };
    let version = health["version"].as_str().unwrap_or_default();
    if !update::newer(VERSION, version) {
        return false;
    }
    if health["features"].is_array() {
        ask(port, "POST", "/setup/quit");
    } else {
        #[cfg(target_os = "macos")]
        if !(update::installed() && autostart::retire_previous_agent()) {
            return false;
        }
        #[cfg(not(target_os = "macos"))]
        return false;
    }
    for _ in 0..50 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// Someone who just installed expects it to keep working after a restart. It can be turned off
/// on the settings page, and that choice is kept.
fn first_run(dir: &std::path::Path) {
    let marker = dir.join("autostart-chosen");
    if update::installed() && !marker.exists() && autostart::set(true).is_ok() {
        let _ = std::fs::write(marker, "");
    }
}

fn run(open: bool) -> Result<()> {
    #[cfg(target_os = "macos")]
    if platform::macos::opened_outside_applications() {
        return Ok(());
    }
    let port = std::env::var("CONTROL_DESK_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8741);
    let bind = std::env::var("CONTROL_DESK_BIND").unwrap_or_else(|_| "0.0.0.0".into());
    let dir = files::data_dir();
    let auth = Arc::new(Auth::open(&dir)?);
    let deck = Arc::new(control_desk_agent::deck::Deck::open(&dir));
    logging::init(dir.join("agent-native.log"));
    if !take_over(port) {
        if open {
            open_settings(port);
        }
        return Err(format!("já existe um agente na porta {port}"));
    }
    first_run(&dir);
    update::watch(move || open_settings(port));
    let agent = Agent::new(platform::native()?);
    let network = std::thread::spawn(move || -> Result<()> {
        let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
        runtime.block_on(async {
            let listener = tokio::net::TcpListener::bind((bind.as_str(), port))
                .await
                .map_err(|e| format!("não foi possível abrir a porta {port}: {e}"))?;
            agent.start_watching();
            let _announcement = announce(port).map_err(|e| log(&format!("[mdns] {e}")));
            log(&format!("[agent] {VERSION} na porta {port}"));
            if open {
                open_settings(port);
            }
            server::serve(server::Context::new(agent, auth, deck, port), listener).await
        })
    });
    // macOS only refreshes NSWorkspace, and reports clicks on the app's icon, on the main thread.
    #[cfg(target_os = "macos")]
    platform::macos::run_app(move || open_settings(port), || network.is_finished());
    network.join().unwrap_or_else(|_| Err("o servidor parou".into()))
}

fn machine_name() -> String {
    let short = Duration::from_secs(2);
    let name = if cfg!(target_os = "macos") {
        process::run("/usr/sbin/scutil", &["--get", "ComputerName"], short).ok()
    } else if cfg!(windows) {
        std::env::var("COMPUTERNAME").ok()
    } else {
        std::fs::read_to_string("/etc/hostname").ok()
    };
    name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Computador".into())
}

/// Advertises `_controldesk._tcp` so phones find this computer.
fn announce(port: u16) -> std::result::Result<mdns_sd::ServiceDaemon, String> {
    let daemon = mdns_sd::ServiceDaemon::new().map_err(|e| e.to_string())?;
    let mut name = format!("ControlDesk-{}", machine_name());
    while name.len() > 63 {
        name.pop();
    }
    let host: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let properties = [("version", VERSION)];
    let service = mdns_sd::ServiceInfo::new(
        "_controldesk._tcp.local.",
        &name,
        &format!("{host}.local."),
        "",
        port,
        &properties[..],
    )
    .map_err(|e| e.to_string())?
    .enable_addr_auto();
    daemon.register(service).map_err(|e| e.to_string())?;
    Ok(daemon)
}
