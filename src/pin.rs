//! A capture pinned on top of other windows.

use std::time::{Duration, Instant};

use tiny_skia::Pixmap;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::canvas::Canvas;
use crate::gfx::{self, col, R};
use crate::icons::{self, Icon};
use crate::text::Font;
use crate::theme::Theme;

#[derive(PartialEq, Debug)]
pub enum PinAct {
    None,
    Redraw,
    Close,
    Copy,
}

pub struct Pin {
    pub canvas: Canvas,
    pub img: Pixmap,
    zoom: f32,
    hover: bool,
    mouse: (f32, f32),
    mods: ModifiersState,
    last_click: Option<Instant>,
    pub theme: Theme,
}

impl Pin {
    pub fn new(canvas: Canvas, img: Pixmap, theme: Theme) -> Pin {
        Pin { canvas, img, zoom: 1.0, hover: false, mouse: (0.0, 0.0), mods: ModifiersState::empty(), last_click: None, theme }
    }

    fn buttons(&self) -> [(PinAct, R); 2] {
        let ui = self.canvas.scale();
        let s = 26.0 * ui;
        let m = 6.0 * ui;
        let x = self.canvas.w as f32 - m - s;
        [(PinAct::Close, R::new(x, m, s, s)), (PinAct::Copy, R::new(x - s - 4.0 * ui, m, s, s))]
    }

    pub fn modifiers(&mut self, m: ModifiersState) {
        self.mods = m;
    }

    pub fn hover(&mut self, inside: bool) -> PinAct {
        if self.hover != inside {
            self.hover = inside;
            return PinAct::Redraw;
        }
        PinAct::None
    }

    pub fn mouse_move(&mut self, p: (f32, f32)) -> PinAct {
        self.mouse = p;
        self.hover = true;
        PinAct::Redraw
    }

    pub fn mouse_button(&mut self, b: MouseButton, st: ElementState) -> PinAct {
        if b != MouseButton::Left || st != ElementState::Pressed {
            return PinAct::None;
        }
        for (act, r) in self.buttons() {
            if self.hover && r.contains(self.mouse) {
                return act;
            }
        }
        let now = Instant::now();
        if self.last_click.map(|t| now.duration_since(t) < Duration::from_millis(400)).unwrap_or(false) {
            return PinAct::Close;
        }
        self.last_click = Some(now);
        let _ = self.canvas.window.drag_window();
        PinAct::None
    }

    pub fn wheel(&mut self, d: MouseScrollDelta) -> PinAct {
        let dy = match d {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(p) => (p.y / 30.0) as f32,
        };
        if dy.abs() < 0.01 {
            return PinAct::None;
        }
        let z = (self.zoom * if dy > 0.0 { 1.1 } else { 1.0 / 1.1 }).clamp(0.2, 4.0);
        if (z - self.zoom).abs() < 0.001 {
            return PinAct::None;
        }
        self.zoom = z;
        let w = (self.img.width() as f32 * z).round().max(40.0) as u32;
        let h = (self.img.height() as f32 * z).round().max(30.0) as u32;
        let _ = self.canvas.window.request_inner_size(PhysicalSize::new(w, h));
        PinAct::Redraw
    }

    pub fn key(&mut self, ev: &KeyEvent) -> PinAct {
        if ev.state != ElementState::Pressed {
            return PinAct::None;
        }
        let cmd = if cfg!(target_os = "macos") { self.mods.super_key() } else { self.mods.control_key() };
        match &ev.logical_key {
            Key::Named(NamedKey::Escape) => PinAct::Close,
            Key::Character(s) if cmd && s.as_str().eq_ignore_ascii_case("c") => PinAct::Copy,
            Key::Character(s) if cmd && s.as_str().eq_ignore_ascii_case("w") => PinAct::Close,
            _ => PinAct::None,
        }
    }

    pub fn draw(&mut self, font: Option<&Font>) {
        let ui = self.canvas.scale();
        let th = self.theme;
        let buttons = self.buttons();
        let hover = self.hover;
        let mouse = self.mouse;
        let zoom = self.zoom;
        let img = &self.img;
        self.canvas.present(|pm| {
            let (w, h) = (pm.width() as f32, pm.height() as f32);
            pm.fill(tiny_skia::Color::BLACK);
            gfx::draw_scaled(pm, img, &R::new(0.0, 0.0, w, h));
            gfx::stroke_rrect(pm, &R::new(0.5, 0.5, w - 1.0, h - 1.0), 0.0, col(th.accent, 0.9), 1.0 * ui);
            if hover {
                for (act, r) in &buttons {
                    let over = r.contains(mouse);
                    gfx::fill_rrect(pm, r, 7.0 * ui, col([0x18, 0x1B, 0x24], if over { 1.0 } else { 0.85 }));
                    let icon = if *act == PinAct::Close { Icon::Close } else { Icon::Copy };
                    let (cx, cy) = r.center();
                    icons::draw(pm, icon, cx, cy, 15.0 * ui, col([0xE7, 0xEB, 0xF3], 1.0));
                }
                if let Some(f) = font {
                    let label = format!("{}%", (zoom * 100.0).round() as i32);
                    let px = 11.0 * ui;
                    let tw = f.width(&label, px) + 12.0 * ui;
                    let r = R::new(6.0 * ui, 6.0 * ui, tw, 22.0 * ui);
                    gfx::fill_rrect(pm, &r, 6.0 * ui, col([0x18, 0x1B, 0x24], 0.85));
                    f.draw(pm, &label, r.x + 6.0 * ui, r.y + (r.h - f.ascent(px)) / 2.0 - 1.0 * ui, px, [0xE7, 0xEB, 0xF3], 1.0);
                }
            }
        });
    }
}
