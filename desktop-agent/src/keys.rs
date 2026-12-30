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

const MAX_TEXT: usize = 2000;

/// Checks text to be typed. Line breaks become `\n`; the only other control character left is `\t`.
pub fn text(value: &str) -> Result<String> {
    let text = value.replace("\r\n", "\n");
    if !(1..=MAX_TEXT).contains(&text.chars().count()) {
        return Err(format!("O texto deve ter de 1 a {MAX_TEXT} caracteres"));
    }
    if text.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err("O texto tem caracteres que não podem ser digitados".into());
    }
    Ok(text)
}

#[derive(Debug, PartialEq)]
pub enum Piece {
    Key(Key),
    /// UTF-16, never ending in the middle of a character.
    Text(Vec<u16>),
}

/// Splits text into Enter and Tab keys and runs of at most `max` UTF-16 units.
pub fn pieces(text: &str, max: usize) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for c in text.chars() {
        match (c, pieces.last_mut()) {
            ('\n', _) => pieces.push(Piece::Key(Key::Enter)),
            ('\t', _) => pieces.push(Piece::Key(Key::Tab)),
            (_, Some(Piece::Text(run))) if run.len() + c.len_utf16() <= max => {
                run.extend_from_slice(c.encode_utf16(&mut [0; 2]));
            }
            _ => pieces.push(Piece::Text(c.encode_utf16(&mut [0; 2]).to_vec())),
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_keeps_spaces_and_has_limits() {
        assert_eq!(text("  ação 😀\r\n\tfim ").unwrap(), "  ação 😀\n\tfim ");
        assert!(text(&"😀".repeat(2000)).is_ok());
        assert!(text(&"\r\n".repeat(2000)).is_ok(), "a line break counts once");
        for bad in ["", "a\rb", "\u{1b}[A", "\0", "\u{7f}", "\u{85}", &"é".repeat(2001)] {
            assert!(text(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn pieces_never_split_a_character() {
        let run = |text: &str| Piece::Text(text.encode_utf16().collect());
        let a = "a".repeat(19);
        assert_eq!(pieces(&format!("{a}😀b"), 20), [run(&a), run("😀b")]);
        assert_eq!(pieces(&format!("{a}bc"), 20), [run(&format!("{a}b")), run("c")]);
        assert_eq!(pieces("é\n\tb", 20), [run("é"), Piece::Key(Key::Enter), Piece::Key(Key::Tab), run("b")]);
    }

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
