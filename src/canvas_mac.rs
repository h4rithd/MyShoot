//! macOS: we draw straight into one IOSurface that the window server shows.
//! No per-frame buffer, no Core Animation copy, nothing left behind on close.

use std::ffi::c_void;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use tiny_skia::PixmapMut;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

type CFRef = *const c_void;

#[link(name = "IOSurface", kind = "framework")]
extern "C" {
    fn IOSurfaceCreate(props: CFRef) -> CFRef;
    fn IOSurfaceLock(s: CFRef, options: u32, seed: *mut u32) -> i32;
    fn IOSurfaceUnlock(s: CFRef, options: u32, seed: *mut u32) -> i32;
    fn IOSurfaceGetBaseAddress(s: CFRef) -> *mut c_void;
    fn IOSurfaceGetBytesPerRow(s: CFRef) -> usize;
    fn IOSurfaceGetHeight(s: CFRef) -> usize;
    fn IOSurfaceSetValue(s: CFRef, key: CFRef, value: CFRef);
    static kIOSurfaceWidth: CFRef;
    static kIOSurfaceHeight: CFRef;
    static kIOSurfaceBytesPerElement: CFRef;
    static kIOSurfaceBytesPerRow: CFRef;
    static kIOSurfacePixelFormat: CFRef;
    static kIOSurfaceColorSpace: CFRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: CFRef);
    fn CFDictionaryCreateMutable(alloc: CFRef, cap: isize, kcb: CFRef, vcb: CFRef) -> CFRef;
    fn CFDictionarySetValue(d: CFRef, k: CFRef, v: CFRef);
    fn CFNumberCreate(alloc: CFRef, ty: isize, value: *const c_void) -> CFRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorSpaceCreateWithName(name: CFRef) -> CFRef;
    fn CGColorSpaceCopyPropertyList(cs: CFRef) -> CFRef;
    fn CGColorSpaceRelease(cs: CFRef);
    static kCGColorSpaceSRGB: CFRef;
}

#[link(name = "QuartzCore", kind = "framework")]
extern "C" {}

const K_CF_NUMBER_SINT64: isize = 4;
const BGRA: i64 = 0x4247_5241;

pub struct Presenter {
    layer: Retained<AnyObject>,
    /// Two surfaces: we draw into one while the screen shows the other, so a
    /// half-drawn frame is never visible. The second is made on first need.
    surfaces: [CFRef; 2],
    front: usize,
    w: usize,
    h: usize,
    stride: usize,
    /// Used only when the surface rows are padded (odd widths).
    scratch: Vec<u8>,
}

unsafe fn num(v: i64) -> CFRef {
    CFNumberCreate(std::ptr::null(), K_CF_NUMBER_SINT64, &v as *const i64 as *const c_void)
}

unsafe fn create_surface(w: usize, h: usize) -> CFRef {
    let d = CFDictionaryCreateMutable(
        std::ptr::null(),
        0,
        &kCFTypeDictionaryKeyCallBacks as *const c_void,
        &kCFTypeDictionaryValueCallBacks as *const c_void,
    );
    let pairs = [
        (kIOSurfaceWidth, w as i64),
        (kIOSurfaceHeight, h as i64),
        (kIOSurfaceBytesPerElement, 4),
        (kIOSurfaceBytesPerRow, (w * 4) as i64),
        (kIOSurfacePixelFormat, BGRA),
    ];
    for (k, v) in pairs {
        let n = num(v);
        CFDictionarySetValue(d, k, n);
        CFRelease(n);
    }
    let s = IOSurfaceCreate(d);
    CFRelease(d);
    if !s.is_null() {
        // Our pixels are sRGB; tell the window server so it shows them true to colour.
        let cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        if !cs.is_null() {
            let pl = CGColorSpaceCopyPropertyList(cs);
            if !pl.is_null() {
                IOSurfaceSetValue(s, kIOSurfaceColorSpace, pl);
                CFRelease(pl);
            }
            CGColorSpaceRelease(cs);
        }
    }
    s
}

impl Presenter {
    pub fn new(window: &Window) -> Result<Presenter, String> {
        let h = window.window_handle().map_err(|e| e.to_string())?;
        let RawWindowHandle::AppKit(h) = h.as_raw() else { return Err("Not an AppKit window.".into()) };
        let view = h.ns_view.as_ptr() as *mut AnyObject;
        unsafe {
            let _: () = msg_send![view, setWantsLayer: Bool::YES];
            let root: *mut AnyObject = msg_send![view, layer];
            if root.is_null() {
                return Err("The window has no layer.".into());
            }
            let cls = AnyClass::get("CALayer").ok_or("Core Animation is missing.")?;
            let layer: Option<Retained<AnyObject>> = objc2::msg_send_id![cls, new];
            let layer = layer.ok_or("Could not create a layer.")?;
            let gravity = objc2_foundation::NSString::from_str("topLeft");
            let _: () = msg_send![&*layer, setContentsGravity: &*gravity];
            let _: () = msg_send![&*layer, setOpaque: Bool::YES];
            let _: () = msg_send![&*layer, setMasksToBounds: Bool::YES];
            let _: () = msg_send![root, addSublayer: &*layer];
            Ok(Presenter { layer, surfaces: [std::ptr::null(); 2], front: 1, w: 0, h: 0, stride: 0, scratch: Vec::new() })
        }
    }

    fn release_surfaces(&mut self) {
        unsafe {
            let _: () = msg_send![&*self.layer, setContents: std::ptr::null::<AnyObject>()];
            for s in &mut self.surfaces {
                if !s.is_null() {
                    CFRelease(*s);
                    *s = std::ptr::null();
                }
            }
        }
    }

    fn ensure(&mut self, w: usize, h: usize, scale: f64) {
        if w == self.w && h == self.h {
            return;
        }
        self.release_surfaces();
        self.w = w;
        self.h = h;
        self.stride = 0;
        self.scratch = Vec::new();
        unsafe {
            let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w as f64 / scale, h as f64 / scale));
            let _: () = msg_send![&*self.layer, setFrame: frame];
            let _: () = msg_send![&*self.layer, setContentsScale: scale];
        }
    }

    /// The surface to draw the next frame into.
    fn back(&mut self) -> CFRef {
        let i = 1 - self.front;
        if self.surfaces[i].is_null() {
            unsafe {
                let s = create_surface(self.w, self.h);
                if s.is_null() || IOSurfaceGetHeight(s) < self.h {
                    if !s.is_null() {
                        CFRelease(s);
                    }
                    return std::ptr::null();
                }
                let stride = IOSurfaceGetBytesPerRow(s);
                if self.stride != 0 && stride != self.stride {
                    CFRelease(s);
                    return std::ptr::null();
                }
                self.stride = stride;
                if stride != self.w * 4 && self.scratch.is_empty() {
                    self.scratch = vec![0; self.w * self.h * 4];
                }
                self.surfaces[i] = s;
            }
        }
        self.surfaces[i]
    }

    pub fn present(&mut self, w: u32, h: u32, scale: f64, draw: impl FnOnce(&mut PixmapMut)) {
        let (w, h) = (w as usize, h as usize);
        self.ensure(w, h, scale);
        let surface = self.back();
        if surface.is_null() {
            return;
        }
        unsafe {
            if IOSurfaceLock(surface, 0, std::ptr::null_mut()) != 0 {
                return;
            }
            let base = IOSurfaceGetBaseAddress(surface) as *mut u8;
            if self.stride == w * 4 {
                let bytes = std::slice::from_raw_parts_mut(base, w * h * 4);
                if let Some(mut pm) = PixmapMut::from_bytes(bytes, w as u32, h as u32) {
                    draw(&mut pm);
                }
            } else {
                if let Some(mut pm) = PixmapMut::from_bytes(&mut self.scratch, w as u32, h as u32) {
                    draw(&mut pm);
                }
                for row in 0..h {
                    std::ptr::copy_nonoverlapping(self.scratch.as_ptr().add(row * w * 4), base.add(row * self.stride), w * 4);
                }
            }
            IOSurfaceUnlock(surface, 0, std::ptr::null_mut());
            self.front = 1 - self.front;

            let ca = AnyClass::get("CATransaction");
            if let Some(ca) = ca {
                let _: () = msg_send![ca, begin];
                let _: () = msg_send![ca, setDisableActions: Bool::YES];
            }
            let _: () = msg_send![&*self.layer, setContents: surface as *mut AnyObject];
            if let Some(ca) = ca {
                let _: () = msg_send![ca, commit];
            }
        }
    }
}

impl Drop for Presenter {
    fn drop(&mut self) {
        self.release_surfaces();
        unsafe {
            let _: () = msg_send![&*self.layer, removeFromSuperlayer];
        }
    }
}
