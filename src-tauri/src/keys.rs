//! Turns raw key events into the labels shown by the keystroke display.
//! Nothing is stored or logged: each label is sent to the screen and dropped.

use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind", content = "label")]
pub enum KeyOut {
    /// A shortcut with Ctrl / Alt / Win, e.g. "Ctrl + Shift + S".
    Combo(String),
    /// A named key on its own, e.g. "Enter" or "F5".
    Key(String),
    /// Typed text; consecutive pieces are joined on screen.
    Text(String),
}

#[derive(Default, Debug)]
pub struct KeyFormatter {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
}

fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

/// A readable name for a virtual-key code (US names for shortcuts).
pub fn key_name(vk: u32) -> Option<String> {
    let s = match vk {
        0x41..=0x5A | 0x30..=0x39 => return Some(char::from_u32(vk).unwrap().to_string()),
        0x70..=0x87 => return Some(format!("F{}", vk - 0x6F)),
        0x60..=0x69 => return Some(format!("Num {}", vk - 0x60)),
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x13 => "Pause",
        0x14 => "Caps Lock",
        0x1B => "Esc",
        0x20 => "Space",
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "←",
        0x26 => "↑",
        0x27 => "→",
        0x28 => "↓",
        0x2C => "Print Screen",
        0x2D => "Insert",
        0x2E => "Delete",
        0x5D => "Menu",
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        0x90 => "Num Lock",
        0x91 => "Scroll Lock",
        0xAD => "Mute",
        0xAE => "Volume Down",
        0xAF => "Volume Up",
        0xB0 => "Next Track",
        0xB1 => "Previous Track",
        0xB3 => "Play/Pause",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        _ => return None,
    };
    Some(s.to_string())
}

/// Keys that type a character when pressed without Ctrl/Alt/Win.
fn is_typing_key(vk: u32) -> bool {
    matches!(vk, 0x20 | 0x30..=0x39 | 0x41..=0x5A | 0x60..=0x69 | 0x6A | 0x6B | 0x6D | 0x6E | 0x6F | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2)
}

impl KeyFormatter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn shift_down(&self) -> bool {
        self.shift
    }

    fn modifiers(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.ctrl {
            v.push("Ctrl");
        }
        if self.alt {
            v.push("Alt");
        }
        if self.shift {
            v.push("Shift");
        }
        if self.win {
            v.push("Win");
        }
        v
    }

    /// Feed one key event. `typed` gives the character the key produces in the
    /// user's own keyboard layout (so Pashto, Arabic, etc. show correctly).
    pub fn feed(&mut self, vk: u32, down: bool, shortcuts_only: bool, typed: impl FnOnce() -> Option<String>) -> Option<KeyOut> {
        match vk {
            0x10 | 0xA0 | 0xA1 => self.shift = down,
            0x11 | 0xA2 | 0xA3 => self.ctrl = down,
            0x12 | 0xA4 | 0xA5 => self.alt = down,
            0x5B | 0x5C => self.win = down,
            _ => {}
        }
        if !down || is_modifier(vk) {
            return None;
        }
        let name = key_name(vk);
        if self.ctrl || self.alt || self.win {
            let mut parts: Vec<String> = self.modifiers().into_iter().map(String::from).collect();
            parts.push(name?);
            return Some(KeyOut::Combo(parts.join(" + ")));
        }
        if is_typing_key(vk) {
            if shortcuts_only {
                return None;
            }
            if vk == 0x20 {
                return Some(KeyOut::Text(" ".into()));
            }
            if let Some(t) = typed() {
                return Some(KeyOut::Text(t));
            }
            return name.map(KeyOut::Text);
        }
        let name = name?;
        if self.shift {
            return Some(KeyOut::Combo(format!("Shift + {name}")));
        }
        Some(KeyOut::Key(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(f: &mut KeyFormatter, vk: u32, only: bool, typed: Option<&str>) -> Option<KeyOut> {
        let t = typed.map(|s| s.to_string());
        f.feed(vk, true, only, || t)
    }

    #[test]
    fn combos_and_text() {
        let mut f = KeyFormatter::new();
        assert_eq!(press(&mut f, 0x41, false, Some("a")), Some(KeyOut::Text("a".into())));
        f.feed(0xA2, true, false, || None);
        assert_eq!(press(&mut f, 0x43, false, Some("c")), Some(KeyOut::Combo("Ctrl + C".into())));
        f.feed(0xA0, true, false, || None);
        assert_eq!(press(&mut f, 0x53, false, None), Some(KeyOut::Combo("Ctrl + Shift + S".into())));
        f.feed(0xA0, false, false, || None);
        f.feed(0xA2, false, false, || None);
        assert_eq!(press(&mut f, 0x0D, false, None), Some(KeyOut::Key("Enter".into())));
        assert_eq!(press(&mut f, 0x74, false, None), Some(KeyOut::Key("F5".into())));
    }

    #[test]
    fn shortcuts_only_hides_typing() {
        let mut f = KeyFormatter::new();
        assert_eq!(press(&mut f, 0x41, true, Some("a")), None);
        assert_eq!(press(&mut f, 0x20, true, None), None);
        assert_eq!(press(&mut f, 0x1B, true, None), Some(KeyOut::Key("Esc".into())));
        f.feed(0x11, true, true, || None);
        assert_eq!(press(&mut f, 0x5A, true, None), Some(KeyOut::Combo("Ctrl + Z".into())));
    }

    #[test]
    fn modifiers_alone_show_nothing_and_shift_tab_is_combo() {
        let mut f = KeyFormatter::new();
        assert_eq!(f.feed(0xA0, true, false, || None), None);
        assert_eq!(press(&mut f, 0x09, false, None), Some(KeyOut::Combo("Shift + Tab".into())));
        // Shift + letter is typed text (a capital), not a shortcut.
        assert_eq!(press(&mut f, 0x41, false, Some("A")), Some(KeyOut::Text("A".into())));
    }

    #[test]
    fn layout_characters_are_used() {
        let mut f = KeyFormatter::new();
        assert_eq!(press(&mut f, 0x41, false, Some("ش")), Some(KeyOut::Text("ش".into())));
    }
}
