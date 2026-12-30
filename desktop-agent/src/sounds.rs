//! Sounds started by deck keys. Pressing the same file again stops it; different files overlap.
use crate::platform::Platform;
use crate::Result;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

pub const MAX_PLAYING: usize = 8;

/// Each file with the flag that stops it.
type Playing = Vec<(PathBuf, Arc<AtomicBool>)>;

#[derive(Default)]
pub struct Sounds(Arc<Mutex<Playing>>);

impl Sounds {
    /// Returns as soon as the sound starts, or with the reason it could not.
    pub fn toggle(&self, platform: &Arc<dyn Platform>, path: PathBuf) -> Result<()> {
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut playing = self.0.lock().unwrap();
            if let Some(index) = playing.iter().position(|(p, _)| *p == path) {
                playing.remove(index).1.store(true, Ordering::Relaxed);
                return Ok(());
            }
            if playing.len() >= MAX_PLAYING {
                return Err(format!("Já há {MAX_PLAYING} sons tocando. Pare algum antes."));
            }
            playing.push((path.clone(), stop.clone()));
        }
        let (sender, started) = channel();
        let (platform, playing) = (platform.clone(), self.0.clone());
        std::thread::spawn(move || {
            let began = || {
                let _ = sender.send(Ok(()));
            };
            let result = platform.play_sound(&path, &began, &|| stop.load(Ordering::Relaxed));
            playing.lock().unwrap().retain(|(_, other)| !Arc::ptr_eq(other, &stop));
            let _ = sender.send(result);
        });
        started.recv().unwrap_or_else(|_| Err("Não foi possível tocar o som".into()))
    }

    pub fn stop_all(&self) {
        for (_, stop) in self.0.lock().unwrap().drain(..) {
            stop.store(true, Ordering::Relaxed);
        }
    }
}
