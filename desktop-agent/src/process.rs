//! Child processes: both pipes are drained while waiting, so large output cannot deadlock.
use crate::Result;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

pub fn run(program: &str, args: &[&str], timeout: Duration) -> Result<String> {
    let output = output(program, args, None, timeout)?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let detail: String = if stderr.is_empty() { stdout } else { stderr };
    Err(if detail.is_empty() { format!("{program} falhou") } else { detail.chars().take(600).collect() })
}

/// Runs a program to the end, whatever its exit code. `input` goes to its stdin.
pub fn output(program: &str, args: &[&str], input: Option<String>, timeout: Duration) -> Result<Output> {
    let mut command = Command::new(program);
    command.args(args).env("LC_ALL", "C.UTF-8");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    if let (Some(mut stdin), Some(input)) = (child.stdin.take(), input) {
        std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
    }
    let mut out = child.stdout.take().unwrap();
    let mut err = child.stderr.take().unwrap();
    let out = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = out.read_to_end(&mut buffer);
        buffer
    });
    let err = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = err.read_to_end(&mut buffer);
        buffer
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{program}: tempo limite excedido"));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    Ok(Output { status, stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
}

/// The curl that comes with macOS and Windows 10; the Ubuntu package depends on it.
pub fn curl() -> String {
    if cfg!(windows) {
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
        windows.join(r"System32\curl.exe").to_string_lossy().into_owned()
    } else {
        "/usr/bin/curl".into()
    }
}

/// Starts a program that must outlive the agent, reaping it so no zombie is left behind.
pub fn spawn_detached(command: &mut Command) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child =
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn output_larger_than_the_pipe_is_complete() {
        let out = run("head", &["-c", "300000", "/dev/zero"], Duration::from_secs(5)).unwrap();
        assert_eq!(out.len(), 300_000);
    }

    #[test]
    fn timeout_and_failure_are_errors() {
        assert!(run("sleep", &["5"], Duration::from_millis(100)).is_err());
        assert!(run("false", &[], Duration::from_secs(2)).is_err());
    }
}
