//! Settings, stored as a small `key = value` text file.
//!
//! The parser is deliberately tiny: one setting per line, unknown keys are
//! ignored, every value is checked, and a broken file simply falls back to
//! the defaults. The file is written atomically and only the user can read it.

use std::path::{Path, PathBuf};

use crate::gfx::{parse_hex, rgb_to_hex, Rgb};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeChoice {
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Monitors {
    Cursor,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Png,
    Jpeg,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum HotkeyAction {
    Area,
    Window,
    Screen,
    Delay,
    CopyLast,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 5] =
        [HotkeyAction::Area, HotkeyAction::Window, HotkeyAction::Screen, HotkeyAction::Delay, HotkeyAction::CopyLast];

    pub fn label(self) -> &'static str {
        match self {
            HotkeyAction::Area => "Capture area",
            HotkeyAction::Window => "Capture window",
            HotkeyAction::Screen => "Capture screen",
            HotkeyAction::Delay => "Capture after delay",
            HotkeyAction::CopyLast => "Copy last capture again",
        }
    }

    fn key(self) -> &'static str {
        match self {
            HotkeyAction::Area => "hotkey_area",
            HotkeyAction::Window => "hotkey_window",
            HotkeyAction::Screen => "hotkey_screen",
            HotkeyAction::Delay => "hotkey_delay",
            HotkeyAction::CopyLast => "hotkey_copy_last",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub launch_at_login: bool,
    pub show_preview: bool,
    pub theme: ThemeChoice,
    /// Hotkeys in global-hotkey notation, for example `shift+super+KeyX`. Empty = not set.
    pub hotkeys: [String; 5],
    pub color: Rgb,
    pub width: f32,
    pub monitors: Monitors,
    pub magnifier: bool,
    pub delay_secs: u32,
    pub save_dir: PathBuf,
    pub file_pattern: String,
    pub format: Format,
    pub save_on_copy: bool,
    pub custom: Rgb,
    pub recent: Vec<Rgb>,
    pub welcomed: bool,
}

#[cfg(target_os = "macos")]
const MOD: &str = "super";
#[cfg(not(target_os = "macos"))]
const MOD: &str = "control";

pub const WIDTHS: [(f32, &str); 3] = [(2.0, "Thin"), (4.0, "Medium"), (7.0, "Thick")];
pub const DELAYS: [u32; 3] = [3, 5, 10];
pub const MAX_PATTERN: usize = 80;

impl Default for Config {
    fn default() -> Self {
        Config {
            launch_at_login: false,
            show_preview: true,
            theme: ThemeChoice::System,
            hotkeys: [
                format!("shift+{MOD}+KeyX"),
                format!("shift+alt+{MOD}+KeyW"),
                format!("shift+alt+{MOD}+KeyX"),
                String::new(),
                String::new(),
            ],
            color: crate::theme::PRESETS[0].0,
            width: 4.0,
            monitors: Monitors::Cursor,
            magnifier: true,
            delay_secs: 3,
            save_dir: default_save_dir(),
            file_pattern: "MyShoot {date} {time}".into(),
            format: Format::Png,
            save_on_copy: false,
            custom: crate::theme::default_custom(),
            recent: Vec::new(),
            welcomed: false,
        }
    }
}

impl Config {
    pub fn hotkey(&self, a: HotkeyAction) -> &str {
        &self.hotkeys[a as usize]
    }

    pub fn set_hotkey(&mut self, a: HotkeyAction, v: String) {
        self.hotkeys[a as usize] = v;
    }

    pub fn load() -> Config {
        let Some(path) = config_file() else { return Config::default() };
        match read_limited(&path, 64 * 1024) {
            Some(text) => Config::parse(&text),
            None => Config::default(),
        }
    }

    pub fn parse(text: &str) -> Config {
        let mut c = Config::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let b = |v: &str| matches!(v, "true" | "1" | "yes");
            match k {
                "launch_at_login" => c.launch_at_login = b(v),
                "show_preview" => c.show_preview = b(v),
                "theme" => {
                    c.theme = match v {
                        "dark" => ThemeChoice::Dark,
                        "light" => ThemeChoice::Light,
                        _ => ThemeChoice::System,
                    }
                }
                "color" => {
                    if let Some(x) = parse_hex(v) {
                        c.color = x
                    }
                }
                "width" => {
                    if let Ok(w) = v.parse::<f32>() {
                        if w.is_finite() {
                            c.width = w.clamp(1.0, 24.0)
                        }
                    }
                }
                "monitors" => c.monitors = if v == "all" { Monitors::All } else { Monitors::Cursor },
                "magnifier" => c.magnifier = b(v),
                "delay_secs" => {
                    if let Ok(d) = v.parse::<u32>() {
                        c.delay_secs = d.clamp(1, 60)
                    }
                }
                "save_dir" => {
                    let p = PathBuf::from(v);
                    if p.is_absolute() && !v.contains('\0') {
                        c.save_dir = p
                    }
                }
                "file_pattern" => {
                    let p = sanitize_pattern(v);
                    if !p.is_empty() {
                        c.file_pattern = p
                    }
                }
                "format" => c.format = if v == "jpeg" { Format::Jpeg } else { Format::Png },
                "save_on_copy" => c.save_on_copy = b(v),
                "custom" => {
                    if let Some(x) = parse_hex(v) {
                        c.custom = x
                    }
                }
                "recent" => c.recent = v.split(',').filter_map(parse_hex).take(8).collect(),
                "welcomed" => c.welcomed = b(v),
                _ => {
                    for a in HotkeyAction::ALL {
                        if k == a.key() {
                            let ok = v.is_empty() || (v.len() < 64 && v.parse::<global_hotkey::hotkey::HotKey>().is_ok());
                            if ok {
                                c.set_hotkey(a, v.to_string());
                            }
                        }
                    }
                }
            }
        }
        c
    }

    pub fn serialize(&self) -> String {
        let mut s = String::from("# MyShoot settings. Edit in the app: Settings.\n");
        let mut kv = |k: &str, v: String| {
            s.push_str(k);
            s.push_str(" = ");
            s.push_str(&v.replace(['\n', '\r'], " "));
            s.push('\n');
        };
        kv("launch_at_login", self.launch_at_login.to_string());
        kv("show_preview", self.show_preview.to_string());
        kv(
            "theme",
            match self.theme {
                ThemeChoice::System => "system",
                ThemeChoice::Dark => "dark",
                ThemeChoice::Light => "light",
            }
            .into(),
        );
        for a in HotkeyAction::ALL {
            kv(a.key(), self.hotkey(a).to_string());
        }
        kv("color", rgb_to_hex(self.color));
        kv("width", self.width.to_string());
        kv("monitors", if self.monitors == Monitors::All { "all" } else { "cursor" }.into());
        kv("magnifier", self.magnifier.to_string());
        kv("delay_secs", self.delay_secs.to_string());
        kv("save_dir", self.save_dir.to_string_lossy().into_owned());
        kv("file_pattern", self.file_pattern.clone());
        kv("format", if self.format == Format::Jpeg { "jpeg" } else { "png" }.into());
        kv("save_on_copy", self.save_on_copy.to_string());
        kv("custom", rgb_to_hex(self.custom));
        kv("recent", self.recent.iter().map(|c| rgb_to_hex(*c)).collect::<Vec<_>>().join(","));
        kv("welcomed", self.welcomed.to_string());
        s
    }

    pub fn save(&self) {
        if let Some(path) = config_file() {
            let _ = write_private(&path, self.serialize().as_bytes());
        }
    }
}

/// Keeps only characters that are safe in a file name on every system.
pub fn sanitize_pattern(p: &str) -> String {
    let mut out: String = p
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(MAX_PATTERN)
        .collect();
    out = out.trim().trim_matches('.').trim().to_string();
    out
}

pub fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let h = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let h = std::env::var_os("HOME");
    h.map(PathBuf::from).filter(|p| p.is_absolute())
}

#[cfg(not(target_os = "macos"))]
fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}

pub fn config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return home_dir().map(|h| h.join("Library/Application Support/MyShoot"));
    #[cfg(windows)]
    return env_dir("APPDATA").map(|p| p.join("MyShoot"));
    #[cfg(target_os = "linux")]
    return env_dir("XDG_CONFIG_HOME").or_else(|| home_dir().map(|h| h.join(".config"))).map(|p| p.join("myshoot"));
}

pub fn cache_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return home_dir().map(|h| h.join("Library/Caches/MyShoot"));
    #[cfg(windows)]
    return env_dir("LOCALAPPDATA").map(|p| p.join("MyShoot"));
    #[cfg(target_os = "linux")]
    return env_dir("XDG_CACHE_HOME").or_else(|| home_dir().map(|h| h.join(".cache"))).map(|p| p.join("myshoot"));
}

fn config_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join("settings.conf"))
}

pub fn default_save_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(p) = crate::platform::pictures_dir() {
        return p.join("MyShoot");
    }
    home_dir().map(|h| h.join("Pictures").join("MyShoot")).unwrap_or_else(|| PathBuf::from("MyShoot"))
}

/// Reads a small text file, refusing anything that is not a regular file or too big.
pub fn read_limited(path: &Path, max: u64) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// Creates a folder that only the current user can open (on Unix).
pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        if !dir.exists() {
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        }
        let meta = std::fs::symlink_metadata(dir)?;
        if !meta.is_dir() {
            return Err(std::io::Error::other("not a folder"));
        }
        let mut perm = meta.permissions();
        if perm.mode() & 0o077 != 0 {
            perm.set_mode(0o700);
            std::fs::set_permissions(dir, perm)?;
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

/// Writes a file atomically (temp file + rename), readable only by the user.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path.parent().ok_or_else(|| std::io::Error::other("no parent"))?;
    create_private_dir(dir)?;
    let tmp = dir.join(format!(".{}.tmp{}", path.file_name().and_then(|n| n.to_str()).unwrap_or("f"), std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    {
        let mut f = opts.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.launch_at_login = true;
        c.theme = ThemeChoice::Light;
        c.custom = [1, 2, 3];
        c.recent = vec![[9, 9, 9], [255, 0, 0]];
        c.file_pattern = "Shot {date}".into();
        c.format = Format::Jpeg;
        c.set_hotkey(HotkeyAction::Delay, "shift+alt+KeyD".into());
        let back = Config::parse(&c.serialize());
        assert_eq!(back, c);
    }

    #[test]
    fn rejects_bad_values() {
        let c = Config::parse("width = NaN\nsave_dir = relative/path\nfile_pattern = ../../etc/x\nhotkey_area = banana+Q\ncolor = nothex\n");
        let d = Config::default();
        assert_eq!(c.width, d.width);
        assert_eq!(c.save_dir, d.save_dir);
        assert_eq!(c.file_pattern, "....etcx".trim_matches('.'));
        assert_eq!(c.hotkey(HotkeyAction::Area), d.hotkey(HotkeyAction::Area));
        assert_eq!(c.color, d.color);
    }

    #[test]
    fn pattern_is_safe() {
        assert_eq!(sanitize_pattern("a/b\\c:d*e?f\"g<h>i|j\nk"), "abcdefghijk");
        assert_eq!(sanitize_pattern("  ..  "), "");
    }
}
