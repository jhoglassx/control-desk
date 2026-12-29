//! Portable shortcut syntax. `primary` is Cmd on macOS and Ctrl elsewhere, so one phone button
//! can work on every computer.
use crate::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    Ctrl,
    Shift,
    Alt,
    Meta,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Lowercase ASCII letter, digit or one of `-=[]\;',./` and backtick.
    Char(char),
    Function(u8),
    Enter,
    Escape,
    Tab,
    Space,
    Backspace,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
    PlayPause,
    NextTrack,
    PreviousTrack,
}

impl Key {
    pub fn is_media(self) -> bool {
        matches!(self, Key::PlayPause | Key::NextTrack | Key::PreviousTrack)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combo {
    pub modifiers: Vec<Modifier>,
    pub key: Key,
}

pub fn parse(text: &str) -> Result<Combo> {
    let lower = text.trim().to_lowercase();
    let parts: Vec<&str> = lower.split('+').map(str::trim).collect();
    let (last, mods) = parts.split_last().ok_or("Atalho vazio")?;
    let mut modifiers = Vec::new();
    for name in mods {
        let modifier = match *name {
            "primary" | "mod" => {
                if cfg!(target_os = "macos") {
                    Modifier::Meta
                } else {
                    Modifier::Ctrl
                }
            }
            "ctrl" | "control" => Modifier::Ctrl,
            "shift" => Modifier::Shift,
            "alt" | "option" => Modifier::Alt,
            "cmd" | "command" | "win" | "super" | "meta" => Modifier::Meta,
            other => return Err(format!("Modificador desconhecido: {other}")),
        };
        if !modifiers.contains(&modifier) {
            modifiers.push(modifier);
        }
    }
    let key = match *last {
        "enter" | "return" => Key::Enter,
        "esc" | "escape" => Key::Escape,
        "tab" => Key::Tab,
        "space" => Key::Space,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "playpause" => Key::PlayPause,
        "next" => Key::NextTrack,
        "previous" => Key::PreviousTrack,
        other => {
            let mut chars = other.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphanumeric() || "-=[]\\;',./`".contains(c) => Key::Char(c),
                _ => match other.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
                    Some(n @ 1..=20) => Key::Function(n),
                    _ => return Err(format!("Tecla desconhecida: {other}")),
                },
            }
        }
    };
    Ok(Combo { modifiers, key })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_follows_the_platform() {
        let combo = parse("Primary+Shift+M").unwrap();
        let expected = if cfg!(target_os = "macos") { Modifier::Meta } else { Modifier::Ctrl };
        assert_eq!(combo.modifiers, vec![expected, Modifier::Shift]);
        assert_eq!(combo.key, Key::Char('m'));
    }

    #[test]
    fn parses_function_and_media_keys_and_rejects_garbage() {
        assert_eq!(parse("f13").unwrap().key, Key::Function(13));
        assert!(parse("playpause").unwrap().key.is_media());
        for bad in ["", "ctrl+", "f21", "hyper+a", "ctrl+rm -rf", "é"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
