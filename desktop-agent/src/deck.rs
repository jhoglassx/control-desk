//! Deck profiles shared by every phone paired with this computer. The agent keeps them as the
//! phones wrote them, so a newer app can add fields without an agent update.
use crate::files::write_private;
use crate::logging::log;
use crate::Result;
use serde_json::{json, Value};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokio::sync::watch;

pub struct Deck {
    file: PathBuf,
    state: Mutex<(u64, Value)>,
    /// One save at a time, so readers never wait for the disk.
    saving: Mutex<()>,
    /// False when saved profiles exist but could not be read or set aside: never overwrite them.
    writable: bool,
    /// Current revision, so connected phones know when to reload.
    pub changed: watch::Sender<u64>,
}

#[derive(Debug, PartialEq)]
pub enum SaveError {
    /// Someone else saved first; the phone must reload before trying again.
    Conflict,
    Failed(String),
}

fn parse(raw: &[u8]) -> Option<(u64, Value)> {
    let mut value: Value = serde_json::from_slice(raw).ok()?;
    let profiles = value["profiles"].take();
    profiles.is_array().then_some((value["revision"].as_u64()?, profiles))
}

/// Keeps an invalid file under a name no earlier copy uses.
fn set_aside(file: &Path) -> bool {
    let mut kept = file.with_extension("invalid.json");
    let mut n = 1;
    while kept.exists() {
        n += 1;
        kept = file.with_extension(format!("invalid-{n}.json"));
    }
    log("[deck] arquivo de perfis inválido; uma cópia será preservada");
    std::fs::rename(file, kept).is_ok()
}

impl Deck {
    pub fn open(dir: &Path) -> Self {
        let file = dir.join("deck.json");
        let mut writable = true;
        let empty = (0, json!([]));
        let state = match std::fs::read(&file) {
            Ok(raw) => parse(&raw).unwrap_or_else(|| {
                writable = set_aside(&file);
                empty
            }),
            Err(error) if error.kind() == ErrorKind::NotFound => empty,
            Err(_) => {
                log("[deck] não foi possível ler o arquivo de perfis");
                writable = false;
                empty
            }
        };
        Deck { file, changed: watch::channel(state.0).0, state: Mutex::new(state), saving: Mutex::default(), writable }
    }

    fn view((revision, profiles): &(u64, Value)) -> Value {
        json!({ "revision": revision, "profiles": profiles })
    }

    pub fn get(&self) -> Value {
        Self::view(&self.state.lock().unwrap())
    }

    /// Replaces the profiles if `revision` is still the current one.
    pub fn save(&self, revision: u64, profiles: Value) -> std::result::Result<Value, SaveError> {
        let identified = |p: &Value| p["id"].as_str().is_some_and(|id| !id.is_empty());
        if !profiles.as_array().is_some_and(|list| list.iter().all(identified)) {
            return Err(SaveError::Failed("Perfis inválidos".into()));
        }
        if !self.writable {
            return Err(SaveError::Failed(
                "Não foi possível ler os perfis salvos. Reinicie o Control Desk no computador.".into(),
            ));
        }
        let _saving = self.saving.lock().unwrap();
        if self.state.lock().unwrap().0 != revision {
            return Err(SaveError::Conflict);
        }
        let next = (revision + 1, profiles);
        let write = || -> Result<()> { write_private(&self.file, Self::view(&next).to_string().as_bytes()) };
        write().map_err(|e| SaveError::Failed(format!("Não foi possível salvar os perfis: {e}")))?;
        let mut state = self.state.lock().unwrap();
        *state = next;
        self.changed.send_replace(state.0);
        Ok(Self::view(&state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_survive_restart_and_never_overwrite_a_newer_version() {
        let dir = std::env::temp_dir().join(format!("cd-deck-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let deck = Deck::open(&dir);
        assert_eq!(deck.get(), json!({"revision": 0, "profiles": []}));
        let profiles = json!([{"id": "a", "unknown": {"future": 1}}]);
        assert_eq!(deck.save(0, profiles.clone()).unwrap()["revision"], 1);
        assert_eq!(deck.save(0, json!([])), Err(SaveError::Conflict));
        assert!(matches!(deck.save(1, json!([{"name": "no id"}])), Err(SaveError::Failed(_))));
        assert_eq!(Deck::open(&dir).get()["profiles"], profiles);

        std::fs::write(dir.join("deck.json"), "{broken").unwrap();
        assert_eq!(Deck::open(&dir).get()["revision"], 0);
        std::fs::write(dir.join("deck.json"), "{again").unwrap();
        Deck::open(&dir);
        assert_eq!(std::fs::read_to_string(dir.join("deck.invalid.json")).unwrap(), "{broken");
        assert_eq!(std::fs::read_to_string(dir.join("deck.invalid-2.json")).unwrap(), "{again");

        // A directory in its place is a read error other than "not found".
        std::fs::create_dir(dir.join("deck.json")).unwrap();
        let unreadable = Deck::open(&dir).save(0, json!([]));
        assert!(matches!(unreadable, Err(SaveError::Failed(m)) if m.starts_with("Não foi possível ler")));
    }
}
