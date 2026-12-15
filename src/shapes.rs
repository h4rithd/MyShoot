//! Annotations. Each one is a few numbers (a vector shape), not a bitmap
//! layer, so a capture with twenty arrows costs almost nothing.

use tiny_skia::{FillRule, PathBuilder, PixmapMut, Stroke, Transform};

use crate::gfx::{col, is_light, paint, pixelate, Rgb, R};
use crate::text::Font;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Move,
    Rect,
    FilledRect,
    Arrow,
    Pen,
    Marker,
    Text,
    Number,
    Pixelate,
}

#[derive(Clone, Debug)]
pub struct Shape {
    pub tool: Tool,
    pub color: Rgb,
    /// Line width in window pixels.
    pub width: f32,
    pub pts: Vec<(f32, f32)>,
    pub text: String,
    pub number: u32,
}

impl Shape {
    pub fn new(tool: Tool, color: Rgb, width: f32, at: (f32, f32)) -> Self {
        Shape { tool, color, width, pts: vec![at, at], text: String::new(), number: 0 }
    }

    pub fn start(&self) -> (f32, f32) {
        self.pts[0]
    }

    pub fn end(&self) -> (f32, f32) {
        *self.pts.last().unwrap_or(&self.pts[0])
    }

    /// Whether the shape is big enough to keep after the mouse is released.
    pub fn is_meaningful(&self) -> bool {
        let (a, b) = (self.start(), self.end());
        match self.tool {
            Tool::Pen | Tool::Marker => self.pts.len() > 2,
            Tool::Text => !self.text.trim().is_empty(),
            Tool::Number => true,
            Tool::Move => false,
            _ => (a.0 - b.0).abs() + (a.1 - b.1).abs() > 3.0,
        }
    }

    pub fn text_size(&self) -> f32 {
        8.0 + self.width * 4.0
    }

    pub fn number_radius(&self) -> f32 {
        4.0 + self.width * 3.0
    }
}

/// Draws one shape. `tf` maps window coordinates to the target buffer, and
/// `k` is that transform's scale (used for pixelate block size and text).
pub fn draw(pm: &mut PixmapMut, s: &Shape, tf: Transform, k: f32, font: Option<&Font>) {
    let c = col(s.color, 1.0);
    let st = Stroke {
        width: s.width,
        line_cap: tiny_skia::LineCap::Round,
        line_join: tiny_skia::LineJoin::Round,
        ..Default::default()
    };
    let (a, b) = (s.start(), s.end());
    match s.tool {
        Tool::Rect | Tool::FilledRect => {
            let r = R::from_points(a, b);
            if let Some(path) = crate::gfx::rrect_path(&r, (s.width * 0.6).min(6.0)) {
                if s.tool == Tool::Rect {
                    pm.stroke_path(&path, &paint(c), &st, tf, None);
                } else {
                    pm.fill_path(&path, &paint(c), FillRule::Winding, tf, None);
                }
            }
        }
        Tool::Arrow => {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1.0 {
                return;
            }
            let ang = dy.atan2(dx);
            let head = (s.width * 4.0).max(12.0).min(len * 0.9);
            let spread = 0.42f32;
            let back = (b.0 - ang.cos() * head * 0.6, b.1 - ang.sin() * head * 0.6);
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1);
            pb.line_to(back.0, back.1);
            if let Some(path) = pb.finish() {
                pm.stroke_path(&path, &paint(c), &st, tf, None);
            }
            let mut hb = PathBuilder::new();
            hb.move_to(b.0, b.1);
            hb.line_to(b.0 - head * (ang - spread).cos(), b.1 - head * (ang - spread).sin());
            hb.line_to(b.0 - head * (ang + spread).cos(), b.1 - head * (ang + spread).sin());
            hb.close();
            if let Some(path) = hb.finish() {
                let st2 = Stroke { width: (s.width * 0.5).max(1.0), ..st.clone() };
                pm.fill_path(&path, &paint(c), FillRule::Winding, tf, None);
                pm.stroke_path(&path, &paint(c), &st2, tf, None);
            }
        }
        Tool::Pen | Tool::Marker => {
            if s.pts.len() < 2 {
                return;
            }
            let mut pb = PathBuilder::new();
            pb.move_to(s.pts[0].0, s.pts[0].1);
            // Smooth the line through the midpoints of the recorded points.
            for w in s.pts.windows(2).skip(1) {
                let (p0, p1) = (w[0], w[1]);
                pb.quad_to(p0.0, p0.1, (p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0);
            }
            let last = s.end();
            pb.line_to(last.0, last.1);
            if let Some(path) = pb.finish() {
                if s.tool == Tool::Marker {
                    let st2 = Stroke { width: s.width * 4.0, line_cap: tiny_skia::LineCap::Butt, ..st.clone() };
                    let mut p = paint(col(s.color, 0.38));
                    p.blend_mode = tiny_skia::BlendMode::Multiply;
                    pm.stroke_path(&path, &p, &st2, tf, None);
                } else {
                    pm.stroke_path(&path, &paint(c), &st, tf, None);
                }
            }
        }
        Tool::Pixelate => {
            let r = R::from_points(a, b);
            let p0 = tf.map_point_xy(r.x, r.y);
            let p1 = tf.map_point_xy(r.right(), r.bottom());
            let dev = R::from_points(p0, p1);
            let block = ((10.0 + s.width * 2.0) * k).round().max(6.0) as u32;
            pixelate(pm, &dev, block);
        }
        Tool::Text => {
            if let Some(font) = font {
                let size = s.text_size() * k;
                let p = tf.map_point_xy(a.0, a.1);
                let lh = font.line_height(size);
                for (i, line) in s.text.split('\n').enumerate() {
                    font.draw(pm, line, p.0, p.1 + i as f32 * lh, size, s.color, 1.0);
                }
            }
        }
        Tool::Number => {
            let r = s.number_radius();
            if let Some(path) = PathBuilder::from_circle(a.0, a.1, r) {
                pm.fill_path(&path, &paint(c), FillRule::Winding, tf, None);
            }
            if let Some(font) = font {
                let p = tf.map_point_xy(a.0, a.1);
                let fg = if is_light(s.color) { [0x11, 0x11, 0x11] } else { [0xFF, 0xFF, 0xFF] };
                font.draw_centered(pm, &s.number.to_string(), p.0, p.1, r * 1.15 * k, fg, 1.0);
            }
        }
        Tool::Move => {}
    }
}

/// Helper so the pixel map trait is visible to callers that map points.
pub trait MapPoint {
    fn map_point_xy(&self, x: f32, y: f32) -> (f32, f32);
}

impl MapPoint for Transform {
    fn map_point_xy(&self, x: f32, y: f32) -> (f32, f32) {
        let mut p = [tiny_skia::Point::from_xy(x, y)];
        self.map_points(&mut p);
        (p[0].x, p[0].y)
    }
}
