//! Wire format shared with `core/protocol` (Kotlin). Absent values are omitted, never `null`.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct App {
    pub name: String,
    pub app_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_index: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ax_window_index: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_number: Option<i32>,
    /// Native window ID: CGWindowID, HWND, X11 window or GNOME window ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stable_window_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_count: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_base64: Option<String>,
    pub is_active: bool,
    pub is_visible: bool,
    pub is_browser_tab: bool,
    pub monitor_index: i32,
    pub is_dock_pinned: bool,
    pub dock_index: i32,
    /// `.app` bundle, `.exe`/`shell:AppsFolder` item or `.desktop` file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundle_path: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub name: String,
    pub bundle_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_base64: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchRequest {
    pub target: String,
    pub window_title: Option<String>,
    pub bundle_path: Option<String>,
    pub project_path: Option<String>,
    pub pid: Option<i32>,
    pub ax_window_index: Option<i32>,
    pub stable_window_id: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CloseRequest {
    pub target: String,
    pub pid: Option<i32>,
    pub window_title: Option<String>,
    pub ax_window_index: Option<i32>,
    pub stable_window_id: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BrowserOpenRequest {
    pub url: String,
    pub browser: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BrowserCloseRequest {
    pub browser: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct TabRequest {
    pub browser: Option<String>,
    pub action: Option<String>,
    pub value: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct VolumeRequest {
    pub level: Option<i32>,
    pub delta: Option<i32>,
    pub mute: Option<bool>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MicRequest {
    pub mute: Option<bool>,
    pub toggle: bool,
    pub input_delta: Option<i32>,
    pub level: Option<i32>,
}

/// New in 2.0: a shortcut such as `primary+shift+m` or a media key such as `playpause`.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct HotkeyRequest {
    pub keys: String,
}

/// One step of a deck key. `kind` says how `value` is read; see `Agent::run_deck`.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct DeckAction {
    #[serde(rename = "type")]
    pub kind: String,
    pub value: String,
    /// Project or document for `open`; scene, source or input for `obs`;
    /// method, headers and body, as JSON, for `http`.
    pub extra: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct DeckRunRequest {
    pub actions: Vec<DeckAction>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Audio {
    pub volume_level: i32,
    pub volume_muted: bool,
    pub mic_muted: bool,
    pub mic_level: i32,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Obs {
    /// In the order of the OBS screen.
    pub scenes: Vec<String>,
    /// The scene on air.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    /// Left out of live updates: only the key editor needs them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<String>>,
    pub inputs: Vec<ObsInput>,
    pub recording: bool,
    pub recording_paused: bool,
    pub streaming: bool,
    pub virtual_camera: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ObsInput {
    pub name: String,
    pub muted: bool,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub adapter: String,
    pub capabilities: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_default: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    pub settings: BTreeMap<String, String>,
}

pub const AUDIO_INPUT: &str = "AUDIO_INPUT";
pub const AUDIO_OUTPUT: &str = "AUDIO_OUTPUT";
pub const CAMERA: &str = "CAMERA";

#[derive(Serialize, Clone, Debug, Default)]
pub struct DeviceCatalog {
    pub devices: Vec<Device>,
    pub diagnostics: BTreeMap<String, String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DeviceActionRequest {
    pub device_id: String,
    pub action: String,
    pub boolean_value: Option<bool>,
    pub level: Option<i32>,
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WsClient {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: Option<String>,
    pub launch: Option<LaunchRequest>,
    pub close: Option<CloseRequest>,
    pub tab: Option<TabRequest>,
    pub volume: Option<VolumeRequest>,
    pub mic: Option<MicRequest>,
    pub browser: Option<BrowserOpenRequest>,
    pub browser_close: Option<BrowserCloseRequest>,
    pub hotkey: Option<HotkeyRequest>,
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WsServer {
    #[serde(rename = "type")]
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub apps: Vec<App>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<Audio>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub obs: Option<Obs>,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accessibility_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck_revision: Option<u64>,
}
