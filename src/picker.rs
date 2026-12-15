//! The custom colour pop-up: colour square, hue bar, hex field, eyedropper,
//! recent colours. No RGB fields, as agreed in the design.

use tiny_skia::{GradientStop, LinearGradient, Paint, Point, PixmapMut, SpreadMode, Transform};

use crate::gfx::{self, col, hsv_to_rgb, parse_hex, rgb_to_hex, rgb_to_hsv, Rgb, R};
use crate::icons::{self, Icon};
use crate::text::Font;
use crate::theme::Theme;

pub const W: f32 = 244.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickHit {
    Sv,
    Hue,
    Eye,
    Use,
    Field,
    Recent(usize),
    Inside,
    Outside,
}

pub enum PickKey {
    /// Keep the picker open.
    Stay,
    /// Close and keep the colour.
    Apply,
}

pub struct Picker {
    pub h: f32,
    pub s: f32,
    pub v: f32,
    pub hex: String,
    pub bad: bool,
    /// The hex text is "selected": the first key typed replaces it.
    pub fresh: bool,
    /// Top-left corner, in window pixels.
    pub origin: (f32, f32),
}

pub struct Layout {
    pub panel: R,
    pub sv: R,
    pub hue: R,
    pub preview: R,
    pub field: R,
    pub eye: R,
    pub recent: Vec<R>,
    pub use_btn: R,
}

impl Picker {
    pub fn new(c: Rgb) -> Picker {
        let (h, s, v) = rgb_to_hsv(c);
        Picker { h, s, v, hex: rgb_to_hex(c), bad: false, fresh: true, origin: (0.0, 0.0) }
    }

    pub fn color(&self) -> Rgb {
        hsv_to_rgb(self.h, self.s, self.v)
    }

    pub fn height(ui: f32, n_recent: usize) -> f32 {
        let recent_row = if n_recent > 0 { 28.0 } else { 0.0 };
        (12.0 + 150.0 + 12.0 + 14.0 + 12.0 + 30.0 + recent_row + 10.0 + 26.0 + 12.0) * ui
    }

    pub fn layout(&self, ui: f32, n_recent: usize) -> Layout {
        let (x, y) = self.origin;
        let pad = 12.0 * ui;
        let inner = (W - 24.0) * ui;
        let panel = R::new(x, y, W * ui, Self::height(ui, n_recent));
        let sv = R::new(x + pad, y + pad, inner, 150.0 * ui);
        let hue = R::new(x + pad, sv.bottom() + 12.0 * ui, inner, 14.0 * ui);
        let row = hue.bottom() + 12.0 * ui;
        let preview = R::new(x + pad, row, 30.0 * ui, 30.0 * ui);
        let eye = R::new(x + pad + inner - 30.0 * ui, row, 30.0 * ui, 30.0 * ui);
        let field = R::new(preview.right() + 8.0 * ui, row, eye.x - 8.0 * ui - (preview.right() + 8.0 * ui), 30.0 * ui);
        let mut ry = row + 30.0 * ui;
        let mut recent = Vec::new();
        if n_recent > 0 {
            ry += 10.0 * ui;
            for i in 0..n_recent.min(8) {
                recent.push(R::new(x + pad + i as f32 * 24.0 * ui, ry, 18.0 * ui, 18.0 * ui));
            }
            ry += 18.0 * ui;
        }
        let use_btn = R::new(x + pad + inner - 56.0 * ui, ry + 10.0 * ui, 56.0 * ui, 26.0 * ui);
        Layout { panel, sv, hue, preview, field, eye, recent, use_btn }
    }

    pub fn hit(&self, p: (f32, f32), ui: f32, n_recent: usize) -> PickHit {
        let l = self.layout(ui, n_recent);
        if !l.panel.contains(p) {
            return PickHit::Outside;
        }
        if l.sv.inset(-4.0 * ui).contains(p) {
            return PickHit::Sv;
        }
        if l.hue.inset(-5.0 * ui).contains(p) {
            return PickHit::Hue;
        }
        if l.eye.contains(p) {
            return PickHit::Eye;
        }
        if l.use_btn.contains(p) {
            return PickHit::Use;
        }
        if l.field.contains(p) {
            return PickHit::Field;
        }
        for (i, r) in l.recent.iter().enumerate() {
            if r.contains(p) {
                return PickHit::Recent(i);
            }
        }
        PickHit::Inside
    }

    pub fn drag_sv(&mut self, p: (f32, f32), ui: f32, n_recent: usize) {
        let l = self.layout(ui, n_recent);
        self.s = ((p.0 - l.sv.x) / l.sv.w).clamp(0.0, 1.0);
        self.v = 1.0 - ((p.1 - l.sv.y) / l.sv.h).clamp(0.0, 1.0);
        self.sync_hex();
    }

    pub fn drag_hue(&mut self, p: (f32, f32), ui: f32, n_recent: usize) {
        let l = self.layout(ui, n_recent);
        self.h = ((p.0 - l.hue.x) / l.hue.w).clamp(0.0, 0.9999) * 360.0;
        self.sync_hex();
    }

    pub fn set(&mut self, c: Rgb) {
        let (h, s, v) = rgb_to_hsv(c);
        // Keep the hue when the colour is grey, so the square does not jump.
        if s > 0.0 && v > 0.0 {
            self.h = h;
        }
        self.s = s;
        self.v = v;
        self.sync_hex();
    }

    fn sync_hex(&mut self) {
        self.hex = rgb_to_hex(self.color());
        self.bad = false;
        self.fresh = true;
    }

    /// Typing into the hex field. The colour follows as soon as it is valid.
    pub fn type_text(&mut self, t: &str) {
        if std::mem::take(&mut self.fresh) {
            self.hex.clear();
        }
        for ch in t.chars() {
            if (ch.is_ascii_hexdigit() || (ch == '#' && self.hex.is_empty())) && self.hex.len() < 7 {
                self.hex.push(ch.to_ascii_uppercase());
            }
        }
        self.after_edit();
    }

    pub fn paste(&mut self, t: &str) {
        self.fresh = false;
        let clean: String = t.trim().trim_start_matches('#').chars().filter(|c| c.is_ascii_hexdigit()).take(6).collect();
        self.hex = clean.to_ascii_uppercase();
        self.after_edit();
    }

    pub fn backspace(&mut self) {
        if std::mem::take(&mut self.fresh) {
            self.hex.clear();
        } else {
            self.hex.pop();
        }
        self.after_edit();
    }

    pub fn clear(&mut self) {
        self.hex.clear();
        self.after_edit();
    }

    fn after_edit(&mut self) {
        match parse_hex(&self.hex) {
            Some(c) => {
                let (h, s, v) = rgb_to_hsv(c);
                if s > 0.0 && v > 0.0 {
                    self.h = h;
                }
                self.s = s;
                self.v = v;
                self.bad = false;
            }
            None => self.bad = !self.hex.trim_start_matches('#').is_empty(),
        }
    }

    /// Enter: valid hex closes the picker, invalid hex turns the field red.
    pub fn enter(&mut self) -> PickKey {
        match parse_hex(&self.hex) {
            Some(c) => {
                self.set(c);
                PickKey::Apply
            }
            None => {
                self.bad = true;
                PickKey::Stay
            }
        }
    }

    pub fn draw(&self, pm: &mut PixmapMut, ui: f32, th: &Theme, font: Option<&Font>, recent: &[Rgb], eyedrop: bool) {
        let l = self.layout(ui, recent.len());
        gfx::shadow(pm, &l.panel, 14.0 * ui, ui);
        gfx::fill_rrect(pm, &l.panel, 14.0 * ui, col(th.panel, th.panel_alpha));
        gfx::stroke_rrect(pm, &l.panel, 14.0 * ui, col(th.border, th.border_alpha), 1.0 * ui);

        // Colour square: hue, then white from the left, then black from the bottom.
        let pure = hsv_to_rgb(self.h, 1.0, 1.0);
        gfx::fill_rrect(pm, &l.sv, 9.0 * ui, col(pure, 1.0));
        fill_gradient(pm, &l.sv, 9.0 * ui, (l.sv.x, 0.0), (l.sv.right(), 0.0), &[(0.0, col([255; 3], 1.0)), (1.0, col([255; 3], 0.0))]);
        fill_gradient(pm, &l.sv, 9.0 * ui, (0.0, l.sv.bottom()), (0.0, l.sv.y), &[(0.0, col([0; 3], 1.0)), (1.0, col([0; 3], 0.0))]);
        let kx = l.sv.x + self.s * l.sv.w;
        let ky = l.sv.y + (1.0 - self.v) * l.sv.h;
        knob(pm, kx, ky, ui, self.color());

        // Hue bar.
        let stops: Vec<(f32, tiny_skia::Color)> =
            (0..=6).map(|i| (i as f32 / 6.0, col(hsv_to_rgb(i as f32 * 60.0 % 360.0, 1.0, 1.0), 1.0))).collect();
        fill_gradient(pm, &l.hue, 7.0 * ui, (l.hue.x, 0.0), (l.hue.right(), 0.0), &stops);
        knob(pm, l.hue.x + self.h / 360.0 * l.hue.w, l.hue.y + l.hue.h / 2.0, ui, pure);

        // Preview, hex field, eyedropper.
        gfx::fill_rrect(pm, &l.preview, 8.0 * ui, col(self.color(), 1.0));
        gfx::stroke_rrect(pm, &l.preview, 8.0 * ui, col(th.border, 0.25), 1.0 * ui);
        let fb = if self.bad { th.danger } else { th.accent };
        gfx::fill_rrect(pm, &l.field, 8.0 * ui, col(th.field, 1.0));
        gfx::stroke_rrect(pm, &l.field, 8.0 * ui, col(fb, 1.0), 1.2 * ui);
        if let Some(f) = font {
            let px = 13.0 * ui;
            let ty = l.field.y + (l.field.h - f.ascent(px)) / 2.0 - 1.0 * ui;
            f.draw(pm, "#", l.field.x + 10.0 * ui, ty, px, th.mute, 1.0);
            let shown = self.hex.trim_start_matches('#');
            let tx = l.field.x + 22.0 * ui;
            if self.fresh && !shown.is_empty() {
                let sel = R::new(tx - 2.0 * ui, l.field.y + 6.0 * ui, f.width(shown, px) + 4.0 * ui, l.field.h - 12.0 * ui);
                gfx::fill_rrect(pm, &sel, 3.0 * ui, col(th.accent, 0.35));
            }
            f.draw(pm, shown, tx, ty, px, th.text, 1.0);
            let cx = tx + f.width(shown, px) + 1.0 * ui;
            gfx::fill_rect(pm, &R::new(cx, l.field.y + 7.0 * ui, 1.5 * ui, l.field.h - 14.0 * ui), col(th.text, 0.9));
        }
        let eye_bg = if eyedrop { th.accent } else { th.field };
        gfx::fill_rrect(pm, &l.eye, 8.0 * ui, col(eye_bg, 1.0));
        gfx::stroke_rrect(pm, &l.eye, 8.0 * ui, col(th.field_border, 1.0), 1.0 * ui);
        let ic = if eyedrop { [255; 3] } else { th.text };
        let (ex, ey) = l.eye.center();
        icons::draw(pm, Icon::Eyedropper, ex, ey, 16.0 * ui, col(ic, 1.0));

        for (r, c) in l.recent.iter().zip(recent.iter()) {
            gfx::fill_rrect(pm, r, 5.0 * ui, col(*c, 1.0));
            gfx::stroke_rrect(pm, r, 5.0 * ui, col(th.border, 0.25), 1.0 * ui);
        }

        if let Some(f) = font {
            let px = 11.0 * ui;
            f.draw(pm, "Enter to use  ·  Esc to close", l.panel.x + 12.0 * ui, l.use_btn.y + 7.0 * ui, px, th.mute, 1.0);
        }
        gfx::fill_rrect(pm, &l.use_btn, 7.0 * ui, col(th.accent, 1.0));
        if let Some(f) = font {
            let (cx, cy) = l.use_btn.center();
            f.draw_centered(pm, "Use", cx, cy, 12.0 * ui, [255; 3], 1.0);
        }
    }
}

fn knob(pm: &mut PixmapMut, x: f32, y: f32, ui: f32, c: Rgb) {
    gfx::fill_circle(pm, x, y, 9.0 * ui, col([0; 3], 0.35));
    gfx::fill_circle(pm, x, y, 8.0 * ui, col([255; 3], 1.0));
    gfx::fill_circle(pm, x, y, 6.0 * ui, col(c, 1.0));
}

fn fill_gradient(pm: &mut PixmapMut, r: &R, rad: f32, a: (f32, f32), b: (f32, f32), stops: &[(f32, tiny_skia::Color)]) {
    let Some(path) = gfx::rrect_path(r, rad) else { return };
    let stops: Vec<GradientStop> = stops.iter().map(|(p, c)| GradientStop::new(*p, *c)).collect();
    let Some(shader) = LinearGradient::new(Point::from_xy(a.0, a.1), Point::from_xy(b.0, b.1), stops, SpreadMode::Pad, Transform::identity())
    else {
        return;
    };
    let mut p = Paint::default();
    p.shader = shader;
    p.anti_alias = true;
    pm.fill_path(&path, &p, tiny_skia::FillRule::Winding, Transform::identity(), None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_field() {
        let mut p = Picker::new([0xA8, 0x55, 0xF7]);
        p.type_text("0ea5e9");
        assert_eq!(p.color(), [0x0E, 0xA5, 0xE9], "first typing replaces the old value");
        p.clear();
        p.type_text("0ea5e9");
        assert_eq!(p.color(), [0x0E, 0xA5, 0xE9]);
        p.clear();
        p.type_text("zz");
        assert!(p.hex.is_empty());
        p.type_text("12");
        assert!(p.bad);
        assert!(matches!(p.enter(), PickKey::Stay));
        p.paste("#F0A");
        assert_eq!(p.color(), [0xFF, 0x00, 0xAA]);
        assert!(matches!(p.enter(), PickKey::Apply));
    }
}
