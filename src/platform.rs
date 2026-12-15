//! Small operating system helpers: window layering, local time, memory use,
//! and opening a folder or the project page.

use std::path::Path;

use winit::window::Window;

/// How a MyShoot window should float above other apps.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// The capture overlay: above everything, including the macOS menu bar.
    Overlay,
    /// Pinned images: above normal windows.
    Floating,
    /// The preview after a capture.
    Toast,
}

/// Local date and time: (year, month, day, hour, minute, second).
pub fn local_time() -> (i32, u32, u32, u32, u32, u32) {
    #[cfg(unix)]
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return (1970, 1, 1, 0, 0, 0);
        }
        (tm.tm_year + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32, tm.tm_sec as u32)
    }
    #[cfg(windows)]
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        (st.wYear as i32, st.wMonth as u32, st.wDay as u32, st.wHour as u32, st.wMinute as u32, st.wSecond as u32)
    }
}

/// Memory the app is using right now, in bytes (what the OS charges us).
pub fn memory_bytes() -> Option<u64> {
    #[cfg(target_os = "macos")]
    unsafe {
        let mut info: libc::rusage_info_v2 = std::mem::zeroed();
        let r = libc::proc_pid_rusage(
            std::process::id() as i32,
            libc::RUSAGE_INFO_V2,
            &mut info as *mut libc::rusage_info_v2 as *mut libc::rusage_info_t,
        );
        (r == 0).then_some(info.ri_phys_footprint)
    }
    #[cfg(target_os = "linux")]
    {
        let s = std::fs::read_to_string("/proc/self/statm").ok()?;
        let pages: u64 = s.split_whitespace().nth(1)?.parse().ok()?;
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        Some(pages * page.max(4096) as u64)
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut c: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut _, c.cb);
        (ok != 0).then_some(c.PrivateUsage as u64)
    }
}

/// Gives freed memory back to the operating system straight away.
pub fn trim_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
    // macOS keeps freed big blocks (our screen images) in a cache. Hand them back.
    #[cfg(target_os = "macos")]
    unsafe {
        extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}

/// Opens a folder, or a PNG/JPEG file, in the system file manager or viewer.
/// Nothing else is opened, so a changed setting can never start a program.
pub fn open_path(p: &Path) {
    if !p.is_absolute() {
        return;
    }
    let is_image = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
        .unwrap_or(false);
    let ok = match std::fs::metadata(p) {
        Ok(m) => m.is_dir() || (m.is_file() && is_image),
        Err(_) => false,
    };
    if !ok {
        return;
    }
    #[cfg(target_os = "macos")]
    spawn_detached("/usr/bin/open", &[p.as_os_str()]);
    #[cfg(target_os = "linux")]
    spawn_detached("xdg-open", &[p.as_os_str()]);
    #[cfg(windows)]
    shell_open(p.as_os_str());
}

/// The project page. A fixed address, never built from user input.
pub const PROJECT_URL: &str = "https://github.com/h4rithd/MyShoot";

pub fn open_project_page() {
    #[cfg(target_os = "macos")]
    spawn_detached("/usr/bin/open", &[std::ffi::OsStr::new(PROJECT_URL)]);
    #[cfg(target_os = "linux")]
    spawn_detached("xdg-open", &[std::ffi::OsStr::new(PROJECT_URL)]);
    #[cfg(windows)]
    shell_open(std::ffi::OsStr::new(PROJECT_URL));
}

#[cfg(unix)]
fn spawn_detached(prog: &str, args: &[&std::ffi::OsStr]) {
    // No shell is involved: the path is passed as one argument.
    let _ = std::process::Command::new(prog)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|mut c| std::thread::spawn(move || c.wait()));
}

#[cfg(windows)]
pub fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn shell_open(target: &std::ffi::OsStr) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let verb = wide(std::ffi::OsStr::new("open"));
    let t = wide(target);
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), t.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

#[cfg(windows)]
pub fn pictures_dir() -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath};
    unsafe {
        let mut p: windows_sys::core::PWSTR = std::ptr::null_mut();
        if SHGetKnownFolderPath(&FOLDERID_Pictures, 0, std::ptr::null_mut(), &mut p) != 0 || p.is_null() {
            return None;
        }
        let mut len = 0;
        while *p.add(len) != 0 {
            len += 1;
        }
        let s = std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, len));
        CoTaskMemFree(p as *const _);
        let pb = std::path::PathBuf::from(s);
        pb.is_absolute().then_some(pb)
    }
}

/// Puts a window on the right layer and makes it follow the user across
/// macOS Spaces and full screen apps.
pub fn set_layer(w: &Window, layer: Layer) {
    #[cfg(target_os = "macos")]
    mac::set_layer(w, layer);
    #[cfg(not(target_os = "macos"))]
    let _ = (w, layer);
}

/// Brings the app to the front so its window gets the keyboard.
pub fn activate_app() {
    #[cfg(target_os = "macos")]
    mac::activate();
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
    use objc2::sel;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    use super::Layer;

    const LEVEL_FLOATING: isize = 3;
    const LEVEL_STATUS: isize = 25;
    const LEVEL_SCREEN_SAVER: isize = 1000;
    const CAN_JOIN_ALL_SPACES: usize = 1 << 0;
    const STATIONARY: usize = 1 << 4;
    const IGNORES_CYCLE: usize = 1 << 6;
    const FULL_SCREEN_AUXILIARY: usize = 1 << 8;

    fn ns_window(w: &Window) -> Option<*mut AnyObject> {
        let h = w.window_handle().ok()?;
        if let RawWindowHandle::AppKit(h) = h.as_raw() {
            let view = h.ns_view.as_ptr() as *mut AnyObject;
            let win: *mut AnyObject = unsafe { msg_send![view, window] };
            (!win.is_null()).then_some(win)
        } else {
            None
        }
    }

    pub fn set_layer(w: &Window, layer: Layer) {
        let Some(win) = ns_window(w) else { return };
        let level = match layer {
            Layer::Overlay => LEVEL_SCREEN_SAVER,
            Layer::Floating => LEVEL_FLOATING,
            Layer::Toast => LEVEL_STATUS,
        };
        let behaviour = CAN_JOIN_ALL_SPACES | STATIONARY | IGNORES_CYCLE | FULL_SCREEN_AUXILIARY;
        unsafe {
            let _: () = msg_send![win, setLevel: level];
            let _: () = msg_send![win, setCollectionBehavior: behaviour];
            let _: () = msg_send![win, setHidesOnDeactivate: Bool::NO];
        }
    }

    pub fn activate() {
        unsafe {
            let Some(cls) = AnyClass::get("NSApplication") else { return };
            let app: *mut AnyObject = msg_send![cls, sharedApplication];
            if app.is_null() {
                return;
            }
            let sel_new: Sel = sel!(activate);
            let has_new: Bool = msg_send![app, respondsToSelector: sel_new];
            if has_new.as_bool() {
                let _: () = msg_send![app, activate];
            } else {
                let _: () = msg_send![app, activateIgnoringOtherApps: Bool::YES];
            }
        }
    }
}
