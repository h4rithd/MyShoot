//! "Launch at login" without running any script or shell:
//! a LaunchAgent file on macOS, the Run key on Windows, an autostart
//! desktop entry on Linux. The app path is escaped for each format.

use std::path::PathBuf;

/// The program to start at login. For an AppImage this is the AppImage file.
fn program() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    if let Some(p) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
        if p.is_absolute() && p.is_file() {
            return Some(p);
        }
    }
    let exe = std::env::current_exe().ok()?;
    exe.is_absolute().then_some(exe)
}

pub fn set(enabled: bool) -> Result<(), String> {
    sys::set(enabled)
}

#[cfg(target_os = "macos")]
mod sys {
    use super::program;

    const LABEL: &str = "io.github.h4rithd.myshoot";

    fn plist_path() -> Option<std::path::PathBuf> {
        crate::config::home_dir().map(|h| h.join("Library/LaunchAgents").join(format!("{LABEL}.plist")))
    }

    pub fn xml_escape(s: &str) -> String {
        s.chars()
            .filter(|c| !c.is_control())
            .map(|c| match c {
                '&' => "&amp;".to_string(),
                '<' => "&lt;".to_string(),
                '>' => "&gt;".to_string(),
                '"' => "&quot;".to_string(),
                '\'' => "&apos;".to_string(),
                c => c.to_string(),
            })
            .collect()
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        let path = plist_path().ok_or("No home folder.")?;
        if !enabled {
            let _ = std::fs::remove_file(&path);
            return Ok(());
        }
        let exe = program().ok_or("Could not find the app.")?;
        let exe = exe.to_str().ok_or("The app path is not valid text.")?;
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
  <key>Label</key><string>{LABEL}</string>\n\
  <key>ProgramArguments</key><array><string>{}</string><string>--autostart</string></array>\n\
  <key>RunAtLoad</key><true/>\n\
  <key>ProcessType</key><string>Interactive</string>\n\
  <key>LimitLoadToSessionType</key><string>Aqua</string>\n\
</dict>\n</plist>\n",
            xml_escape(exe)
        );
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        crate::config::write_private(&path, body.as_bytes()).map_err(|e| e.to_string())
    }
}

#[cfg(windows)]
mod sys {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
    };

    use super::program;
    use crate::platform::wide;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    pub fn set(enabled: bool) -> Result<(), String> {
        let sub = wide(std::ffi::OsStr::new(RUN));
        let name = wide(std::ffi::OsStr::new("MyShoot"));
        let mut key: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut key) } != 0 {
            return Err("Could not open the startup list.".into());
        }
        let result = if enabled {
            match program() {
                Some(exe) if !exe.as_os_str().to_string_lossy().contains('"') => {
                    let mut cmd = std::ffi::OsString::from("\"");
                    cmd.push(exe.as_os_str());
                    cmd.push("\" --autostart");
                    let data = wide(&cmd);
                    let bytes = (data.len() * 2) as u32;
                    let r = unsafe { RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, data.as_ptr() as *const u8, bytes) };
                    if r == 0 { Ok(()) } else { Err("Could not add MyShoot to startup.".into()) }
                }
                _ => Err("Could not find the app.".into()),
            }
        } else {
            unsafe { RegDeleteValueW(key, name.as_ptr()) };
            Ok(())
        };
        unsafe { RegCloseKey(key) };
        result
    }
}

#[cfg(target_os = "linux")]
mod sys {
    use super::program;

    fn desktop_path() -> Option<std::path::PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| crate::config::home_dir().map(|h| h.join(".config")))?;
        Some(base.join("autostart").join("myshoot.desktop"))
    }

    /// Quotes a path for the Exec key (Desktop Entry spec): escape `"`, `` ` ``,
    /// `$` and `\` inside double quotes, then double every backslash for the
    /// string level, and write `%` as `%%`.
    pub fn exec_quote(p: &str) -> Option<String> {
        if p.chars().any(|c| c.is_control()) {
            return None;
        }
        let mut inner = String::new();
        for c in p.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                inner.push('\\');
            }
            inner.push(c);
        }
        let inner = inner.replace('\\', "\\\\").replace('%', "%%");
        Some(format!("\"{inner}\""))
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        let path = desktop_path().ok_or("No config folder.")?;
        if !enabled {
            let _ = std::fs::remove_file(&path);
            return Ok(());
        }
        let exe = program().ok_or("Could not find the app.")?;
        let exe = exe.to_str().ok_or("The app path is not valid text.")?;
        let exec = exec_quote(exe).ok_or("The app path contains line breaks.")?;
        let body = format!(
            "[Desktop Entry]\nType=Application\nName=MyShoot\nExec={exec} --autostart\nIcon=myshoot\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
        );
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        crate::config::write_private(&path, body.as_bytes()).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "macos")]
    #[test]
    fn plist_escape() {
        assert_eq!(super::sys::xml_escape("/A&B/<x>\"'"), "/A&amp;B/&lt;x&gt;&quot;&apos;");
        assert_eq!(super::sys::xml_escape("/a\nb"), "/ab");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn exec_escape() {
        assert_eq!(super::sys::exec_quote("/a b/my$app").unwrap(), "\"/a b/my\\\\$app\"");
        assert_eq!(super::sys::exec_quote("/x%y").unwrap(), "\"/x%%y\"");
        assert!(super::sys::exec_quote("/a\nExec=evil").is_none());
    }
}
