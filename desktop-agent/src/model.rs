//! Wire format shared with `core/protocol` (Kotlin). Absent values are omitted, never `null`.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct App {
    pub name: String,
    pub app_name: String,
    #[serde(skip)]
    pub pid: Option<i32>,
    #[serde(skip)]
    pub window_title: Option<String>,
    /// Native window ID: HWND, X11 window or GNOME window ID. The Mac does not need it.
    #[serde(skip)]
    pub stable_window_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_base64: Option<String>,
    pub is_active: bool,
    pub is_visible: bool,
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
    pub capabilities: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_default: Option<bool>,
}

pub const AUDIO_INPUT: &str = "AUDIO_INPUT";
pub const AUDIO_OUTPUT: &str = "AUDIO_OUTPUT";

#[derive(Serialize, Clone, Debug, Default)]
pub struct DeviceCatalog {
    pub devices: Vec<Device>,
    pub diagnostics: BTreeMap<String, String>,
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WsServer {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub apps: Vec<App>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<Audio>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub obs: Option<Obs>,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck_revision: Option<u64>,
}
