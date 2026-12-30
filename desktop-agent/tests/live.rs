//! Controls a real window. It opens and closes programs, so it only runs when asked:
//! `cargo test --test live -- --ignored`. CI runs it on Ubuntu (X11 and GNOME) and Windows.
#![cfg(any(target_os = "linux", windows))]
use control_desk_agent::agent::Agent;
use control_desk_agent::model::{App, CloseRequest, DeckAction, LaunchRequest};
use control_desk_agent::platform;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TITLE: &str = "control-desk-live";

fn wait(agent: &Arc<Agent>, what: &str, test: impl Fn(&[App]) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let apps = agent.running(false).unwrap();
        if test(&apps) {
            return;
        }
        assert!(Instant::now() < deadline, "{what}: {apps:#?}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
#[ignore = "opens and closes real windows"]
fn lists_focuses_and_closes_real_windows() {
    let agent = Agent::new(platform::native().unwrap());
    let titles = [format!("{TITLE}-one"), format!("{TITLE}-two")];
    // Each window saves what is typed into it.
    let typed = |title: &str| std::env::temp_dir().join(format!("{title}-{}.txt", std::process::id()));
    let mut children: Vec<_> = titles
        .iter()
        .map(|title| {
            if cfg!(windows) {
                let form = format!(
                    "Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='{title}'; \
                     $t=New-Object Windows.Forms.TextBox; $t.Multiline=$true; $f.Controls.Add($t); \
                     $t.Add_TextChanged({{ [IO.File]::WriteAllText('{}', $t.Text, [Text.Encoding]::UTF8) }}); [void]$f.ShowDialog()",
                    typed(title).display()
                );
                Command::new("powershell.exe").args(["-NoProfile", "-Command", &form]).spawn().unwrap()
            } else {
                Command::new(std::env::var("LIVE_TERMINAL").unwrap_or("xterm".into()))
                    .args(["-T", title, "-e", "sh", "-c", "cat > \"$0\""])
                    .arg(typed(title))
                    .spawn()
                    .unwrap()
            }
        })
        .collect();
    let find = |apps: &[App], title: &str| apps.iter().find(|a| a.window_title.as_deref() == Some(title)).cloned();
    wait(&agent, "both windows listed", |apps| titles.iter().all(|t| find(apps, t).is_some()));
    for title in &titles {
        let window = find(&agent.running(false).unwrap(), title).unwrap();
        let request = LaunchRequest {
            target: window.app_name.clone(),
            pid: window.pid,
            stable_window_id: window.stable_window_id.clone(),
            ..Default::default()
        };
        agent.launch(&request).unwrap();
        wait(&agent, "requested window is active", |apps| find(apps, title).is_some_and(|w| w.is_active));
    }
    let text = "Ação à moda 😀~\n";
    agent.run_deck(&[DeckAction { kind: "text".into(), value: text.into(), ..Default::default() }]).unwrap();
    let read =
        |title| std::fs::read_to_string(typed(title)).unwrap_or_default().replace("\r\n", "\n").replace('\u{feff}', "");
    wait(&agent, "text typed into the second window", |_| read(&titles[1]) == text);
    assert_eq!(read(&titles[0]), "", "nothing reaches the other window");
    let first = find(&agent.running(false).unwrap(), &titles[0]).unwrap();
    let request = CloseRequest {
        target: first.app_name,
        pid: first.pid,
        stable_window_id: first.stable_window_id,
        ..Default::default()
    };
    agent.close(&request).unwrap();
    wait(&agent, "only the requested window closed", |apps| {
        find(apps, &titles[0]).is_none() && find(apps, &titles[1]).is_some()
    });
    for child in &mut children {
        let _ = child.kill();
        let _ = child.wait();
    }
}
