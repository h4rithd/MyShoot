//! macOS: Core Graphics display capture and the on-screen window list.

use std::ffi::c_void;

use tiny_skia::Pixmap;
use winit::monitor::MonitorHandle;
use winit::platform::macos::MonitorHandleExtMacOS;

use super::WinRect;

type CFRef = *const c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGPoint {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGSize {
    width: f64,
    height: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGDisplayCreateImage(display: u32) -> CFRef;
    fn CGImageGetWidth(image: CFRef) -> usize;
    fn CGImageGetHeight(image: CFRef) -> usize;
    fn CGImageRelease(image: CFRef);
    fn CGColorSpaceCreateWithName(name: CFRef) -> CFRef;
    fn CGColorSpaceRelease(cs: CFRef);
    fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bpc: usize, bpr: usize, cs: CFRef, info: u32) -> CFRef;
    fn CGContextDrawImage(ctx: CFRef, rect: CGRect, image: CFRef);
    fn CGContextRelease(ctx: CFRef);
    fn CGContextSetInterpolationQuality(ctx: CFRef, q: i32);
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> CFRef;
    fn CGRectMakeWithDictionaryRepresentation(dict: CFRef, rect: *mut CGRect) -> bool;
    fn CGDisplayBounds(display: u32) -> CGRect;
    fn CGEventCreate(source: CFRef) -> CFRef;
    fn CGEventGetLocation(event: CFRef) -> CGPoint;
    fn CGGetDisplaysWithPoint(p: CGPoint, max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    static kCGColorSpaceSRGB: CFRef;
    static kCGWindowLayer: CFRef;
    static kCGWindowBounds: CFRef;
    static kCGWindowOwnerPID: CFRef;
    static kCGWindowAlpha: CFRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: CFRef);
    fn CFArrayGetCount(a: CFRef) -> isize;
    fn CFArrayGetValueAtIndex(a: CFRef, i: isize) -> CFRef;
    fn CFDictionaryGetValue(d: CFRef, key: CFRef) -> CFRef;
    fn CFNumberGetValue(n: CFRef, ty: isize, out: *mut c_void) -> bool;
}

const K_CF_NUMBER_SINT32: isize = 3;
const K_CF_NUMBER_FLOAT64: isize = 6;
const ALPHA_PREMULTIPLIED_FIRST: u32 = 2;
const BYTE_ORDER_32_LITTLE: u32 = 2 << 12;
const ON_SCREEN_ONLY: u32 = 1 << 0;
const EXCLUDE_DESKTOP: u32 = 1 << 4;

pub fn has_permission() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() }
}

pub fn request_permission() -> bool {
    unsafe { CGRequestScreenCaptureAccess() }
}

pub fn grab(m: &MonitorHandle, _all: &[MonitorHandle]) -> Result<Pixmap, String> {
    let id = m.native_id();
    unsafe {
        let img = CGDisplayCreateImage(id);
        if img.is_null() {
            return Err("macOS did not return a screen image. Check Screen Recording permission.".into());
        }
        let w = CGImageGetWidth(img);
        let h = CGImageGetHeight(img);
        if w == 0 || h == 0 || w > 32768 || h > 32768 {
            CGImageRelease(img);
            return Err("The screen image has an unexpected size.".into());
        }
        let Some(mut pm) = Pixmap::new(w as u32, h as u32) else {
            CGImageRelease(img);
            return Err("Not enough memory for the screen image.".into());
        };
        // Draw into a BGRA sRGB buffer, so colours are converted from the display profile.
        let cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        let ctx = CGBitmapContextCreate(
            pm.data_mut().as_mut_ptr() as *mut c_void,
            w,
            h,
            8,
            w * 4,
            cs,
            ALPHA_PREMULTIPLIED_FIRST | BYTE_ORDER_32_LITTLE,
        );
        if ctx.is_null() {
            CGColorSpaceRelease(cs);
            CGImageRelease(img);
            return Err("Could not prepare the screen image.".into());
        }
        CGContextSetInterpolationQuality(ctx, 1);
        let rect = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: w as f64, height: h as f64 } };
        CGContextDrawImage(ctx, rect, img);
        CGContextRelease(ctx);
        CGColorSpaceRelease(cs);
        CGImageRelease(img);
        for px in pm.data_mut().chunks_exact_mut(4) {
            px[3] = 255;
        }
        Ok(pm)
    }
}

pub fn window_rects(m: &MonitorHandle) -> Vec<WinRect> {
    let id = m.native_id();
    let scale = m.scale_factor();
    let own_pid = std::process::id() as i32;
    let mut out = Vec::new();
    unsafe {
        let db = CGDisplayBounds(id);
        let list = CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0);
        if list.is_null() {
            return out;
        }
        let n = CFArrayGetCount(list);
        for i in 0..n {
            let d = CFArrayGetValueAtIndex(list, i);
            if d.is_null() {
                continue;
            }
            let mut layer: i32 = -1;
            let ln = CFDictionaryGetValue(d, kCGWindowLayer);
            if ln.is_null() || !CFNumberGetValue(ln, K_CF_NUMBER_SINT32, &mut layer as *mut i32 as *mut c_void) || layer != 0 {
                continue;
            }
            let mut pid: i32 = 0;
            let pn = CFDictionaryGetValue(d, kCGWindowOwnerPID);
            if !pn.is_null() && CFNumberGetValue(pn, K_CF_NUMBER_SINT32, &mut pid as *mut i32 as *mut c_void) && pid == own_pid {
                continue;
            }
            let mut alpha: f64 = 1.0;
            let an = CFDictionaryGetValue(d, kCGWindowAlpha);
            if !an.is_null() && CFNumberGetValue(an, K_CF_NUMBER_FLOAT64, &mut alpha as *mut f64 as *mut c_void) && alpha <= 0.01 {
                continue;
            }
            let bd = CFDictionaryGetValue(d, kCGWindowBounds);
            let mut r = CGRect::default();
            if bd.is_null() || !CGRectMakeWithDictionaryRepresentation(bd, &mut r) {
                continue;
            }
            let x = ((r.origin.x - db.origin.x) * scale).round() as i32;
            let y = ((r.origin.y - db.origin.y) * scale).round() as i32;
            let w = (r.size.width * scale).round() as i32;
            let h = (r.size.height * scale).round() as i32;
            out.push(WinRect { x, y, w, h });
        }
        CFRelease(list);
    }
    out
}

pub fn cursor_monitor(all: &[MonitorHandle]) -> Option<MonitorHandle> {
    unsafe {
        let ev = CGEventCreate(std::ptr::null());
        if ev.is_null() {
            return None;
        }
        let p = CGEventGetLocation(ev);
        CFRelease(ev);
        let mut id: u32 = 0;
        let mut count: u32 = 0;
        if CGGetDisplaysWithPoint(p, 1, &mut id, &mut count) != 0 || count == 0 {
            return None;
        }
        all.iter().find(|m| m.native_id() == id).cloned()
    }
}
