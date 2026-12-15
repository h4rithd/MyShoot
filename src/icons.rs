//! Toolbar and window icons, drawn as vector paths on a 24 by 24 grid.

use tiny_skia::{Color, FillRule, PathBuilder, PixmapMut, Stroke, Transform};

use crate::gfx::paint;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Move,
    Rect,
    FilledRect,
    Arrow,
    Pen,
    Marker,
    Text,
    Number,
    Pixelate,
    Undo,
    Pin,
    Save,
    Copy,
    Close,
    Eyedropper,
    Folder,
    Logo,
}

/// Draws `icon` centred on (cx, cy), `size` pixels wide.
pub fn draw(pm: &mut PixmapMut, icon: Icon, cx: f32, cy: f32, size: f32, color: Color) {
    let s = size / 24.0;
    let tf = Transform::from_row(s, 0.0, 0.0, s, cx - 12.0 * s, cy - 12.0 * s);
    let st = Stroke {
        width: 2.0,
        line_cap: tiny_skia::LineCap::Round,
        line_join: tiny_skia::LineJoin::Round,
        ..Default::default()
    };
    let p = paint(color);
    let mut stroke = |pb: PathBuilder, w: f32| {
        if let Some(path) = pb.finish() {
            let st = Stroke { width: w, ..st.clone() };
            pm.stroke_path(&path, &p, &st, tf, None);
        }
    };
    let mut fills: Vec<PathBuilder> = Vec::new();
    match icon {
        Icon::Move => {
            let mut pb = PathBuilder::new();
            line(&mut pb, 12.0, 3.0, 12.0, 21.0);
            line(&mut pb, 3.0, 12.0, 21.0, 12.0);
            poly(&mut pb, &[(9.0, 6.0), (12.0, 3.0), (15.0, 6.0)]);
            poly(&mut pb, &[(9.0, 18.0), (12.0, 21.0), (15.0, 18.0)]);
            poly(&mut pb, &[(6.0, 9.0), (3.0, 12.0), (6.0, 15.0)]);
            poly(&mut pb, &[(18.0, 9.0), (21.0, 12.0), (18.0, 15.0)]);
            stroke(pb, 2.0);
        }
        Icon::Rect => {
            let mut pb = PathBuilder::new();
            rect(&mut pb, 4.0, 5.0, 16.0, 14.0);
            stroke(pb, 2.0);
        }
        Icon::FilledRect => {
            let mut pb = PathBuilder::new();
            rect(&mut pb, 4.0, 5.0, 16.0, 14.0);
            fills.push(pb);
        }
        Icon::Arrow => {
            let mut pb = PathBuilder::new();
            line(&mut pb, 5.0, 19.0, 19.0, 5.0);
            poly(&mut pb, &[(10.0, 5.0), (19.0, 5.0), (19.0, 14.0)]);
            stroke(pb, 2.0);
        }
        Icon::Pen => {
            let mut pb = PathBuilder::new();
            pb.move_to(4.0, 20.0);
            pb.cubic_to(8.0, 19.0, 9.0, 14.0, 13.0, 11.0);
            pb.cubic_to(17.0, 8.0, 19.0, 7.0, 20.0, 4.0);
            stroke(pb, 2.0);
        }
        Icon::Marker => {
            let mut pb = PathBuilder::new();
            line(&mut pb, 5.0, 14.0, 19.0, 14.0);
            stroke(pb, 5.0);
        }
        Icon::Text => {
            let mut pb = PathBuilder::new();
            poly(&mut pb, &[(5.0, 7.0), (5.0, 4.0), (19.0, 4.0), (19.0, 7.0)]);
            line(&mut pb, 12.0, 4.0, 12.0, 20.0);
            line(&mut pb, 9.0, 20.0, 15.0, 20.0);
            stroke(pb, 2.0);
        }
        Icon::Number => {
            let mut pb = PathBuilder::new();
            circle(&mut pb, 12.0, 12.0, 9.0);
            poly(&mut pb, &[(10.5, 8.5), (12.5, 7.0), (12.5, 17.0)]);
            stroke(pb, 2.0);
        }
        Icon::Pixelate => {
            for (i, (x, y)) in [(4.0, 4.0), (10.0, 4.0), (16.0, 4.0), (4.0, 10.0), (10.0, 10.0), (16.0, 10.0), (4.0, 16.0), (10.0, 16.0), (16.0, 16.0)]
                .iter()
                .enumerate()
            {
                let mut pb = PathBuilder::new();
                rect(&mut pb, *x, *y, 4.6, 4.6);
                if let Some(path) = pb.finish() {
                    let mut c = color;
                    if i % 2 == 1 {
                        c.set_alpha(c.alpha() * 0.45);
                    }
                    pm.fill_path(&path, &paint(c), FillRule::Winding, tf, None);
                }
            }
        }
        Icon::Undo => {
            let mut pb = PathBuilder::new();
            poly(&mut pb, &[(9.0, 14.0), (4.0, 9.0), (9.0, 4.0)]);
            pb.move_to(4.0, 9.0);
            pb.line_to(14.0, 9.0);
            pb.cubic_to(17.5, 9.0, 20.0, 11.5, 20.0, 15.0);
            pb.cubic_to(20.0, 18.5, 17.5, 21.0, 14.0, 21.0);
            pb.line_to(11.0, 21.0);
            stroke(pb, 2.0);
        }
        Icon::Pin => {
            let mut pb = PathBuilder::new();
            line(&mut pb, 12.0, 16.0, 12.0, 22.0);
            pb.move_to(8.0, 3.0);
            pb.line_to(16.0, 3.0);
            pb.line_to(15.0, 9.0);
            pb.line_to(18.0, 13.0);
            pb.line_to(6.0, 13.0);
            pb.line_to(9.0, 9.0);
            pb.close();
            line(&mut pb, 5.0, 16.0, 19.0, 16.0);
            stroke(pb, 2.0);
        }
        Icon::Save => {
            let mut pb = PathBuilder::new();
            line(&mut pb, 12.0, 3.0, 12.0, 15.0);
            poly(&mut pb, &[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
            line(&mut pb, 4.0, 20.0, 20.0, 20.0);
            stroke(pb, 2.0);
        }
        Icon::Copy => {
            let mut pb = PathBuilder::new();
            rect(&mut pb, 8.0, 8.0, 12.0, 12.0);
            poly(&mut pb, &[(4.0, 16.0), (4.0, 4.0), (16.0, 4.0)]);
            stroke(pb, 2.0);
        }
        Icon::Close => {
            let mut pb = PathBuilder::new();
            line(&mut pb, 6.0, 6.0, 18.0, 18.0);
            line(&mut pb, 18.0, 6.0, 6.0, 18.0);
            stroke(pb, 2.0);
        }
        Icon::Eyedropper => {
            let mut pb = PathBuilder::new();
            poly(&mut pb, &[(17.0, 3.0), (21.0, 7.0), (18.0, 10.0), (14.0, 6.0)]);
            pb.close();
            poly(&mut pb, &[(14.0, 6.0), (4.0, 16.0), (4.0, 20.0), (8.0, 20.0), (18.0, 10.0)]);
            stroke(pb, 2.0);
        }
        Icon::Folder => {
            let mut pb = PathBuilder::new();
            poly(&mut pb, &[(3.0, 7.0), (3.0, 19.0), (21.0, 19.0), (21.0, 9.0), (11.0, 9.0), (9.0, 6.0), (3.0, 6.0), (3.0, 7.0)]);
            stroke(pb, 2.0);
        }
        Icon::Logo => {
            let mut pb = PathBuilder::new();
            poly(&mut pb, &[(4.0, 9.0), (4.0, 4.0), (9.0, 4.0)]);
            poly(&mut pb, &[(15.0, 4.0), (20.0, 4.0), (20.0, 9.0)]);
            poly(&mut pb, &[(20.0, 15.0), (20.0, 20.0), (15.0, 20.0)]);
            poly(&mut pb, &[(9.0, 20.0), (4.0, 20.0), (4.0, 15.0)]);
            stroke(pb, 2.4);
            let mut c = PathBuilder::new();
            circle(&mut c, 12.0, 12.0, 2.8);
            fills.push(c);
        }
    }
    for pb in fills {
        if let Some(path) = pb.finish() {
            pm.fill_path(&path, &p, FillRule::Winding, tf, None);
        }
    }
}

fn line(pb: &mut PathBuilder, x0: f32, y0: f32, x1: f32, y1: f32) {
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
}

fn poly(pb: &mut PathBuilder, pts: &[(f32, f32)]) {
    if let Some((x, y)) = pts.first() {
        pb.move_to(*x, *y);
        for (x, y) in &pts[1..] {
            pb.line_to(*x, *y);
        }
    }
}

fn rect(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32) {
    let r = 1.5;
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
}

fn circle(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32) {
    pb.push_circle(cx, cy, r);
}

/// Renders the tray / app logo as RGBA pixels (straight alpha) for the OS.
pub fn logo_rgba(size: u32, template: bool) -> Vec<u8> {
    let mut pm = tiny_skia::Pixmap::new(size, size).expect("icon size");
    {
        let mut m = pm.as_mut();
        let s = size as f32;
        if template {
            draw(&mut m, Icon::Logo, s / 2.0, s / 2.0, s * 1.05, Color::BLACK);
        } else {
            // Blue to purple rounded square with a white viewfinder, like the app icon.
            let r = crate::gfx::R::new(s * 0.04, s * 0.04, s * 0.92, s * 0.92);
            if let Some(path) = crate::gfx::rrect_path(&r, s * 0.22) {
                let grad = tiny_skia::LinearGradient::new(
                    tiny_skia::Point::from_xy(0.0, 0.0),
                    tiny_skia::Point::from_xy(s, s),
                    vec![
                        tiny_skia::GradientStop::new(0.0, crate::gfx::col([0x3F, 0x83, 0xFF], 1.0)),
                        tiny_skia::GradientStop::new(1.0, crate::gfx::col([0x7A, 0x3B, 0xE6], 1.0)),
                    ],
                    tiny_skia::SpreadMode::Pad,
                    Transform::identity(),
                );
                if let Some(shader) = grad {
                    let mut p = tiny_skia::Paint::default();
                    p.shader = shader;
                    p.anti_alias = true;
                    m.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
                }
            }
            draw(&mut m, Icon::Logo, s / 2.0, s / 2.0, s * 0.78, Color::WHITE);
        }
    }
    // BGRA premultiplied -> straight RGBA.
    let mut out = pm.data().to_vec();
    for px in out.chunks_exact_mut(4) {
        px.swap(0, 2);
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            for c in px.iter_mut().take(3) {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    out
}
