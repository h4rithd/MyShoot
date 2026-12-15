//! The small preview in the corner after a capture (and short messages).
//! It never takes the keyboard focus and hides itself after a few seconds.

use std::time::{Duration, Instant};

use tiny_skia::Pixmap;
use winit::event::{ElementState, MouseButton};

use crate::canvas::Canvas;
use crate::gfx::{self, col, R};
use crate::icons::{self, Icon};
use crate::text::Font;
use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastBtn {
    Save,
    Pin,
    Open,
    Close,
}

#[derive(PartialEq, Debug)]
pub enum ToastAct {
    None,
    Redraw,
    Close,
    Button(ToastBtn),
}

pub const THUMB_W: f32 = 256.0;
pub const THUMB_H: f32 = 140.0;
pub const WIDTH: f32 = 280.0;

pub struct Toast {
    pub canvas: Canvas,
    thumb: Option<Pixmap>,
    title: String,
    sub: String,
    buttons: Vec<ToastBtn>,
    deadline: Instant,
    life: Duration,
    hovered: bool,
    mouse: (f32, f32),
    pub theme: Theme,
}

/// The window height for a toast with or without a thumbnail (logical pixels).
pub fn height(has_thumb: bool, has_buttons: bool) -> f32 {
    let mut h = 12.0 + 40.0 + 12.0;
    if has_thumb {
        h += THUMB_H + 8.0;
    }
    if has_buttons {
        h += 36.0;
    }
    h
}

impl Toast {
    pub fn new(canvas: Canvas, thumb: Option<Pixmap>, title: String, sub: String, buttons: Vec<ToastBtn>, secs: u64, theme: Theme) -> Toast {
        let life = Duration::from_secs(secs);
        Toast { canvas, thumb, title, sub, buttons, deadline: Instant::now() + life, life, hovered: false, mouse: (0.0, 0.0), theme }
    }

    pub fn deadline(&self) -> Option<Instant> {
        (!self.hovered).then_some(self.deadline)
    }

    pub fn expired(&self, now: Instant) -> bool {
        !self.hovered && now >= self.deadline
    }

    pub fn hover(&mut self, inside: bool) -> ToastAct {
        self.hovered = inside;
        if !inside {
            self.deadline = Instant::now() + self.life.min(Duration::from_secs(3));
        }
        ToastAct::Redraw
    }

    fn button_rects(&self) -> Vec<(ToastBtn, R)> {
        let ui = self.canvas.scale();
        let n = self.buttons.len() as f32;
        if n == 0.0 {
            return Vec::new();
        }
        let pad = 12.0 * ui;
        let gap = 6.0 * ui;
        let bw = (self.canvas.w as f32 - 2.0 * pad - gap * (n - 1.0)) / n;
        let y = self.canvas.h as f32 - pad - 28.0 * ui;
        self.buttons.iter().enumerate().map(|(i, b)| (*b, R::new(pad + i as f32 * (bw + gap), y, bw, 28.0 * ui))).collect()
    }

    pub fn mouse_move(&mut self, p: (f32, f32)) -> ToastAct {
        self.mouse = p;
        self.hovered = true;
        ToastAct::Redraw
    }

    pub fn mouse_button(&mut self, b: MouseButton, st: ElementState) -> ToastAct {
        if b != MouseButton::Left || st != ElementState::Pressed {
            return ToastAct::None;
        }
        for (btn, r) in self.button_rects() {
            if r.contains(self.mouse) {
                return ToastAct::Button(btn);
            }
        }
        if self.thumb.is_some() {
            return ToastAct::Button(ToastBtn::Open);
        }
        ToastAct::Close
    }

    pub fn draw(&mut self, font: Option<&Font>) {
        let ui = self.canvas.scale();
        let th = self.theme;
        let buttons = self.button_rects();
        let mouse = self.mouse;
        let hovered = self.hovered;
        let left = self.deadline.saturating_duration_since(Instant::now()).as_secs_f32() / self.life.as_secs_f32();
        let (thumb, title, sub) = (&self.thumb, &self.title, &self.sub);
        self.canvas.present(|pm| {
            let (w, h) = (pm.width() as f32, pm.height() as f32);
            pm.fill(tiny_skia::Color::TRANSPARENT);
            let card = R::new(0.0, 0.0, w, h);
            gfx::fill_rect(pm, &card, col(th.panel, 1.0));
            gfx::stroke_rrect(pm, &card.inset(0.5), 0.0, col(th.border, th.border_alpha), 1.0 * ui);
            let pad = 12.0 * ui;
            let mut y = pad;
            if let Some(t) = thumb {
                let box_ = R::new(pad, y, w - 2.0 * pad, THUMB_H * ui);
                gfx::fill_rrect(pm, &box_, 8.0 * ui, col([0x0B, 0x0D, 0x12], 1.0));
                let s = (box_.w / t.width() as f32).min(box_.h / t.height() as f32);
                let (tw, tht) = (t.width() as f32 * s, t.height() as f32 * s);
                let r = R::new(box_.x + (box_.w - tw) / 2.0, box_.y + (box_.h - tht) / 2.0, tw, tht);
                gfx::draw_scaled(pm, t, &r);
                y = box_.bottom() + 8.0 * ui;
            } else {
                icons::draw(pm, Icon::Logo, pad + 14.0 * ui, y + 20.0 * ui, 26.0 * ui, col(th.accent, 1.0));
            }
            if let Some(f) = font {
                let tx = if thumb.is_some() { pad } else { pad + 38.0 * ui };
                let maxw = w - tx - pad;
                f.draw(pm, &f.ellipsize(title, 13.5 * ui, maxw), tx, y + 2.0 * ui, 13.5 * ui, th.text, 1.0);
                f.draw(pm, &f.ellipsize(sub, 11.5 * ui, maxw), tx, y + 22.0 * ui, 11.5 * ui, th.mute, 1.0);
            }
            for (b, r) in &buttons {
                let over = r.contains(mouse) && hovered;
                gfx::fill_rrect(pm, r, 7.0 * ui, col(th.hover, if over { th.hover_alpha * 2.2 } else { th.hover_alpha }));
                if let Some(f) = font {
                    let label = match b {
                        ToastBtn::Save => "Save",
                        ToastBtn::Pin => "Pin",
                        ToastBtn::Open => "Open",
                        ToastBtn::Close => "Close",
                    };
                    let (cx, cy) = r.center();
                    f.draw_centered(pm, label, cx, cy, 12.0 * ui, th.text, 1.0);
                }
            }
            if !hovered {
                let bar = R::new(0.0, h - 3.0 * ui, w * left.clamp(0.0, 1.0), 3.0 * ui);
                gfx::fill_rect(pm, &bar, col(th.accent, 0.9));
            }
        });
    }
}
