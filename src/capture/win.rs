//! Windows: GDI screen copy and the desktop window list.
//! The process is per-monitor DPI aware (winit sets it and the manifest says
//! so), so every coordinate here is in real screen pixels.

use std::ffi::c_void;

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetCursorPos, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use winit::monitor::MonitorHandle;

use super::WinRect;

pub fn grab(m: &MonitorHandle, _all: &[MonitorHandle]) -> Result<Pixmap, String> {
    let pos = m.position();
    let size = m.size();
    let (w, h) = (size.width as i32, size.height as i32);
    if w <= 0 || h <= 0 || w > 32768 || h > 32768 {
        return Err("The screen has an unexpected size.".into());
    }
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return Err("Could not open the screen.".into());
        }
        let mem = CreateCompatibleDC(screen);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if mem.is_null() || dib.is_null() || bits.is_null() {
            if !dib.is_null() {
                DeleteObject(dib);
            }
            if !mem.is_null() {
                DeleteDC(mem);
            }
            ReleaseDC(std::ptr::null_mut(), screen);
            return Err("Not enough memory for the screen image.".into());
        }
        let old = SelectObject(mem, dib);
        let ok = BitBlt(mem, 0, 0, w, h, screen, pos.x, pos.y, SRCCOPY | CAPTUREBLT);
        let result = if ok != 0 {
            let len = w as usize * h as usize * 4;
            let src = std::slice::from_raw_parts(bits as *const u8, len);
            match Pixmap::new(w as u32, h as u32) {
                Some(mut pm) => {
                    // GDI gives BGRX, which is already our byte order. Only alpha needs fixing.
                    pm.data_mut().copy_from_slice(src);
                    for px in pm.data_mut().chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                    Ok(pm)
                }
                None => Err("Not enough memory for the screen image.".into()),
            }
        } else {
            Err("Windows refused to copy the screen.".into())
        };
        SelectObject(mem, old);
        DeleteObject(dib);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);
        result
    }
}

struct EnumState {
    own_pid: u32,
    rects: Vec<RECT>,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let st = &mut *(lparam as *mut EnumState);
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
        return 1;
    }
    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    if ex & WS_EX_TOOLWINDOW != 0 || ex & WS_EX_NOACTIVATE != 0 {
        return 1;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == st.own_pid {
        return 1;
    }
    let mut cloaked: u32 = 0;
    if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, &mut cloaked as *mut u32 as *mut c_void, 4) == 0 && cloaked != 0 {
        return 1;
    }
    if GetWindowTextLengthW(hwnd) == 0 {
        return 1;
    }
    let mut r: RECT = std::mem::zeroed();
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS as u32,
        &mut r as *mut RECT as *mut c_void,
        std::mem::size_of::<RECT>() as u32,
    ) != 0
    {
        return 1;
    }
    if st.rects.len() < 512 {
        st.rects.push(r);
    }
    1
}

pub fn window_rects(m: &MonitorHandle) -> Vec<WinRect> {
    let pos = m.position();
    let mut st = EnumState { own_pid: std::process::id(), rects: Vec::new() };
    unsafe {
        EnumWindows(Some(enum_proc), &mut st as *mut EnumState as LPARAM);
    }
    st.rects
        .into_iter()
        .map(|r| WinRect { x: r.left - pos.x, y: r.top - pos.y, w: r.right - r.left, h: r.bottom - r.top })
        .collect()
}

pub fn cursor_monitor(all: &[MonitorHandle]) -> Option<MonitorHandle> {
    let mut p = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut p) } == 0 {
        return None;
    }
    all.iter()
        .find(|m| {
            let pos = m.position();
            let s = m.size();
            p.x >= pos.x && p.y >= pos.y && p.x < pos.x + s.width as i32 && p.y < pos.y + s.height as i32
        })
        .cloned()
}
