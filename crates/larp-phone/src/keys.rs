//! The keys the page is given besides text.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Backspace,
    Tab,
    Enter,
    Escape,
    End,
    Home,
    Left,
    Up,
    Right,
    Down,
    Delete,
}

pub const ALL: [Key; 11] = [
    Key::Backspace,
    Key::Tab,
    Key::Enter,
    Key::Escape,
    Key::End,
    Key::Home,
    Key::Left,
    Key::Up,
    Key::Right,
    Key::Down,
    Key::Delete,
];

impl Key {
    /// The Windows virtual key.
    pub fn code(self) -> u8 {
        match self {
            Key::Backspace => 0x08,
            Key::Tab => 0x09,
            Key::Enter => 0x0D,
            Key::Escape => 0x1B,
            Key::End => 0x23,
            Key::Home => 0x24,
            Key::Left => 0x25,
            Key::Up => 0x26,
            Key::Right => 0x27,
            Key::Down => 0x28,
            Key::Delete => 0x2E,
        }
    }

    pub fn of(code: u8) -> Option<Key> {
        ALL.into_iter().find(|k| k.code() == code)
    }

    /// Its name on the web (`KeyboardEvent.key`, and `.code` which is the same for these).
    fn name(self) -> &'static str {
        match self {
            Key::Backspace => "Backspace",
            Key::Tab => "Tab",
            Key::Enter => "Enter",
            Key::Escape => "Escape",
            Key::End => "End",
            Key::Home => "Home",
            Key::Left => "ArrowLeft",
            Key::Up => "ArrowUp",
            Key::Right => "ArrowRight",
            Key::Down => "ArrowDown",
            Key::Delete => "Delete",
        }
    }

    /// `Input.dispatchKeyEvent`'s parameters. Enter types a line's end where one can be typed.
    pub fn event(self, down: bool) -> String {
        let mut v = serde_json::json!({
            "type": if !down { "keyUp" } else if self == Key::Enter { "keyDown" } else { "rawKeyDown" },
            "key": self.name(),
            "code": self.name(),
            "windowsVirtualKeyCode": self.code(),
        });
        if down && self == Key::Enter {
            v["text"] = "\r".into();
        }
        v.to_string()
    }
}

/// `Input.insertText`'s parameters.
pub fn text(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).collect();
    serde_json::json!({ "text": s }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_key_has_its_code_and_text_has_no_control() {
        for k in ALL {
            assert_eq!(Key::of(k.code()), Some(k));
        }
        assert_eq!(Key::of(b'A'), None);
        assert!(Key::Enter.event(true).contains(r#""text":"\r""#));
        assert!(!Key::Enter.event(false).contains("text"));
        assert_eq!(text("\u{8}é\"\r"), r#"{"text":"é\""}"#);
    }
}
