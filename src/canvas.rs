//! A window we draw into ourselves. tiny-skia draws straight into the memory
//! the system shows (see gfx.rs for why colours are stored as BGRA), so there
//! is no extra full-size frame buffer. On macOS that memory is an IOSurface
//! (canvas_mac.rs); elsewhere softbuffer provides it.

use std::rc::Rc;

use tiny_skia::PixmapMut;
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

#[cfg(not(target_os = "macos"))]
pub struct Ctx(softbuffer::Context<OwnedDisplayHandle>);
#[cfg(target_os = "macos")]
pub struct Ctx;

impl Ctx {
    pub fn new(display: OwnedDisplayHandle) -> Option<Ctx> {
        #[cfg(not(target_os = "macos"))]
        return softbuffer::Context::new(display).ok().map(Ctx);
        #[cfg(target_os = "macos")]
        {
            let _ = display;
            Some(Ctx)
        }
    }
}

pub struct Canvas {
    #[cfg(target_os = "macos")]
    surface: crate::canvas_mac::Presenter,
    #[cfg(not(target_os = "macos"))]
    surface: softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>,
    pub window: Rc<Window>,
    pub w: u32,
    pub h: u32,
}

impl Canvas {
    pub fn new(ctx: &Ctx, window: Window) -> Result<Canvas, String> {
        let window = Rc::new(window);
        #[cfg(target_os = "macos")]
        let surface = {
            let _ = ctx;
            crate::canvas_mac::Presenter::new(&window)?
        };
        #[cfg(not(target_os = "macos"))]
        let surface = softbuffer::Surface::new(&ctx.0, window.clone()).map_err(|e| e.to_string())?;
        let size = window.inner_size();
        let mut c = Canvas { surface, window, w: 0, h: 0 };
        c.resize(size.width, size.height);
        Ok(c)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == (self.w, self.h) {
            return;
        }
        #[cfg(not(target_os = "macos"))]
        {
            use std::num::NonZeroU32;
            if let (Some(nw), Some(nh)) = (NonZeroU32::new(w), NonZeroU32::new(h)) {
                if self.surface.resize(nw, nh).is_err() {
                    return;
                }
            }
        }
        self.w = w;
        self.h = h;
    }

    pub fn scale(&self) -> f32 {
        self.window.scale_factor() as f32
    }

    /// Lets `draw` paint the whole frame, then shows it.
    pub fn present(&mut self, draw: impl FnOnce(&mut PixmapMut)) {
        let size = self.window.inner_size();
        self.resize(size.width, size.height);
        let (w, h) = (self.w, self.h);
        #[cfg(target_os = "macos")]
        {
            let scale = self.window.scale_factor();
            self.surface.present(w, h, scale, draw);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let Ok(mut buf) = self.surface.buffer_mut() else { return };
            if buf.len() != w as usize * h as usize {
                return;
            }
            {
                // A u32 slice viewed as bytes: same memory, 4x the length, alignment only goes down.
                let bytes: &mut [u8] = unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len() * 4) };
                if let Some(mut pm) = PixmapMut::from_bytes(bytes, w, h) {
                    draw(&mut pm);
                }
            }
            let _ = buf.present();
        }
    }
}
