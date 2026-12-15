//! System-wide shortcuts.

use std::collections::HashMap;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use winit::keyboard::{KeyCode, ModifiersState};

use crate::config::{Config, HotkeyAction};

pub struct Hotkeys {
    mgr: Option<GlobalHotKeyManager>,
    active: Vec<(HotKey, HotkeyAction)>,
    pub errors: HashMap<HotkeyAction, String>,
}

impl Hotkeys {
    pub fn new() -> Self {
        Hotkeys { mgr: GlobalHotKeyManager::new().ok(), active: Vec::new(), errors: HashMap::new() }
    }

    /// Re-registers every shortcut from the settings. Problems are kept in
    /// `errors` so Settings can show them next to the shortcut.
    pub fn apply(&mut self, cfg: &Config) {
        self.errors.clear();
        let Some(mgr) = &self.mgr else {
            for a in HotkeyAction::ALL {
                if !cfg.hotkey(a).is_empty() {
                    self.errors.insert(a, "Global shortcuts are not available here.".into());
                }
            }
            return;
        };
        for (hk, _) in self.active.drain(..) {
            let _ = mgr.unregister(hk);
        }
        for a in HotkeyAction::ALL {
            let s = cfg.hotkey(a);
            if s.is_empty() {
                continue;
            }
            let Ok(hk) = s.parse::<HotKey>() else {
                self.errors.insert(a, "Not a valid shortcut.".into());
                continue;
            };
            if self.active.iter().any(|(h, _)| h.id() == hk.id()) {
                self.errors.insert(a, "Already used by another action.".into());
                continue;
            }
            match mgr.register(hk) {
                Ok(()) => self.active.push((hk, a)),
                Err(_) => {
                    self.errors.insert(a, "Taken by the system or another app.".into());
                }
            }
        }
    }

    pub fn action(&self, id: u32) -> Option<HotkeyAction> {
        self.active.iter().find(|(h, _)| h.id() == id).map(|(_, a)| *a)
    }
}

/// Turns a key press in Settings into a stored shortcut string.
/// Plain letters need a modifier, so typing never triggers a capture.
pub fn from_key(mods: ModifiersState, code: KeyCode) -> Option<String> {
    let name = format!("{code:?}");
    let key: Code = name.parse().ok()?;
    if matches!(
        key,
        Code::ShiftLeft
            | Code::ShiftRight
            | Code::ControlLeft
            | Code::ControlRight
            | Code::AltLeft
            | Code::AltRight
            | Code::MetaLeft
            | Code::MetaRight
            | Code::CapsLock
    ) {
        return None;
    }
    let mut m = Modifiers::empty();
    if mods.shift_key() {
        m |= Modifiers::SHIFT;
    }
    if mods.control_key() {
        m |= Modifiers::CONTROL;
    }
    if mods.alt_key() {
        m |= Modifiers::ALT;
    }
    if mods.super_key() {
        m |= Modifiers::SUPER;
    }
    let function_key = name.starts_with('F') && name[1..].parse::<u32>().is_ok() || key == Code::PrintScreen;
    let real_mod = m.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER);
    if !real_mod && !function_key {
        return None;
    }
    Some(HotKey::new(Some(m), key).into_string())
}

/// A readable form of a stored shortcut: `⌘⇧X` on macOS, `Ctrl+Shift+X` elsewhere.
pub fn pretty(s: &str) -> String {
    let Ok(hk) = s.parse::<HotKey>() else { return "Not set".into() };
    let key = key_name(hk.key);
    let m = hk.mods;
    if cfg!(target_os = "macos") {
        let mut out = String::new();
        if m.contains(Modifiers::CONTROL) {
            out.push('⌃');
        }
        if m.contains(Modifiers::ALT) {
            out.push('⌥');
        }
        if m.contains(Modifiers::SHIFT) {
            out.push('⇧');
        }
        if m.contains(Modifiers::SUPER) {
            out.push('⌘');
        }
        out + &key
    } else {
        let mut parts: Vec<String> = Vec::new();
        if m.contains(Modifiers::CONTROL) {
            parts.push("Ctrl".into());
        }
        if m.contains(Modifiers::SUPER) {
            parts.push("Win".into());
        }
        if m.contains(Modifiers::ALT) {
            parts.push("Alt".into());
        }
        if m.contains(Modifiers::SHIFT) {
            parts.push("Shift".into());
        }
        parts.push(key);
        parts.join("+")
    }
}

fn key_name(c: Code) -> String {
    let n = c.to_string();
    if let Some(r) = n.strip_prefix("Key") {
        return r.to_string();
    }
    if let Some(r) = n.strip_prefix("Digit") {
        return r.to_string();
    }
    match c {
        Code::ArrowLeft => "←".into(),
        Code::ArrowRight => "→".into(),
        Code::ArrowUp => "↑".into(),
        Code::ArrowDown => "↓".into(),
        Code::PrintScreen => "PrtSc".into(),
        Code::Minus => "-".into(),
        Code::Equal => "=".into(),
        _ => n,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let c = Config::default();
        for a in [HotkeyAction::Area, HotkeyAction::Window, HotkeyAction::Screen] {
            assert!(c.hotkey(a).parse::<HotKey>().is_ok(), "{}", c.hotkey(a));
        }
    }

    #[test]
    fn recording() {
        let s = from_key(ModifiersState::SHIFT | ModifiersState::CONTROL, KeyCode::KeyX).unwrap();
        let hk: HotKey = s.parse().unwrap();
        assert_eq!(hk.key, Code::KeyX);
        assert!(from_key(ModifiersState::SHIFT, KeyCode::KeyX).is_none());
        assert!(from_key(ModifiersState::empty(), KeyCode::F5).is_some());
        assert!(from_key(ModifiersState::CONTROL, KeyCode::ShiftLeft).is_none());
    }

    #[test]
    fn pretty_names() {
        let p = pretty("shift+control+KeyX");
        if cfg!(target_os = "macos") {
            assert_eq!(p, "⌃⇧X");
        } else {
            assert_eq!(p, "Ctrl+Shift+X");
        }
        assert_eq!(pretty(""), "Not set");
    }
}
