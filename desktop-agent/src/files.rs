use crate::Result;
use serde::Serialize;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

pub fn home() -> PathBuf {
    let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(key).map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// `~/.control-desk`, shared with the previous agent so paired phones keep working.
pub fn data_dir() -> PathBuf {
    std::env::var_os("CONTROL_DESK_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".control-desk"))
}

/// New files are readable by the current user only. On Windows the profile ACL already does this.
pub fn private_options() -> OpenOptions {
    #[allow(unused_mut)]
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_path: Option<String>,
    pub entries: Vec<Entry>,
}

/// Browsing stays inside the user's folder, including after symbolic links are resolved.
pub fn browse(root: &Path, path: Option<&str>) -> Result<Listing> {
    let unavailable = |_| "Esta pasta não pode ser aberta".to_string();
    let root = dunce::canonicalize(root).map_err(unavailable)?;
    let wanted = path.filter(|p| !p.trim().is_empty()).map_or(root.clone(), PathBuf::from);
    let directory = dunce::canonicalize(wanted).map_err(unavailable)?;
    if !directory.starts_with(&root) {
        return Err("Navegação limitada à pasta do usuário no computador".into());
    }
    let mut entries: Vec<Entry> = std::fs::read_dir(&directory)
        .map_err(unavailable)?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = dunce::canonicalize(entry.path()).ok()?;
            if name.starts_with('.') || !path.starts_with(&root) {
                return None;
            }
            Some(Entry { name, is_directory: path.is_dir(), path: path.to_string_lossy().into_owned() })
        })
        .collect();
    entries.sort_by_key(|e| (!e.is_directory, e.name.to_lowercase()));
    entries.truncate(200);
    let parent = directory.parent().filter(|p| p.starts_with(&root));
    Ok(Listing {
        parent_path: parent.map(|p| p.to_string_lossy().into_owned()),
        path: directory.to_string_lossy().into_owned(),
        entries,
    })
}
