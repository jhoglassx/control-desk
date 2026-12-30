use crate::Result;
use serde::Serialize;
use std::fs::OpenOptions;
use std::io::Write;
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

/// Replaces a file in one step, so a crash or a full disk never leaves half of it.
pub fn write_private(path: &Path, content: &[u8]) -> Result<()> {
    let temporary = path.with_extension("tmp");
    let write = || -> std::io::Result<()> {
        let mut out = private_options().write(true).create(true).truncate(true).open(&temporary)?;
        out.write_all(content)?;
        out.sync_all()?;
        std::fs::rename(&temporary, path)
    };
    write().map_err(|e| e.to_string())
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

/// Formats that the player of all three systems reads.
pub const SOUND_EXTENSIONS: [&str; 2] = ["mp3", "wav"];

fn has_extension<T: AsRef<str>>(path: &Path, allowed: &[T]) -> bool {
    path.extension().is_some_and(|e| allowed.iter().any(|a| e.eq_ignore_ascii_case(a.as_ref())))
}

/// A sound inside the user's folder, with the same limits as browsing.
pub fn sound(root: &Path, path: &str) -> Result<PathBuf> {
    let missing = |_| "O arquivo de som não foi encontrado".to_string();
    let root = dunce::canonicalize(root).map_err(missing)?;
    if !Path::new(path).is_absolute() {
        return Err("Caminho inválido".into());
    }
    let path = dunce::canonicalize(path).map_err(missing)?;
    if !path.starts_with(&root) {
        return Err("O som precisa estar na pasta do usuário no computador".into());
    }
    if !path.is_file() || !has_extension(&path, &SOUND_EXTENSIONS) {
        return Err(format!("Escolha um arquivo de som: {}", SOUND_EXTENSIONS.join(" ou ")));
    }
    Ok(path)
}

/// Browsing stays inside the user's folder, including after symbolic links are resolved.
/// `extensions`, unless empty, leaves out other files; folders are always listed.
pub fn browse(root: &Path, path: Option<&str>, extensions: &[String]) -> Result<Listing> {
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
            let is_directory = path.is_dir();
            if !is_directory && !extensions.is_empty() && !has_extension(&path, extensions) {
                return None;
            }
            Some(Entry { name, is_directory, path: path.to_string_lossy().into_owned() })
        })
        .collect();
    // A link and its target are one entry, under the target's own name when it is here.
    entries.sort_by_key(|e| Path::new(&e.path).file_name() != Some(e.name.as_ref()));
    let mut seen = std::collections::HashSet::new();
    entries.retain(|e| seen.insert(e.path.clone()));
    entries.sort_by_key(|e| (!e.is_directory, e.name.to_lowercase()));
    entries.truncate(200);
    let parent = directory.parent().filter(|p| p.starts_with(&root));
    Ok(Listing {
        parent_path: parent.map(|p| p.to_string_lossy().into_owned()),
        path: directory.to_string_lossy().into_owned(),
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cd-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("home/zz")).unwrap();
        dunce::canonicalize(dir).unwrap()
    }

    fn names(listing: &Listing) -> Vec<&str> {
        listing.entries.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn extensions_filter_before_the_limit() {
        let home = folder("filter").join("home");
        for n in 0..210 {
            std::fs::write(home.join(format!("a{n}.txt")), "").unwrap();
        }
        std::fs::write(home.join("y.MP3"), "").unwrap();
        std::fs::write(home.join("z.wav"), "").unwrap();
        let sounds = SOUND_EXTENSIONS.map(String::from);
        assert_eq!(names(&browse(&home, None, &sounds).unwrap()), ["zz", "y.MP3", "z.wav"]);
        assert_eq!(browse(&home, None, &[]).unwrap().entries.len(), 200);
    }

    #[test]
    fn sounds_are_real_files_inside_the_home_folder() {
        let dir = folder("sound");
        let home = dir.join("home");
        for path in ["home/ok.Wav", "home/notes.txt", "home/none", "out.wav"] {
            std::fs::write(dir.join(path), "").unwrap();
        }
        std::fs::create_dir(home.join("folder.wav")).unwrap();
        let check = |path: PathBuf| sound(&home, &path.to_string_lossy());
        assert_eq!(check(home.join("zz/../ok.Wav")).unwrap(), home.join("ok.Wav"));
        for bad in ["notes.txt", "none", "folder.wav", "missing.wav", "../out.wav"] {
            assert!(check(home.join(bad)).is_err(), "{bad}");
        }
        assert!(sound(&home, "ok.Wav").is_err(), "relative");
    }

    #[cfg(unix)]
    #[test]
    fn links_are_listed_once_and_cannot_escape() {
        use std::os::unix::fs::symlink;
        let dir = folder("links");
        let home = dir.join("home");
        std::fs::write(home.join("m.wav"), "").unwrap();
        std::fs::write(dir.join("out.wav"), "").unwrap();
        std::fs::create_dir(home.join("zz/deep")).unwrap();
        for (target, link) in
            [("home/m.wav", "a.wav"), ("home/zz", "docs"), ("home/zz/deep", "only-link"), ("out.wav", "escape.wav")]
        {
            symlink(dir.join(target), home.join(link)).unwrap();
        }
        assert_eq!(names(&browse(&home, None, &[]).unwrap()), ["only-link", "zz", "m.wav"]);
        assert!(sound(&home, &home.join("escape.wav").to_string_lossy()).is_err());
        assert_eq!(sound(&home, &home.join("a.wav").to_string_lossy()).unwrap(), home.join("m.wav"));
    }
}
