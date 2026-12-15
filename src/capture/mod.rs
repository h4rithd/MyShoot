//! Grabbing the screen, finding windows to click on, and finding the screen
//! under the mouse. One file per operating system.

use tiny_skia::Pixmap;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod win;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use mac as sys;
#[cfg(windows)]
use win as sys;

/// A window on screen, in physical pixels relative to its monitor.
#[derive(Clone, Copy, Debug)]
pub struct WinRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Captures one monitor. The result is BGRA (see gfx.rs) and fully opaque.
pub fn grab(m: &MonitorHandle, all: &[MonitorHandle]) -> Result<Pixmap, String> {
    let pm = sys::grab(m, all)?;
    if pm.width() < 1 || pm.height() < 1 {
        return Err("The screen image was empty.".into());
    }
    Ok(pm)
}

/// Visible top-level windows on this monitor, front to back.
pub fn window_rects(m: &MonitorHandle) -> Vec<WinRect> {
    let mut v = sys::window_rects(m);
    v.retain(|r| r.w >= 40 && r.h >= 30);
    v
}

/// The monitor that currently has the mouse pointer.
pub fn cursor_monitor(el: &ActiveEventLoop) -> Option<MonitorHandle> {
    let all: Vec<MonitorHandle> = el.available_monitors().collect();
    if all.len() == 1 {
        return all.into_iter().next();
    }
    sys::cursor_monitor(&all).or_else(|| el.primary_monitor()).or_else(|| all.into_iter().next())
}

/// Whether the app may record the screen (always true outside macOS).
pub fn has_permission() -> bool {
    #[cfg(target_os = "macos")]
    return mac::has_permission();
    #[cfg(not(target_os = "macos"))]
    true
}

/// Shows the macOS permission prompt (once) and returns the current state.
pub fn request_permission() -> bool {
    #[cfg(target_os = "macos")]
    return mac::request_permission();
    #[cfg(not(target_os = "macos"))]
    true
}

/// True on a Linux Wayland session (no global shortcuts, portal screenshots).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn is_wayland() -> bool {
    #[cfg(target_os = "linux")]
    return linux::is_wayland();
    #[cfg(not(target_os = "linux"))]
    false
}
