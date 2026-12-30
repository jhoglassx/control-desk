//! macOS: NSWorkspace for applications, Accessibility for windows, CoreAudio for sound.
#![allow(unused_unsafe)]
use super::{AudioAction, Platform, CAMERA_MODES, SUSPEND_BLOCKED, SUSPEND_UNSUPPORTED};
use crate::keys::{self, Combo, Key, Modifier, Piece};
use crate::model::*;
use crate::{process, Result};
use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFRelease, CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBitmapImageFileType, NSBitmapImageRep,
    NSDeviceRGBColorSpace, NSEventMask, NSGraphicsContext, NSRunningApplication, NSSound, NSWorkspace,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSDictionary, NSObject, NSPoint, NSRect, NSSize, NSString};
use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

type AXUIElementRef = *const c_void;
type CGEventRef = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(element: AXUIElementRef, name: CFStringRef, value: *mut CFTypeRef) -> i32;
    fn AXUIElementSetAttributeValue(element: AXUIElementRef, name: CFStringRef, value: CFTypeRef) -> i32;
    fn AXUIElementPerformAction(element: AXUIElementRef, name: CFStringRef) -> i32;
    fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, seconds: f32) -> i32;
    /// Private but stable since 10.6; gives the CGWindowID behind an accessibility window.
    fn _AXUIElementGetWindow(element: AXUIElementRef, id: *mut u32) -> i32;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut c_void) -> u8;
    fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> Rect;
    fn CGEventCreateKeyboardEvent(source: *const c_void, key: u16, down: bool) -> CGEventRef;
    fn CGEventSetFlags(event: CGEventRef, flags: u64);
    fn CGEventKeyboardSetUnicodeString(event: CGEventRef, length: usize, text: *const u16);
    fn CGEventPost(tap: u32, event: CGEventRef);
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOPMSleepEnabled() -> c_int;
}

extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

static OPEN: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        /// The user clicked the app again while it was already running.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _app: &NSApplication, _visible: bool) -> bool {
            if let Some(open) = OPEN.get() {
                open();
            }
            false
        }
    }
);

/// Runs the main thread's event loop until `finished`.
pub fn run_app(open: impl Fn() + Send + Sync + 'static, finished: impl Fn() -> bool) {
    let Some(main) = MainThreadMarker::new() else { return };
    let _ = OPEN.set(Box::new(open));
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let delegate: Retained<AppDelegate> = unsafe { msg_send![AppDelegate::alloc(main), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    unsafe { app.finishLaunching() };
    while !finished() {
        autoreleasepool(|_| unsafe {
            let until = NSDate::dateWithTimeIntervalSinceNow(0.5);
            let event = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                NSEventMask::Any,
                Some(&until),
                NSDefaultRunLoopMode,
                true,
            );
            if let Some(event) = event {
                app.sendEvent(&event);
            }
        });
    }
}

/// Opened from the disk image or the Downloads folder: explains the missing step and stops.
pub fn opened_outside_applications() -> bool {
    let bundle = std::env::current_exe().ok().and_then(|e| crate::update::bundle(&e));
    let outside = |app: &Path| app.starts_with("/Volumes") || app.to_string_lossy().contains("/AppTranslocation/");
    if !bundle.is_some_and(|app| outside(&app)) {
        return false;
    }
    let text = "display dialog \"Arraste o Control Desk para a pasta Aplicativos e abra por lá.\" \
        with title \"Falta um passo\" buttons {\"Entendi\"} default button 1";
    let _ = process::run("/usr/bin/osascript", &["-e", text], Duration::from_secs(300));
    true
}

pub struct Mac;

/// An owned accessibility element.
struct Element(AXUIElementRef);

impl Drop for Element {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

impl Element {
    fn application(pid: i32) -> Self {
        let element = Element(unsafe { AXUIElementCreateApplication(pid) });
        // A frozen app must not freeze the list for everyone else.
        unsafe { AXUIElementSetMessagingTimeout(element.0, 0.4) };
        element
    }

    fn get(&self, name: &str) -> Option<CFType> {
        let name = CFString::new(name);
        let mut value: CFTypeRef = null();
        let status = unsafe { AXUIElementCopyAttributeValue(self.0, name.as_concrete_TypeRef(), &mut value) };
        (status == 0 && !value.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(value) })
    }

    fn text(&self, name: &str) -> Option<String> {
        self.get(name)?.downcast::<CFString>().map(|s| s.to_string())
    }

    fn flag(&self, name: &str) -> bool {
        self.get(name).and_then(|v| v.downcast::<CFBoolean>()).is_some_and(bool::from)
    }

    fn set(&self, name: &str, value: bool) -> bool {
        let name = CFString::new(name);
        let value = CFBoolean::from(value);
        unsafe { AXUIElementSetAttributeValue(self.0, name.as_concrete_TypeRef(), value.as_CFTypeRef()) == 0 }
    }

    fn perform(&self, action: &str) -> bool {
        let action = CFString::new(action);
        unsafe { AXUIElementPerformAction(self.0, action.as_concrete_TypeRef()) == 0 }
    }

    fn window_id(&self) -> Option<u32> {
        let mut id = 0;
        (unsafe { _AXUIElementGetWindow(self.0, &mut id) } == 0 && id != 0).then_some(id)
    }

    fn frame(&self) -> Rect {
        let mut rect = Rect::default();
        if let Some(value) = self.get("AXPosition") {
            unsafe { AXValueGetValue(value.as_CFTypeRef(), 1, (&mut rect.x as *mut f64).cast()) };
        }
        if let Some(value) = self.get("AXSize") {
            unsafe { AXValueGetValue(value.as_CFTypeRef(), 2, (&mut rect.w as *mut f64).cast()) };
        }
        rect
    }

    fn windows(&self) -> Vec<Element> {
        let Some(value) = self.get("AXWindows") else { return Vec::new() };
        if value.type_of() != CFArray::<CFType>::type_id() {
            return Vec::new();
        }
        let list: CFArray<CFType> = unsafe { CFArray::wrap_under_get_rule(value.as_CFTypeRef() as CFArrayRef) };
        list.iter()
            .map(|item| {
                let raw = item.as_CFTypeRef();
                unsafe { core_foundation::base::CFRetain(raw) };
                Element(raw)
            })
            .collect()
    }
}

fn displays() -> Vec<Rect> {
    let mut ids = [0u32; 16];
    let mut count = 0;
    unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut count) };
    ids[..count as usize].iter().map(|id| unsafe { CGDisplayBounds(*id) }).collect()
}

fn monitor_of(window: Rect, displays: &[Rect]) -> i32 {
    let overlap = |d: &Rect| {
        let w = (window.x + window.w).min(d.x + d.w) - window.x.max(d.x);
        let h = (window.y + window.h).min(d.y + d.h) - window.y.max(d.y);
        w.max(0.0) * h.max(0.0)
    };
    let mut best = (0, 0.0);
    for (index, display) in displays.iter().enumerate() {
        let area = overlap(display);
        if area > best.1 {
            best = (index, area);
        }
    }
    best.0 as i32 + 1
}

fn find_window(app: &App) -> Result<Element> {
    let pid = app.pid.ok_or("Janela sem processo")?;
    let id = app.stable_window_id.as_deref();
    Element::application(pid)
        .windows()
        .into_iter()
        .find(|w| w.window_id().map(|v| v.to_string()).as_deref() == id && id.is_some())
        .ok_or("A janela não está mais disponível. Atualize a lista.".into())
}

const PMSET: &str = "/usr/bin/pmset";

/// What Control+Command+Q calls. It is private, so it is looked up instead of linked.
fn lock_function() -> Option<extern "C" fn() -> c_int> {
    const LIBRARY: &CStr = c"/System/Library/PrivateFrameworks/login.framework/login";
    unsafe {
        let library = dlopen(LIBRARY.as_ptr(), 1); // RTLD_LAZY
        if library.is_null() {
            return None;
        }
        let function = dlsym(library, c"SACLockScreenImmediate".as_ptr());
        (!function.is_null()).then(|| std::mem::transmute::<*mut c_void, extern "C" fn() -> c_int>(function))
    }
}

fn screen_locked() -> bool {
    let session = unsafe { CGSessionCopyCurrentDictionary() };
    if session.is_null() {
        return false;
    }
    let session: CFDictionary<CFString, CFType> = unsafe { TCFType::wrap_under_create_rule(session) };
    let locked = session.find(CFString::new("CGSSessionScreenIsLocked"));
    locked.and_then(|v| v.downcast::<CFBoolean>()).is_some_and(bool::from)
}

fn wait_for_lock() -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !screen_locked() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

/// Finds `name 1` in what `pmset` prints.
fn pmset_flag(text: &str, name: &str) -> bool {
    text.lines().any(|line| {
        let mut words = line.split_whitespace();
        words.next() == Some(name) && words.next() == Some("1")
    })
}

impl Mac {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Mac
    }

    fn trusted(prompt: bool) -> bool {
        let key = CFString::new("AXTrustedCheckOptionPrompt");
        let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::from(prompt))]);
        unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) != 0 }
    }
}

impl Platform for Mac {
    fn os_name(&self) -> &'static str {
        "macos"
    }

    fn window_access(&self) -> Option<bool> {
        Some(Self::trusted(false))
    }

    /// The first request shows the system's own dialog, which also adds the app to the list.
    /// After that the dialog may not come back, so later requests open the right page directly.
    fn request_window_access(&self) -> Result<String> {
        static ASKED: AtomicBool = AtomicBool::new(false);
        let first = !ASKED.swap(true, Ordering::Relaxed);
        if !Self::trusted(first) && !first {
            let pane = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
            process::run("/usr/bin/open", &[pane], Duration::from_secs(3))?;
        }
        Ok(String::new())
    }

    fn windows(&self) -> Result<Vec<App>> {
        let trusted = Self::trusted(false);
        let displays = displays();
        Ok(autoreleasepool(|_| {
            let workspace = unsafe { NSWorkspace::sharedWorkspace() };
            let front = unsafe { workspace.frontmostApplication() }.map(|a| unsafe { a.processIdentifier() });
            let mut rows = Vec::new();
            for running in unsafe { workspace.runningApplications() }.iter() {
                if unsafe { running.activationPolicy() } != NSApplicationActivationPolicy::Regular {
                    continue;
                }
                let Some(name) = (unsafe { running.localizedName() }).map(|n| n.to_string()) else { continue };
                let pid = unsafe { running.processIdentifier() };
                let path = unsafe { running.bundleURL() }.and_then(|u| unsafe { u.path() }).map(|p| p.to_string());
                let base = App {
                    name: name.clone(),
                    app_name: name.clone(),
                    pid: Some(pid),
                    window_count: Some(0),
                    bundle_path: path,
                    dock_index: -1,
                    ..Default::default()
                };
                let windows = if trusted { Element::application(pid).windows() } else { Vec::new() };
                if windows.is_empty() {
                    // Without permission the foreground app is still known.
                    rows.push(App { is_active: !trusted && front == Some(pid), is_visible: !trusted, ..base });
                    continue;
                }
                let count = windows.len() as i32;
                let minimized: Vec<bool> = windows.iter().map(|w| w.flag("AXMinimized")).collect();
                let main = (0..windows.len())
                    .find(|i| !minimized[*i] && windows[*i].flag("AXMain"))
                    .or_else(|| minimized.iter().position(|m| !m));
                for (index, window) in windows.iter().enumerate() {
                    let title = window.text("AXTitle").filter(|t| !t.is_empty());
                    let label = match &title {
                        Some(title) if *title != name => format!("{name} · {title}"),
                        _ if minimized[index] => format!("{name} · min"),
                        _ => name.clone(),
                    };
                    rows.push(App {
                        name: label,
                        window_title: title,
                        window_index: Some(index as i32),
                        ax_window_index: Some(index as i32 + 1),
                        window_number: Some(index as i32 + 1),
                        stable_window_id: window.window_id().map(|id| id.to_string()),
                        window_count: Some(count),
                        is_active: front == Some(pid) && main == Some(index),
                        is_visible: true,
                        monitor_index: monitor_of(window.frame(), &displays),
                        ..base.clone()
                    });
                }
            }
            rows
        }))
    }

    fn pinned(&self) -> Vec<App> {
        let file = crate::files::home().join("Library/Preferences/com.apple.dock.plist");
        let Ok(value) = plist::Value::from_file(file) else { return Vec::new() };
        let items = value.as_dictionary().and_then(|d| d.get("persistent-apps")).and_then(|v| v.as_array());
        items.map_or(Vec::new(), |items| items.iter().filter_map(dock_item).collect())
    }

    fn installed(&self) -> Vec<(String, String)> {
        let user = crate::files::home().join("Applications");
        let mut found = Vec::new();
        for root in [Path::new("/Applications"), Path::new("/System/Applications"), &user] {
            collect_apps(root, 3, &mut found);
        }
        found
    }

    fn icon(&self, path: &str) -> Option<Vec<u8>> {
        if !Path::new(path).exists() {
            return None;
        }
        autoreleasepool(|_| unsafe {
            let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
            let bitmap = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), null_mut(), 72, 72, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
            )?;
            let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
            NSGraphicsContext::saveGraphicsState_class();
            NSGraphicsContext::setCurrentContext(Some(&context));
            image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(72.0, 72.0)));
            NSGraphicsContext::restoreGraphicsState_class();
            let data = bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())?;
            Some(data.to_vec())
        })
    }

    fn focus_window(&self, app: &App) -> Result<()> {
        let window = find_window(app)?;
        if window.flag("AXMinimized") {
            window.set("AXMinimized", false);
        }
        window.set("AXMain", true);
        let raised = window.perform("AXRaise");
        let fronted = Element::application(app.pid.unwrap_or(0)).set("AXFrontmost", true);
        if raised && fronted {
            Ok(())
        } else {
            Err("O macOS não confirmou o foco da janela".into())
        }
    }

    fn close_window(&self, app: &App) -> Result<()> {
        let window = find_window(app)?;
        let button = window.get("AXCloseButton").ok_or("Esta janela não pode ser fechada pelo sistema")?;
        let raw = button.as_CFTypeRef();
        std::mem::forget(button); // ownership moves to Element
        if Element(raw).perform("AXPress") {
            Ok(())
        } else {
            Err("O macOS não confirmou o fechamento da janela".into())
        }
    }

    fn open_app(&self, target: &str, project: Option<&str>) -> Result<()> {
        if target.contains('/') && !(target.to_lowercase().ends_with(".app") && Path::new(target).is_dir()) {
            return Err("O aplicativo não está mais neste caminho. Atualize o atalho.".into());
        }
        let mut args = vec!["-a", target];
        args.extend(project);
        process::run("/usr/bin/open", &args, Duration::from_secs(8)).map(|_| ()).map_err(|e| {
            if e.contains("Unable to find application") {
                "Aplicativo não encontrado. Atualize o atalho.".into()
            } else {
                e
            }
        })
    }

    fn quit_app(&self, app: &App) -> Result<()> {
        let pid = app.pid.ok_or("Aplicativo sem processo")?;
        let running = unsafe { NSRunningApplication::runningApplicationWithProcessIdentifier(pid) };
        match running {
            None => Ok(()),
            Some(running) if unsafe { running.terminate() } => Ok(()),
            Some(_) => Err("O aplicativo recusou o encerramento".into()),
        }
    }

    fn open_url(&self, url: &str, browser: Option<&str>) -> Result<()> {
        let app = browser.map(|b| match b {
            "safari" => "Safari",
            "firefox" => "Firefox",
            "edge" => "Microsoft Edge",
            _ => "Google Chrome",
        });
        let mut args = Vec::new();
        if let Some(app) = app {
            args.extend(["-a", app]);
        }
        args.push(url);
        process::run("/usr/bin/open", &args, Duration::from_secs(8)).map(|_| ()).map_err(|e| {
            if e.contains("Unable to find application") {
                "Este navegador não está instalado".into()
            } else {
                e
            }
        })
    }

    fn send_keys(&self, combo: &Combo) -> Result<()> {
        if !Self::trusted(false) {
            return Err("Permita o Control Desk em Acessibilidade para enviar atalhos".into());
        }
        if combo.key.is_media() {
            return media_key(combo.key);
        }
        let flags = combo.modifiers.iter().fold(0, |flags, modifier| {
            flags
                | match modifier {
                    Modifier::Shift => 0x2_0000,
                    Modifier::Ctrl => 0x4_0000,
                    Modifier::Alt => 0x8_0000,
                    Modifier::Meta => 0x10_0000,
                }
        });
        // Real keyboards mark these keys; without the marks macOS ignores Control+arrow and similar.
        let flags = flags
            | match combo.key {
                Key::Left | Key::Right | Key::Up | Key::Down => 0xA0_0000,
                Key::Function(_) | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Delete => 0x80_0000,
                _ => 0,
            };
        let code = key_code(combo.key).ok_or("Tecla não disponível no Mac")?;
        press(code, flags, &[])
    }

    fn type_text(&self, text: &str) -> Result<()> {
        if !Self::trusted(false) {
            return Err("Permita o Control Desk em Acessibilidade para digitar textos".into());
        }
        // One event carries at most 20 UTF-16 units.
        keys::pieces(text, 20).iter().try_for_each(|piece| match piece {
            Piece::Key(key) => press(key_code(*key).unwrap_or_default(), 0, &[]),
            Piece::Text(units) => press(0, 0, units),
        })
    }

    /// NSSound plays inside this process, so nothing is left behind when it ends.
    fn play_sound(&self, path: &Path, started: &dyn Fn(), stopped: &dyn Fn() -> bool) -> Result<()> {
        autoreleasepool(|_| {
            let name = NSString::from_str(&path.to_string_lossy());
            let sound = NSSound::initWithContentsOfFile_byReference(NSSound::alloc(), &name, true);
            let sound = sound.filter(|s| s.play()).ok_or("O Mac não conseguiu tocar este arquivo")?;
            started();
            let begin = Instant::now();
            let limit = Duration::try_from_secs_f64(sound.duration()).unwrap_or(Duration::MAX);
            let limit = limit.saturating_add(Duration::from_secs(1));
            while !stopped() && sound.isPlaying() && begin.elapsed() < limit {
                std::thread::sleep(Duration::from_millis(50));
            }
            sound.stop();
            Ok(())
        })
    }

    fn audio_devices(&self) -> Result<Vec<Device>> {
        audio::devices()
    }

    fn audio_action(&self, device: &Device, action: AudioAction) -> Result<()> {
        audio::act(device, action)
    }

    fn cameras(&self) -> Result<Vec<Device>> {
        let helper = camera_helper().ok_or("Módulo de câmera ausente nesta instalação")?;
        let raw = process::run(&helper.to_string_lossy(), &["discover"], Duration::from_secs(10))?;
        parse_cameras(&raw)
    }

    fn camera_action(&self, device: &Device, action: &str, _: Option<bool>) -> Result<()> {
        let helper = camera_helper().ok_or("Módulo de câmera ausente nesta instalação")?;
        let id = device.id.strip_prefix("macos.camera:").ok_or("Câmera inválida")?;
        process::run(&helper.to_string_lossy(), &["execute", id, action], Duration::from_secs(90)).map(|_| ())
    }

    fn lock(&self) -> Result<()> {
        if screen_locked() {
            return Ok(());
        }
        if let Some(lock) = lock_function() {
            lock();
            if wait_for_lock() {
                return Ok(());
            }
        }
        let shortcut = Combo { modifiers: vec![Modifier::Ctrl, Modifier::Meta], key: Key::Char('q') };
        if self.send_keys(&shortcut).is_ok() && wait_for_lock() {
            return Ok(());
        }
        Err("O Mac não confirmou o bloqueio da tela. Bloqueie pelo menu Apple.".into())
    }

    /// Only what also stops the Apple menu counts: macOS holds idle assertions whenever the screen is on.
    fn check_suspend(&self) -> Result<()> {
        let read = |args: &[&str]| process::run(PMSET, args, Duration::from_secs(3));
        if unsafe { IOPMSleepEnabled() } == 0 || pmset_flag(&read(&["-g"])?, "SleepDisabled") {
            return Err(SUSPEND_UNSUPPORTED.into());
        }
        if pmset_flag(&read(&["-g", "assertions"])?, "PreventSystemSleep") {
            return Err(SUSPEND_BLOCKED.into());
        }
        Ok(())
    }

    fn suspend(&self) -> Result<()> {
        process::run(PMSET, &["sleepnow"], Duration::from_secs(10)).map(|_| ())
    }
}

fn dock_item(item: &plist::Value) -> Option<App> {
    let tile = item.as_dictionary()?.get("tile-data")?.as_dictionary()?;
    let url = tile.get("file-data")?.as_dictionary()?.get("_CFURLString")?.as_string()?;
    let path = percent_decode(url.strip_prefix("file://").unwrap_or(url)).trim_end_matches('/').to_string();
    if !path.to_lowercase().ends_with(".app") {
        return None;
    }
    let stem = || Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned());
    let name = tile.get("file-label").and_then(|v| v.as_string()).map(String::from).or_else(stem)?;
    Some(App { name: name.clone(), app_name: name, bundle_path: Some(path), dock_index: -1, ..Default::default() })
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| text.get(i + 1..i + 3)).flatten();
        if let Some(value) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(value);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn collect_apps(root: &Path, depth: u32, found: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for path in entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            found.push((name, path.to_string_lossy().into_owned()));
        } else if depth > 1 {
            collect_apps(&path, depth - 1, found);
        }
    }
}

fn camera_helper() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok()?.parent()?.join("control-desk-camera");
    beside.is_file().then_some(beside)
}

fn parse_cameras(raw: &str) -> Result<Vec<Device>> {
    let rows: Vec<serde_json::Value> =
        serde_json::from_str(raw).map_err(|_| "Resposta inválida do módulo de câmera")?;
    let text = |v: &serde_json::Value| v.as_str().map_or_else(|| v.to_string(), String::from);
    Ok(rows
        .iter()
        .filter_map(|row| {
            let settings: std::collections::BTreeMap<String, String> =
                row["settings"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), text(v))).collect();
            let capabilities: Vec<String> = row["capabilities"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c.as_str())
                .filter(|c| *c == "REQUEST_CAMERA_ACCESS" || CAMERA_MODES.contains(c))
                .map(String::from)
                .collect();
            let notice = match settings.get("authorization").map(String::as_str) {
                Some("authorized") if capabilities.is_empty() => "A câmera não oferece modos configuráveis.",
                Some("authorized") => "Outros aplicativos podem alterar essas configurações.",
                Some("restricted") => "Acesso à câmera restrito por uma política do Mac.",
                _ => "Autorize a câmera no Mac para ver todos os controles. Nenhum vídeo é capturado.",
            };
            Some(Device {
                id: format!("macos.camera:{}", row["id"].as_str()?),
                name: row["name"].as_str()?.into(),
                kind: CAMERA.into(),
                adapter: "macos.camera".into(),
                capabilities,
                notice: Some(notice.into()),
                settings,
                ..Default::default()
            })
        })
        .collect())
}

/// Presses and releases a key. `text`, when present, replaces what the key would type.
fn press(code: u16, flags: u64, text: &[u16]) -> Result<()> {
    for down in [true, false] {
        unsafe {
            let event = CGEventCreateKeyboardEvent(null(), code, down);
            if event.is_null() {
                return Err("O macOS recusou o envio de teclas".into());
            }
            CGEventSetFlags(event, flags);
            if !text.is_empty() {
                CGEventKeyboardSetUnicodeString(event, text.len(), text.as_ptr());
            }
            CGEventPost(0, event);
            CFRelease(event);
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    Ok(())
}

/// Volume and playback keys travel as system-defined events, not key codes.
fn media_key(key: Key) -> Result<()> {
    #[repr(C)]
    struct OpaqueEvent([u8; 0]);
    unsafe impl objc2::RefEncode for OpaqueEvent {
        const ENCODING_REF: objc2::Encoding = objc2::Encoding::Pointer(&objc2::Encoding::Struct("__CGEvent", &[]));
    }
    let code: isize = match key {
        Key::PlayPause => 16,
        Key::NextTrack => 17,
        _ => 18,
    };
    for state in [0xA_isize, 0xB] {
        autoreleasepool(|_| unsafe {
            let event: *mut AnyObject = msg_send![objc2::class!(NSEvent),
                otherEventWithType: 14usize, location: NSPoint::new(0.0, 0.0), modifierFlags: (state << 8) as usize,
                timestamp: 0f64, windowNumber: 0isize, context: null_mut::<AnyObject>(), subtype: 8i16,
                data1: (code << 16) | (state << 8), data2: -1isize];
            if event.is_null() {
                return Err("O macOS recusou a tecla de mídia".to_string());
            }
            let raw: *mut OpaqueEvent = msg_send![event, CGEvent];
            CGEventPost(0, raw.cast());
            Ok(())
        })?;
    }
    Ok(())
}

fn key_code(key: Key) -> Option<u16> {
    const LETTERS: [u16; 26] =
        [0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16, 6];
    const DIGITS: [u16; 10] = [29, 18, 19, 20, 21, 23, 22, 26, 28, 25];
    const FUNCTIONS: [u16; 20] =
        [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90];
    Some(match key {
        Key::Char(c @ 'a'..='z') => LETTERS[c as usize - 'a' as usize],
        Key::Char(c @ '0'..='9') => DIGITS[c as usize - '0' as usize],
        Key::Char(c) => match c {
            '-' => 27,
            '=' => 24,
            '[' => 33,
            ']' => 30,
            '\\' => 42,
            ';' => 41,
            '\'' => 39,
            ',' => 43,
            '.' => 47,
            '/' => 44,
            '`' => 50,
            _ => return None,
        },
        Key::Function(n) => *FUNCTIONS.get(n as usize - 1)?,
        Key::Enter => 36,
        Key::Escape => 53,
        Key::Tab => 48,
        Key::Space => 49,
        Key::Backspace => 51,
        Key::Delete => 117,
        Key::Home => 115,
        Key::End => 119,
        Key::PageUp => 116,
        Key::PageDown => 121,
        Key::Left => 123,
        Key::Right => 124,
        Key::Down => 125,
        Key::Up => 126,
        Key::PlayPause | Key::NextTrack | Key::PreviousTrack => return None,
    })
}

mod audio {
    use super::*;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Address {
        selector: u32,
        scope: u32,
        element: u32,
    }

    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyDataSize(
            id: u32,
            address: *const Address,
            q: u32,
            qd: *const c_void,
            size: *mut u32,
        ) -> i32;
        fn AudioObjectGetPropertyData(
            id: u32,
            address: *const Address,
            q: u32,
            qd: *const c_void,
            size: *mut u32,
            data: *mut c_void,
        ) -> i32;
        fn AudioObjectSetPropertyData(
            id: u32,
            address: *const Address,
            q: u32,
            qd: *const c_void,
            size: u32,
            data: *const c_void,
        ) -> i32;
        fn AudioObjectIsPropertySettable(id: u32, address: *const Address, out: *mut u8) -> i32;
    }
    // Provides the virtual main volume used by the system volume keys.
    #[link(name = "AudioToolbox", kind = "framework")]
    extern "C" {}

    const SYSTEM: u32 = 1;
    const ADAPTER: &str = "macos.coreaudio";

    const fn code(text: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*text)
    }
    const GLOBAL: u32 = code(b"glob");
    const INPUT: u32 = code(b"inpt");
    const OUTPUT: u32 = code(b"outp");

    fn at(selector: &[u8; 4], scope: u32) -> Address {
        Address { selector: code(selector), scope, element: 0 }
    }

    fn size(id: u32, address: Address) -> usize {
        let mut size = 0;
        let status = unsafe { AudioObjectGetPropertyDataSize(id, &address, 0, null(), &mut size) };
        if status == 0 {
            size as usize
        } else {
            0
        }
    }

    fn read<T: Copy + Default>(id: u32, address: Address) -> Option<T> {
        let mut value = T::default();
        let mut size = std::mem::size_of::<T>() as u32;
        let status =
            unsafe { AudioObjectGetPropertyData(id, &address, 0, null(), &mut size, (&mut value as *mut T).cast()) };
        (status == 0 && size as usize == std::mem::size_of::<T>()).then_some(value)
    }

    fn write<T>(id: u32, address: Address, value: T) -> Result<()> {
        let size = std::mem::size_of::<T>() as u32;
        let status = unsafe { AudioObjectSetPropertyData(id, &address, 0, null(), size, (&value as *const T).cast()) };
        if status == 0 {
            Ok(())
        } else {
            Err("O CoreAudio recusou a alteração".into())
        }
    }

    fn settable(id: u32, address: Address) -> bool {
        let mut out = 0;
        unsafe { AudioObjectIsPropertySettable(id, &address, &mut out) == 0 && out != 0 }
    }

    fn text(id: u32, selector: &[u8; 4]) -> Option<String> {
        let raw: usize = read(id, at(selector, GLOBAL))?;
        (raw != 0).then(|| unsafe { CFString::wrap_under_create_rule(raw as CFStringRef) }.to_string())
    }

    fn objects() -> Vec<u32> {
        let address = at(b"dev#", GLOBAL);
        let mut ids = vec![0u32; size(SYSTEM, address) / 4];
        let mut bytes = (ids.len() * 4) as u32;
        let status =
            unsafe { AudioObjectGetPropertyData(SYSTEM, &address, 0, null(), &mut bytes, ids.as_mut_ptr().cast()) };
        if status != 0 {
            return Vec::new();
        }
        ids.truncate(bytes as usize / 4);
        ids
    }

    fn volume_address(id: u32, scope: u32) -> Option<Address> {
        [at(b"vmvc", scope), at(b"volm", scope)].into_iter().find(|a| read::<f32>(id, *a).is_some())
    }

    pub fn devices() -> Result<Vec<Device>> {
        let mut devices = Vec::new();
        for id in objects() {
            let Some(uid) = text(id, b"uid ") else { continue };
            let name = text(id, b"lnam").unwrap_or_else(|| uid.clone());
            for (scope, label, kind, default) in
                [(INPUT, "inpt", AUDIO_INPUT, b"dIn "), (OUTPUT, "outp", AUDIO_OUTPUT, b"dOut")]
            {
                if size(id, at(b"stm#", scope)) == 0 {
                    continue;
                }
                let volume = volume_address(id, scope);
                let mute = read::<u32>(id, at(b"mute", scope));
                let mut capabilities = vec!["SET_DEFAULT".to_string()];
                if mute.is_some() && settable(id, at(b"mute", scope)) {
                    capabilities.push("SET_MUTED".into());
                }
                if volume.is_some_and(|a| settable(id, a)) {
                    capabilities.push("SET_LEVEL".into());
                }
                devices.push(Device {
                    id: format!("{ADAPTER}:{label}:{uid}"),
                    name: name.clone(),
                    kind: kind.into(),
                    adapter: ADAPTER.into(),
                    capabilities,
                    muted: mute.map(|m| m != 0),
                    level: volume.and_then(|a| read::<f32>(id, a)).map(|v| (v * 100.0).round() as i32),
                    is_default: Some(read::<u32>(SYSTEM, at(default, GLOBAL)) == Some(id)),
                    ..Default::default()
                });
            }
        }
        Ok(devices)
    }

    pub fn act(device: &Device, action: AudioAction) -> Result<()> {
        let input = device.kind == AUDIO_INPUT;
        let (scope, label) = if input { (INPUT, "inpt") } else { (OUTPUT, "outp") };
        let uid = device.id.strip_prefix(&format!("{ADAPTER}:{label}:")).ok_or("Dispositivo inválido")?;
        let id =
            objects().into_iter().find(|o| text(*o, b"uid ").as_deref() == Some(uid)).ok_or("Dispositivo removido")?;
        match action {
            AudioAction::Default => write(SYSTEM, at(if input { b"dIn " } else { b"dOut" }, GLOBAL), id),
            AudioAction::Muted(muted) => write(id, at(b"mute", scope), muted as u32),
            AudioAction::Level(level) => {
                let address = volume_address(id, scope).ok_or("Dispositivo sem controle de volume")?;
                write(id, address, level as f32 / 100.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_dock_urls() {
        assert_eq!(
            percent_decode("/Applications/Visual%20Studio%20Code.app/"),
            "/Applications/Visual Studio Code.app/"
        );
        assert_eq!(percent_decode("100%/é%C3%A9"), "100%/éé");
    }

    #[test]
    fn picks_the_monitor_with_most_of_the_window() {
        let screens = [Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }, Rect { x: 100.0, y: 0.0, w: 100.0, h: 100.0 }];
        assert_eq!(monitor_of(Rect { x: 80.0, y: 0.0, w: 60.0, h: 50.0 }, &screens), 2);
        assert_eq!(monitor_of(Rect { x: 900.0, y: 0.0, w: 60.0, h: 50.0 }, &screens), 1);
    }

    #[test]
    fn finds_what_locks_and_what_blocks_sleep() {
        assert!(lock_function().is_some());
        let text = " SleepDisabled\t\t1\n   PreventSystemSleep             0\n   PreventUserIdleSystemSleep     1\n";
        assert!(pmset_flag(text, "SleepDisabled"));
        assert!(!pmset_flag(text, "PreventSystemSleep"));
        assert!(!pmset_flag(" sleep   1 (sleep prevented by powerd)", "SleepDisabled"));
    }

    #[test]
    fn reads_this_mac_without_changing_it() {
        let mac = Mac::new();
        assert!(mac.installed().iter().any(|(_, path)| path.ends_with(".app")));
        let icon = mac.icon("/System/Applications/Calculator.app").expect("icon");
        assert_eq!(&icon[1..4], b"PNG");
        mac.audio_devices().unwrap();
        mac.windows().unwrap();
    }
}
