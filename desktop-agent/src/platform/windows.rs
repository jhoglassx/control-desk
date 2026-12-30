//! Windows: Win32 for windows and keys, the shell for applications, Core Audio for sound.
use super::{AudioAction, Platform, SUSPEND_UNSUPPORTED};
use crate::keys::{self, Combo, Key, Modifier, Piece};
use crate::model::*;
use crate::{process, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, Interface, BOOL, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Foundation::TypedEventHandler;
use windows::Media::Core::MediaSource;
use windows::Media::Playback::MediaPlayer;
use windows::Storage::StorageFile;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_SUCCESS, HANDLE, HWND, LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::EnhancedStorage::PKEY_FileDescription;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{
    GetPwrCapabilities, GetSystemPowerStatus, IsPwrSuspendAllowed, SetSuspendState, SYSTEM_POWER_CAPABILITIES,
    SYSTEM_POWER_STATUS,
};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const APPS_FOLDER: &str = "shell:AppsFolder\\";
const GONE: &str = "A janela não está mais disponível. Atualize a lista.";

#[derive(Default)]
pub struct Windows {
    names: Mutex<HashMap<String, String>>,
}

/// COM must be ready on whichever worker thread runs the call; repeating this is harmless.
fn com() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn narrow(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

fn fail(error: windows::core::Error) -> String {
    format!("Windows: {}", error.message())
}

/// Takes ownership of a string allocated by COM.
fn take(text: PWSTR) -> String {
    let value = unsafe { text.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(text.0 as *const _)) };
    value
}

unsafe extern "system" fn collect_window(window: HWND, list: LPARAM) -> BOOL {
    (*(list.0 as *mut Vec<HWND>)).push(window);
    true.into()
}

/// The same windows Alt+Tab shows.
fn is_app_window(window: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(window).as_bool() {
            return false;
        }
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        let owned = GetWindow(window, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if style & WS_EX_TOOLWINDOW.0 != 0 || (owned && style & WS_EX_APPWINDOW.0 == 0) {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
        // 2 means another virtual desktop, which is still a real window.
        (cloaked == 0 || cloaked == 2) && GetWindowTextLengthW(window) > 0
    }
}

fn process_path(pid: u32) -> (Option<String>, Option<String>) {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return (None, None) };
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let named = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size);
        let path = named.is_ok().then(|| String::from_utf16_lossy(&buffer[..size as usize]));
        let mut id = [0u16; 256];
        let mut length = id.len() as u32;
        let packaged = GetApplicationUserModelId(handle, &mut length, Some(PWSTR(id.as_mut_ptr()))).is_ok();
        let _ = CloseHandle(handle);
        (path, packaged.then(|| narrow(&id)).filter(|i| i.contains('!')))
    }
}

/// Store apps share one host process, so their identity comes from the window.
fn window_app_id(window: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(window).ok()?;
        let value = store.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string();
        Some(value).filter(|v| v.contains('!'))
    }
}

fn shell_item(path: &str) -> Option<IShellItem2> {
    let path = wide(path);
    unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None).ok() }
}

fn stem(path: &str) -> String {
    Path::new(path).file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn resolve_link(link: &Path) -> Option<String> {
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = shell.cast().ok()?;
        let path = wide(&link.to_string_lossy());
        file.Load(PCWSTR(path.as_ptr()), STGM_READ).ok()?;
        let mut target = [0u16; 1024];
        shell.GetPath(&mut target, std::ptr::null_mut(), 0).ok()?;
        let mut arguments = [0u16; 1024];
        let _ = shell.GetArguments(&mut arguments);
        let target = narrow(&target);
        if !target.to_lowercase().ends_with(".exe") {
            return None;
        }
        // A link with arguments (web apps, launchers) is a different application from its program.
        Some(if arguments[0] == 0 { target } else { link.to_string_lossy().into_owned() })
    }
}

fn links(folder: &Path, depth: u32, found: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() && depth > 0 {
            links(&path, depth - 1, found);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            if let Some(target) = resolve_link(&path) {
                found.push((stem(&path.to_string_lossy()), target));
            }
        }
    }
}

fn folder(variable: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(variable).unwrap_or_default()).join(rest)
}

fn store_apps() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let Some(root) = shell_item("shell:AppsFolder") else { return found };
    unsafe {
        let Ok(items) = root.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return found };
        loop {
            let mut next = [None];
            if items.Next(&mut next, None).is_err() {
                break;
            }
            let Some(item) = next[0].take() else { break };
            let id = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).map(take).unwrap_or_default();
            if id.contains('!') {
                let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(take).unwrap_or_else(|_| id.clone());
                found.push((name, format!("{APPS_FOLDER}{id}")));
            }
        }
    }
    found
}

pub fn execute(file: &str, arguments: Option<&str>) -> Result<()> {
    let file = wide(file);
    let arguments = arguments.map(wide);
    let parameters = arguments.as_ref().map_or(PCWSTR::null(), |a| PCWSTR(a.as_ptr()));
    let result = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(file.as_ptr()), parameters, None, SW_SHOWNORMAL) };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err("O Windows recusou a abertura".into())
    }
}

fn window_of(app: &App) -> Result<HWND> {
    let id = app.stable_window_id.as_deref().and_then(|i| i.parse::<isize>().ok()).ok_or(GONE)?;
    let window = HWND(id as *mut _);
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    if pid != 0 && app.pid.is_none_or(|p| p as u32 == pid) {
        Ok(window)
    } else {
        Err(GONE.into())
    }
}

fn key_input(code: u16, up: bool) -> INPUT {
    // Navigation, media and Windows keys live on the extended part of the keyboard.
    let extended = matches!(code, 0x21..=0x28 | 0x2E | 0x5B | 0xB0..=0xB3);
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let ki = KEYBDINPUT { wVk: VIRTUAL_KEY(code), dwFlags: flags, ..Default::default() };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

/// A character by itself, independent of the keyboard layout.
fn unicode_input(unit: u16, up: bool) -> INPUT {
    let flags = if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE };
    let ki = KEYBDINPUT { wScan: unit, dwFlags: flags, ..Default::default() };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

fn send(inputs: &[INPUT]) -> Result<()> {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("O Windows bloqueou o envio de teclas".into())
    }
}

/// A number set by an administrator; `None` when there is no such rule.
fn policy(key: &str, name: &str) -> Option<u32> {
    let text = process::run("reg", &["query", key, "/v", name], Duration::from_secs(3)).ok()?;
    registry_number(&text)
}

fn registry_number(text: &str) -> Option<u32> {
    u32::from_str_radix(text.split_whitespace().last()?.strip_prefix("0x")?, 16).ok()
}

/// Modern Standby computers have no classic sleep: they sleep by turning the screen off.
fn modern_standby() -> bool {
    let mut power = SYSTEM_POWER_CAPABILITIES::default();
    unsafe { GetPwrCapabilities(&mut power) && power.AoAc }
}

/// Ordinary users hold the right to suspend, but it starts switched off in each process.
fn enable_suspend_right() -> windows::core::Result<bool> {
    unsafe {
        let mut right = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        right.Privileges[0] = LUID_AND_ATTRIBUTES { Attributes: SE_PRIVILEGE_ENABLED, ..Default::default() };
        LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut right.Privileges[0].Luid)?;
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut token)?;
        let adjusted = AdjustTokenPrivileges(token, false, Some(&right), 0, None, None);
        // It also succeeds when the user lacks the right; only the last error tells.
        let granted = GetLastError() == ERROR_SUCCESS;
        let _ = CloseHandle(token);
        adjusted.map(|_| granted)
    }
}

impl Windows {
    pub fn new() -> Self {
        Self::default()
    }

    fn display_name(&self, path: &str) -> String {
        if let Some(name) = self.names.lock().unwrap().get(path) {
            return name.clone();
        }
        let item = shell_item(path);
        let described = item.as_ref().and_then(|i| unsafe {
            if path.starts_with(APPS_FOLDER) {
                i.GetDisplayName(SIGDN_NORMALDISPLAY).ok().map(take)
            } else {
                i.GetString(&PKEY_FileDescription).ok().map(take)
            }
        });
        let name = described.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| stem(path));
        self.names.lock().unwrap().insert(path.into(), name.clone());
        name
    }

    /// For the live tests, which type into a window they choose.
    pub fn focus_window(&self, app: &App) -> Result<()> {
        let window = window_of(app)?;
        unsafe {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            // Windows only lets the process that has the user's input change the foreground window.
            let current = GetCurrentThreadId();
            let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
            let attached = front != 0 && front != current && AttachThreadInput(current, front, true).as_bool();
            let _ = BringWindowToTop(window);
            let _ = SetForegroundWindow(window);
            if attached {
                let _ = AttachThreadInput(current, front, false);
            }
            if GetForegroundWindow() != window {
                send(&[key_input(VK_MENU.0, false), key_input(VK_MENU.0, true)])?;
                let _ = SetForegroundWindow(window);
            }
        }
        for _ in 0..10 {
            if unsafe { GetForegroundWindow() } == window {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        Err("O Windows não permitiu trazer a janela para a frente".into())
    }

    fn close_window(&self, app: &App) -> Result<()> {
        let window = window_of(app)?;
        unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .map_err(|_| "O Windows não permitiu fechar esta janela (ela pode estar em modo administrador)".into())
    }
}

impl Platform for Windows {
    fn os_name(&self) -> &'static str {
        "windows"
    }

    fn window_access(&self) -> Option<bool> {
        None
    }

    fn request_window_access(&self) -> Result<String> {
        Ok(String::new())
    }

    fn windows(&self) -> Result<Vec<App>> {
        com();
        let mut handles: Vec<HWND> = Vec::new();
        unsafe {
            EnumWindows(Some(collect_window), LPARAM(&mut handles as *mut _ as isize)).map_err(fail)?;
        }
        let front = unsafe { GetForegroundWindow() };
        let mut rows: Vec<App> = Vec::new();
        for window in handles.into_iter().filter(|w| is_app_window(*w)) {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
            let (exe, package) = process_path(pid);
            let path = window_app_id(window).or(package).map(|id| format!("{APPS_FOLDER}{id}")).or(exe);
            let app_name = path.as_deref().map_or_else(|| "Aplicativo".into(), |p| self.display_name(p));
            let mut buffer = [0u16; 512];
            let length = unsafe { GetWindowTextW(window, &mut buffer) } as usize;
            let title = String::from_utf16_lossy(&buffer[..length]);
            rows.push(App {
                name: if title == app_name { title.clone() } else { format!("{app_name} · {title}") },
                app_name,
                pid: Some(pid as i32),
                window_title: Some(title),
                stable_window_id: Some((window.0 as isize).to_string()),
                is_active: window == front,
                is_visible: true,
                bundle_path: path,
                ..Default::default()
            });
        }
        // EnumWindows follows focus order; sort by handle so a click does not reorder the list.
        rows.sort_by_key(|r| r.stable_window_id.as_ref().and_then(|i| i.parse::<isize>().ok()));
        Ok(rows)
    }

    fn installed(&self) -> Vec<(String, String)> {
        com();
        let mut found = Vec::new();
        for variable in ["APPDATA", "ProgramData"] {
            links(&folder(variable, r"Microsoft\Windows\Start Menu\Programs"), 4, &mut found);
        }
        found.extend(store_apps());
        found
    }

    fn icon(&self, path: &str) -> Option<Vec<u8>> {
        com();
        let factory: IShellItemImageFactory = shell_item(path)?.cast().ok()?;
        unsafe {
            let bitmap = factory.GetImage(SIZE { cx: 72, cy: 72 }, SIIGBF_ICONONLY).ok()?;
            let png = bitmap_png(bitmap);
            let _ = DeleteObject(bitmap.into());
            png
        }
    }

    fn open_app(&self, target: &str, project: Option<&str>) -> Result<()> {
        com();
        let lower = target.to_lowercase();
        let known = Path::new(target).is_absolute() && (lower.ends_with(".exe") || lower.ends_with(".lnk"));
        let file = if known {
            if !Path::new(target).is_file() {
                return Err("O aplicativo não está mais neste caminho. Atualize o atalho.".into());
            }
            target.to_string()
        } else if lower.starts_with(&APPS_FOLDER.to_lowercase()) {
            target.to_string()
        } else {
            let wanted =
                |(name, path): &(String, String)| name.to_lowercase() == lower || stem(path).to_lowercase() == lower;
            self.installed().into_iter().find(wanted).ok_or("Aplicativo não encontrado. Atualize o atalho.")?.1
        };
        let arguments = project.map(|p| format!("\"{}\"", if p.len() > 3 { p.trim_end_matches('\\') } else { p }));
        if arguments.as_ref().is_some_and(|a| a.matches('"').count() != 2) {
            return Err("Caminho inválido".into());
        }
        execute(&file, arguments.as_deref())
    }

    fn quit_app(&self, app: &App) -> Result<()> {
        // Programs end when their last window closes.
        let mut outcome = Ok(());
        // Store apps share one host process: the identity keeps the others open.
        for window in self.windows()?.iter().filter(|w| w.pid == app.pid && w.bundle_path == app.bundle_path) {
            outcome = outcome.and(self.close_window(window));
        }
        outcome
    }

    fn open_url(&self, url: &str) -> Result<()> {
        com();
        execute(url, None)
    }

    fn send_keys(&self, combo: &Combo) -> Result<()> {
        let mut codes: Vec<u16> = combo
            .modifiers
            .iter()
            .map(|m| match m {
                Modifier::Ctrl => 0x11,
                Modifier::Shift => 0x10,
                Modifier::Alt => 0x12,
                Modifier::Meta => 0x5B,
            })
            .collect();
        codes.push(virtual_key(combo.key)?);
        let down = codes.iter().map(|c| key_input(*c, false));
        let up = codes.iter().rev().map(|c| key_input(*c, true));
        send(&down.chain(up).collect::<Vec<_>>())
    }

    fn type_text(&self, text: &str) -> Result<()> {
        // Short bursts, because some programs lose input that arrives all at once.
        keys::pieces(text, 20).iter().try_for_each(|piece| {
            let inputs: Vec<INPUT> = match piece {
                Piece::Key(key) => {
                    let code = virtual_key(*key)?;
                    vec![key_input(code, false), key_input(code, true)]
                }
                Piece::Text(units) => {
                    units.iter().flat_map(|u| [unicode_input(*u, false), unicode_input(*u, true)]).collect()
                }
            };
            send(&inputs)?;
            std::thread::sleep(Duration::from_millis(10));
            Ok(())
        })
    }

    /// The system's media player, without a window and inside this process.
    fn play_sound(&self, path: &Path, started: &dyn Fn(), stopped: &dyn Fn() -> bool) -> Result<()> {
        com();
        let (sender, events) = channel();
        let (opened, ended, failed) = (sender.clone(), sender.clone(), sender.clone());
        let open = || -> windows::core::Result<MediaPlayer> {
            let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
            let player = MediaPlayer::new()?;
            player.CommandManager()?.SetIsEnabled(false)?; // keeps the media keys for other programs
            player.MediaOpened(&TypedEventHandler::new(move |_, _| {
                let _ = opened.send(SoundEvent::Opened);
                Ok(())
            }))?;
            player.MediaEnded(&TypedEventHandler::new(move |_, _| {
                let _ = ended.send(SoundEvent::Ended);
                Ok(())
            }))?;
            player.MediaFailed(&TypedEventHandler::new(move |_, _| {
                let _ = failed.send(SoundEvent::Failed);
                Ok(())
            }))?;
            player.SetSource(&MediaSource::CreateFromStorageFile(&file)?)?;
            player.Play()?;
            Ok(player)
        };
        let player = open().map_err(fail)?;
        let begin = Instant::now();
        let mut playing = false;
        let result = loop {
            if stopped() {
                break Ok(());
            }
            match events.recv_timeout(Duration::from_millis(50)) {
                Ok(SoundEvent::Opened) => {
                    playing = true;
                    started();
                }
                Ok(SoundEvent::Ended) => break Ok(()),
                Err(_) if playing || begin.elapsed() < Duration::from_secs(5) => {}
                _ => break Err("O Windows não conseguiu tocar este arquivo".into()),
            }
        };
        let _ = player.Close();
        result
    }

    fn audio_devices(&self) -> Result<Vec<Device>> {
        com();
        audio::devices().map_err(fail)
    }

    fn audio_action(&self, device: &Device, action: AudioAction) -> Result<()> {
        com();
        audio::act(device, action).map_err(fail)
    }

    fn lock(&self) -> Result<()> {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\System";
        if policy(key, "DisableLockWorkstation").is_some_and(|v| v != 0) {
            return Err("O bloqueio de tela foi desativado pelo administrador deste computador.".into());
        }
        unsafe { LockWorkStation() }.map_err(|_| "O Windows recusou o bloqueio da tela.".into())
    }

    fn check_suspend(&self) -> Result<()> {
        if modern_standby() {
            return Ok(());
        }
        if !unsafe { IsPwrSuspendAllowed() } {
            return Err(SUSPEND_UNSUPPORTED.into());
        }
        let mut status = SYSTEM_POWER_STATUS::default();
        let battery = unsafe { GetSystemPowerStatus(&mut status) }.is_ok() && status.ACLineStatus == 0;
        // "Allow standby states (S1-S3) when sleeping"
        let key = r"HKLM\SOFTWARE\Policies\Microsoft\Power\PowerSettings\abfc2519-3608-4c2a-94ea-171b0ed546ab";
        let forbidden = policy(key, if battery { "DCSettingIndex" } else { "ACSettingIndex" }) == Some(0);
        if forbidden || !enable_suspend_right().unwrap_or(false) {
            return Err("O administrador deste computador não permite suspender.".into());
        }
        Ok(())
    }

    fn suspend(&self) -> Result<()> {
        unsafe {
            if modern_standby() {
                let screen_off = LPARAM(2);
                return PostMessageW(Some(HWND_BROADCAST), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), screen_off)
                    .map_err(fail);
            }
            if SetSuspendState(false, false, false) {
                Ok(())
            } else {
                Err(fail(windows::core::Error::from_win32()))
            }
        }
    }
}

enum SoundEvent {
    Opened,
    Ended,
    Failed,
}

fn virtual_key(key: Key) -> Result<u16> {
    Ok(match key {
        Key::Char(c) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u16,
        // Punctuation depends on the keyboard layout, so ask Windows where the character is.
        Key::Char(c) => match unsafe { VkKeyScanW(c as u16) } {
            -1 => return Err("Tecla não disponível neste layout de teclado".into()),
            code => code as u16 & 0xFF,
        },
        Key::Function(n) => 0x6F + n as u16,
        Key::Enter => 0x0D,
        Key::Escape => 0x1B,
        Key::Tab => 0x09,
        Key::Space => 0x20,
        Key::Backspace => 0x08,
        Key::Delete => 0x2E,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::End => 0x23,
        Key::Home => 0x24,
        Key::Left => 0x25,
        Key::Up => 0x26,
        Key::Right => 0x27,
        Key::Down => 0x28,
        Key::NextTrack => 0xB0,
        Key::PreviousTrack => 0xB1,
        Key::PlayPause => 0xB3,
    })
}

fn bitmap_png(bitmap: HBITMAP) -> Option<Vec<u8>> {
    let mut size = BITMAP::default();
    let mut pixels;
    unsafe {
        GetObjectW(bitmap.into(), std::mem::size_of::<BITMAP>() as i32, Some((&mut size as *mut BITMAP).cast()));
        let (width, height) = (size.bmWidth, size.bmHeight.abs());
        if !(1..=512).contains(&width) || !(1..=512).contains(&height) {
            return None;
        }
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top row first
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let mut info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        pixels = vec![0u8; (width * height * 4) as usize];
        let screen = GetDC(None);
        let lines =
            GetDIBits(screen, bitmap, 0, height as u32, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, screen);
        if lines == 0 {
            return None;
        }
    }
    premultiplied_bgra_to_rgba(&mut pixels);
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, size.bmWidth as u32, size.bmHeight.unsigned_abs());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&pixels).ok()?;
    Some(out)
}

fn premultiplied_bgra_to_rgba(pixels: &mut [u8]) {
    let opaque = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        if opaque {
            pixel[3] = 255; // the bitmap had no alpha channel
        } else if pixel[3] != 0 {
            let alpha = pixel[3] as u32;
            for channel in &mut pixel[..3] {
                *channel = (*channel as u32 * 255 / alpha).min(255) as u8;
            }
        }
    }
}

mod audio {
    use super::*;
    use windows::core::{IUnknown, IUnknown_Vtbl, HRESULT};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::*;

    type Outcome<T> = windows::core::Result<T>;
    const ADAPTER: &str = "windows.coreaudio";

    // Windows has no public call to change the default device; this is what its own panel uses.
    #[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    unsafe trait IPolicyConfig: IUnknown {
        unsafe fn unused_get_mix_format(&self) -> HRESULT;
        unsafe fn unused_get_device_format(&self) -> HRESULT;
        unsafe fn unused_reset_device_format(&self) -> HRESULT;
        unsafe fn unused_set_device_format(&self) -> HRESULT;
        unsafe fn unused_get_processing_period(&self) -> HRESULT;
        unsafe fn unused_set_processing_period(&self) -> HRESULT;
        unsafe fn unused_get_share_mode(&self) -> HRESULT;
        unsafe fn unused_set_share_mode(&self) -> HRESULT;
        unsafe fn unused_get_property_value(&self) -> HRESULT;
        unsafe fn unused_set_property_value(&self) -> HRESULT;
        unsafe fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
    }
    const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

    fn enumerator() -> Outcome<IMMDeviceEnumerator> {
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
    }

    pub fn devices() -> Outcome<Vec<Device>> {
        let enumerator = enumerator()?;
        let mut devices = Vec::new();
        for (flow, kind) in [(eCapture, AUDIO_INPUT), (eRender, AUDIO_OUTPUT)] {
            unsafe {
                let default = enumerator.GetDefaultAudioEndpoint(flow, eConsole).and_then(|d| d.GetId()).map(take).ok();
                let list = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
                for index in 0..list.GetCount()? {
                    let endpoint = list.Item(index)?;
                    let id = take(endpoint.GetId()?);
                    let store = endpoint.OpenPropertyStore(STGM_READ)?;
                    let name = store.GetValue(&PKEY_Device_FriendlyName).map(|v| v.to_string()).unwrap_or_default();
                    let volume: Outcome<IAudioEndpointVolume> = endpoint.Activate(CLSCTX_ALL, None);
                    let level = volume.as_ref().ok().and_then(|v| v.GetMasterVolumeLevelScalar().ok());
                    let muted = volume.as_ref().ok().and_then(|v| v.GetMute().ok());
                    let mut capabilities = vec!["SET_DEFAULT".to_string()];
                    if volume.is_ok() {
                        capabilities.extend(["SET_MUTED".to_string(), "SET_LEVEL".to_string()]);
                    }
                    devices.push(Device {
                        is_default: Some(default.as_deref() == Some(id.as_str())),
                        id: format!("{ADAPTER}:{id}"),
                        name,
                        kind: kind.into(),
                        capabilities,
                        muted: muted.map(|m| m.as_bool()),
                        level: level.map(|l| (l * 100.0).round() as i32),
                    });
                }
            }
        }
        Ok(devices)
    }

    pub fn act(device: &Device, action: AudioAction) -> Outcome<()> {
        let id = wide(device.id.strip_prefix("windows.coreaudio:").unwrap_or(""));
        let id = PCWSTR(id.as_ptr());
        unsafe {
            if action == AudioAction::Default {
                let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
                for role in [eConsole, eMultimedia, eCommunications] {
                    policy.set_default_endpoint(id, role).ok()?;
                }
                return Ok(());
            }
            let endpoint = enumerator()?.GetDevice(id)?;
            let volume: IAudioEndpointVolume = endpoint.Activate(CLSCTX_ALL, None)?;
            match action {
                AudioAction::Level(level) => volume.SetMasterVolumeLevelScalar(level as f32 / 100.0, std::ptr::null()),
                AudioAction::Muted(muted) => volume.SetMute(muted, std::ptr::null()),
                AudioAction::Default => Ok(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers_from_the_registry_tool() {
        assert_eq!(registry_number("\r\nHKEY_CURRENT_USER\\X\r\n    Name    REG_DWORD    0x1f\r\n\r\n"), Some(31));
        assert_eq!(registry_number("    Name    REG_SZ    text"), None);
    }

    #[test]
    fn icon_pixels_are_converted() {
        let mut pixels = [10, 20, 40, 128, 0, 0, 0, 0];
        premultiplied_bgra_to_rgba(&mut pixels);
        assert_eq!(pixels, [79, 39, 19, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn reads_this_computer_without_changing_it() {
        let system = Windows::new();
        system.windows().unwrap();
        assert!(!system.installed().is_empty());
        let explorer = format!(r"{}\explorer.exe", std::env::var("WINDIR").unwrap());
        assert_eq!(&system.icon(&explorer).expect("icon")[1..4], b"PNG");
        let _ = system.audio_devices(); // build servers may have no sound service
    }
}
