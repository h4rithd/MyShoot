//! Single instance and the `myshoot capture` command line.
//!
//! The first MyShoot process listens on a private channel: a Unix socket in a
//! folder only the user can open, or a Windows named pipe that only the same
//! user can write to and that refuses network clients. A second launch just
//! sends one short word (like `area`) and exits. Anything else is ignored.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Area,
    Window,
    Screen,
    Delay,
    CopyLast,
    Settings,
    OpenFolder,
    Show,
    Quit,
}

impl Command {
    pub fn as_str(self) -> &'static str {
        match self {
            Command::Area => "area",
            Command::Window => "window",
            Command::Screen => "screen",
            Command::Delay => "delay",
            Command::CopyLast => "copy-last",
            Command::Settings => "settings",
            Command::OpenFolder => "open-folder",
            Command::Show => "show",
            Command::Quit => "quit",
        }
    }

    pub fn parse(s: &str) -> Option<Command> {
        Some(match s.trim() {
            "area" | "capture" | "gui" => Command::Area,
            "window" => Command::Window,
            "screen" | "full" => Command::Screen,
            "delay" => Command::Delay,
            "copy-last" => Command::CopyLast,
            "settings" | "config" => Command::Settings,
            "open-folder" => Command::OpenFolder,
            "show" => Command::Show,
            "quit" => Command::Quit,
            _ => return None,
        })
    }
}

const MAX_MSG: usize = 32;

fn decode(buf: &[u8]) -> Option<Command> {
    let s = std::str::from_utf8(buf).ok()?;
    let word = s.split('\n').next()?;
    if word.len() > 16 || !word.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
        return None;
    }
    Command::parse(word)
}

pub use sys::{listen, send, Listener};

#[cfg(unix)]
mod sys {
    use std::io::{Read, Write};
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::time::Duration;

    use super::{decode, Command, MAX_MSG};

    fn socket_path() -> Option<PathBuf> {
        let uid = unsafe { libc::getuid() };
        #[cfg(target_os = "macos")]
        let base = std::env::var_os("TMPDIR").map(PathBuf::from).filter(|p| p.is_absolute());
        #[cfg(not(target_os = "macos"))]
        let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute());
        let dir = match base {
            Some(d) => d,
            None => {
                let d = PathBuf::from(format!("/tmp/myshoot-{uid}"));
                crate::config::create_private_dir(&d).ok()?;
                d
            }
        };
        // The folder must belong to us and be closed to others.
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(&dir).ok()?;
        if meta.uid() != uid || meta.mode() & 0o022 != 0 {
            return None;
        }
        Some(dir.join("myshoot.sock"))
    }

    pub fn send(cmd: Command) -> bool {
        let Some(p) = socket_path() else { return false };
        let Ok(mut s) = UnixStream::connect(&p) else { return false };
        let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
        s.write_all(format!("{}\n", cmd.as_str()).as_bytes()).is_ok()
    }

    pub struct Listener {
        path: PathBuf,
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    pub fn listen(on_cmd: impl Fn(Command) + Send + 'static) -> Result<Listener, String> {
        let path = socket_path().ok_or("No private folder for the app socket.")?;
        if let Ok(meta) = std::fs::symlink_metadata(&path) {
            if UnixStream::connect(&path).is_ok() {
                return Err("MyShoot is already running.".into());
            }
            if !meta.file_type().is_socket() {
                return Err("Something else is in the way of the app socket.".into());
            }
            let _ = std::fs::remove_file(&path);
        }
        let l = UnixListener::bind(&path).map_err(|e| e.to_string())?;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        std::thread::Builder::new()
            .name("myshoot-ipc".into())
            .spawn(move || {
                for stream in l.incoming() {
                    let Ok(mut s) = stream else { continue };
                    let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
                    let mut buf = [0u8; MAX_MSG];
                    let mut n = 0;
                    while n < MAX_MSG {
                        match s.read(&mut buf[n..]) {
                            Ok(0) => break,
                            Ok(k) => {
                                n += k;
                                if buf[..n].contains(&b'\n') {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    if let Some(c) = decode(&buf[..n]) {
                        on_cmd(c);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Listener { path })
    }
}

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_WRITE, HANDLE,
        INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
    use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING, PIPE_ACCESS_INBOUND,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;

    use super::{decode, Command, MAX_MSG};
    use crate::platform::wide;

    fn pipe_name() -> Vec<u16> {
        let mut session = 0u32;
        unsafe {
            ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
        }
        let user: String = std::env::var("USERNAME")
            .unwrap_or_default()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(32)
            .collect();
        wide(std::ffi::OsStr::new(&format!(r"\\.\pipe\MyShoot.{session}.{user}")))
    }

    pub fn send(cmd: Command) -> bool {
        let name = pipe_name();
        for _ in 0..2 {
            let h = unsafe {
                CreateFileW(name.as_ptr(), GENERIC_WRITE, 0, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut())
            };
            if h == INVALID_HANDLE_VALUE {
                if unsafe { GetLastError() } == ERROR_PIPE_BUSY {
                    unsafe { WaitNamedPipeW(name.as_ptr(), 1000) };
                    continue;
                }
                return false;
            }
            let msg = format!("{}\n", cmd.as_str());
            let mut written = 0u32;
            let ok = unsafe {
                WriteFile(h, msg.as_ptr(), msg.len() as u32, &mut written, std::ptr::null_mut())
            };
            unsafe { CloseHandle(h) };
            return ok != 0;
        }
        false
    }

    pub struct Listener;

    struct SendHandle(HANDLE);
    unsafe impl Send for SendHandle {}
    struct SendSa(SECURITY_ATTRIBUTES);
    unsafe impl Send for SendSa {}

    /// Only the owner (this user) and the system may use the pipe.
    fn owner_only() -> Option<SECURITY_ATTRIBUTES> {
        let sddl = wide(std::ffi::OsStr::new("D:P(A;;GA;;;OW)(A;;GA;;;SY)"));
        let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut sd, std::ptr::null_mut())
        };
        if ok == 0 || sd.is_null() {
            return None;
        }
        Some(SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        })
    }

    fn create(name: &[u16], first: bool, sa: &SECURITY_ATTRIBUTES) -> HANDLE {
        let mut mode = PIPE_ACCESS_INBOUND;
        if first {
            mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
        }
        unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                0,
                MAX_MSG as u32,
                0,
                sa,
            )
        }
    }

    pub fn listen(on_cmd: impl Fn(Command) + Send + 'static) -> Result<Listener, String> {
        let name = pipe_name();
        let sa = owner_only().ok_or("Could not secure the app pipe.")?;
        let first = create(&name, true, &sa);
        if first == INVALID_HANDLE_VALUE {
            unsafe { LocalFree(sa.lpSecurityDescriptor) };
            return Err("MyShoot is already running.".into());
        }
        let h = SendHandle(first);
        let sa = SendSa(sa);
        std::thread::Builder::new()
            .name("myshoot-ipc".into())
            .spawn(move || {
                let sa = sa;
                let mut h = h;
                loop {
                    let connected = unsafe { ConnectNamedPipe(h.0, std::ptr::null_mut()) } != 0
                        || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
                    if connected {
                        let mut buf = [0u8; MAX_MSG];
                        let mut n = 0u32;
                        let ok = unsafe {
                            ReadFile(h.0, buf.as_mut_ptr(), MAX_MSG as u32, &mut n, std::ptr::null_mut())
                        };
                        if ok != 0 {
                            if let Some(c) = decode(&buf[..n as usize]) {
                                on_cmd(c);
                            }
                        }
                    }
                    unsafe {
                        DisconnectNamedPipe(h.0);
                        CloseHandle(h.0);
                    }
                    let next = create(&name, false, &sa.0);
                    if next == INVALID_HANDLE_VALUE {
                        std::thread::sleep(std::time::Duration::from_secs(1));
                        let retry = create(&name, false, &sa.0);
                        if retry == INVALID_HANDLE_VALUE {
                            return;
                        }
                        h = SendHandle(retry);
                    } else {
                        h = SendHandle(next);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Listener)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding() {
        assert_eq!(decode(b"area\n"), Some(Command::Area));
        assert_eq!(decode(b"copy-last"), Some(Command::CopyLast));
        assert_eq!(decode(b"rm -rf /\n"), None);
        assert_eq!(decode(b"AREA"), None);
        assert_eq!(decode(&[0xff, 0xfe]), None);
        for c in [Command::Area, Command::Window, Command::Screen, Command::Delay, Command::CopyLast, Command::Settings, Command::OpenFolder, Command::Show, Command::Quit] {
            assert_eq!(Command::parse(c.as_str()), Some(c));
        }
    }
}
