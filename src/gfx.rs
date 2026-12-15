//! Small drawing helpers on top of tiny-skia.
//!
//! Every pixel buffer in MyShoot is stored in BGRA byte order, because that is
//! the layout softbuffer hands us (0x00RRGGBB as little endian u32). tiny-skia
//! thinks it is drawing RGBA, so every colour we give it has red and blue
//! swapped. Use `col` for all colours and nothing ever looks wrong. Images are
//! converted to real RGBA only when they leave the app (PNG, clipboard).

use tiny_skia::{
    Color, FillRule, Paint, Path, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Rect, Stroke,
    Transform,
};

/// An RGB colour as the user sees it.
pub type Rgb = [u8; 3];

/// A rectangle in floating point pixels.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn from_points(a: (f32, f32), b: (f32, f32)) -> Self {
        let x = a.0.min(b.0);
        let y = a.1.min(b.1);
        Self::new(x, y, (a.0 - b.0).abs(), (a.1 - b.1).abs())
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.1 >= self.y && p.0 < self.right() && p.1 < self.bottom()
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn inset(&self, d: f32) -> R {
        R::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    pub fn intersect(&self, o: &R) -> Option<R> {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        if r > x && b > y {
            Some(R::new(x, y, r - x, b - y))
        } else {
            None
        }
    }
    pub fn round(&self) -> R {
        let x = self.x.round();
        let y = self.y.round();
        R::new(x, y, (self.right().round() - x).max(0.0), (self.bottom().round() - y).max(0.0))
    }
    pub fn sk(&self) -> Option<Rect> {
        Rect::from_xywh(self.x, self.y, self.w.max(0.01), self.h.max(0.01))
    }
}

/// Colour for tiny-skia from an RGB value and opacity (red and blue swapped, see top).
pub fn col(c: Rgb, a: f32) -> Color {
    Color::from_rgba8(c[2], c[1], c[0], (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

pub fn hex(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

pub fn rgb_to_hex(c: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// Parses `A855F7`, `#a855f7` or the short `F0A`.
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let t = s.trim().trim_start_matches('#');
    let full: String = match t.len() {
        3 => t.chars().flat_map(|c| [c, c]).collect(),
        6 => t.to_string(),
        _ => return None,
    };
    if !full.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(&full, 16).ok()?;
    Some(hex(v))
}

pub fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

pub fn rrect_path(r: &R, rad: f32) -> Option<Path> {
    let rad = rad.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    if rad <= 0.01 {
        return Some(PathBuilder::from_rect(r.sk()?));
    }
    let mut pb = PathBuilder::new();
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    // 0.5523 makes a quarter circle out of a cubic curve.
    let k = rad * 0.4477;
    pb.move_to(x + rad, y);
    pb.line_to(x + w - rad, y);
    pb.cubic_to(x + w - k, y, x + w, y + k, x + w, y + rad);
    pb.line_to(x + w, y + h - rad);
    pb.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - rad, y + h);
    pb.line_to(x + rad, y + h);
    pb.cubic_to(x + k, y + h, x, y + h - k, x, y + h - rad);
    pb.line_to(x, y + rad);
    pb.cubic_to(x, y + k, x + k, y, x + rad, y);
    pb.close();
    pb.finish()
}

pub fn circle_path(cx: f32, cy: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, r.max(0.1))
}

pub fn fill_path(pm: &mut PixmapMut, p: &Path, c: Color) {
    pm.fill_path(p, &paint(c), FillRule::Winding, Transform::identity(), None);
}

pub fn stroke_path(pm: &mut PixmapMut, p: &Path, c: Color, w: f32) {
    let st = Stroke { width: w, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
    pm.stroke_path(p, &paint(c), &st, Transform::identity(), None);
}

pub fn fill_rrect(pm: &mut PixmapMut, r: &R, rad: f32, c: Color) {
    if let Some(p) = rrect_path(r, rad) {
        fill_path(pm, &p, c);
    }
}

pub fn stroke_rrect(pm: &mut PixmapMut, r: &R, rad: f32, c: Color, w: f32) {
    if let Some(p) = rrect_path(r, rad) {
        stroke_path(pm, &p, c, w);
    }
}

pub fn fill_rect(pm: &mut PixmapMut, r: &R, c: Color) {
    if let Some(rr) = r.sk() {
        pm.fill_rect(rr, &paint(c), Transform::identity(), None);
    }
}

pub fn fill_circle(pm: &mut PixmapMut, cx: f32, cy: f32, r: f32, c: Color) {
    if let Some(p) = circle_path(cx, cy, r) {
        fill_path(pm, &p, c);
    }
}

/// A soft drop shadow for floating panels, drawn as a few stacked rounded rects.
pub fn shadow(pm: &mut PixmapMut, r: &R, rad: f32, s: f32) {
    for i in 1..=4 {
        let d = i as f32 * 3.0 * s;
        let rr = R::new(r.x - d * 0.5, r.y - d * 0.2, r.w + d, r.h + d * 1.1);
        fill_rrect(pm, &rr, rad + d, col([0, 0, 0], 0.07));
    }
}

/// Copies opaque pixels from `src` into `dst` at (dx, dy) without blending.
/// Both buffers have the same byte layout, so this is a straight row copy.
pub fn blit(dst: &mut PixmapMut, src: &Pixmap, sx: u32, sy: u32, w: u32, h: u32, dx: u32, dy: u32) {
    let dw = dst.width();
    let dh = dst.height();
    let w = w.min(src.width().saturating_sub(sx)).min(dw.saturating_sub(dx));
    let h = h.min(src.height().saturating_sub(sy)).min(dh.saturating_sub(dy));
    if w == 0 || h == 0 {
        return;
    }
    let sstride = src.width() as usize * 4;
    let dstride = dw as usize * 4;
    let s = src.data();
    let d = dst.data_mut();
    for row in 0..h as usize {
        let so = (sy as usize + row) * sstride + sx as usize * 4;
        let doff = (dy as usize + row) * dstride + dx as usize * 4;
        d[doff..doff + w as usize * 4].copy_from_slice(&s[so..so + w as usize * 4]);
    }
}

/// Draws `src` scaled into the rectangle `to` (used when a screen image and
/// its window differ in size, and for thumbnails).
pub fn draw_scaled(dst: &mut PixmapMut, src: &Pixmap, to: &R) {
    if src.width() == 0 || src.height() == 0 {
        return;
    }
    let sx = to.w / src.width() as f32;
    let sy = to.h / src.height() as f32;
    let pp = PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
    dst.draw_pixmap(0, 0, src.as_ref(), &pp, Transform::from_row(sx, 0.0, 0.0, sy, to.x, to.y), None);
}

/// Replaces the area with big blocks of its average colour. The original
/// pixels are overwritten, so hidden text cannot be read back from the file.
pub fn pixelate(pm: &mut PixmapMut, area: &R, block: u32) {
    let w = pm.width() as i64;
    let h = pm.height() as i64;
    let x0 = (area.x.floor() as i64).clamp(0, w);
    let y0 = (area.y.floor() as i64).clamp(0, h);
    let x1 = (area.right().ceil() as i64).clamp(0, w);
    let y1 = (area.bottom().ceil() as i64).clamp(0, h);
    let b = block.max(2) as i64;
    let stride = w as usize * 4;
    let data = pm.data_mut();
    let mut by = y0;
    while by < y1 {
        let ey = (by + b).min(y1);
        let mut bx = x0;
        while bx < x1 {
            let ex = (bx + b).min(x1);
            let mut sum = [0u64; 4];
            let mut n = 0u64;
            for y in by..ey {
                let row = y as usize * stride;
                for x in bx..ex {
                    let o = row + x as usize * 4;
                    for c in 0..4 {
                        sum[c] += data[o + c] as u64;
                    }
                    n += 1;
                }
            }
            if n > 0 {
                let avg = [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, (sum[3] / n) as u8];
                for y in by..ey {
                    let row = y as usize * stride;
                    for x in bx..ex {
                        let o = row + x as usize * 4;
                        data[o..o + 4].copy_from_slice(&avg);
                    }
                }
            }
            bx = ex;
        }
        by = ey;
    }
}

/// Reads the colour of one pixel as the user sees it (RGB).
pub fn pixel_at(pm: &Pixmap, x: i64, y: i64) -> Option<Rgb> {
    if x < 0 || y < 0 || x >= pm.width() as i64 || y >= pm.height() as i64 {
        return None;
    }
    let o = (y as usize * pm.width() as usize + x as usize) * 4;
    let d = pm.data();
    Some([d[o + 2], d[o + 1], d[o]])
}

/// Copies a region of a BGRA pixmap out as straight RGBA bytes.
pub fn to_rgba(pm: &Pixmap) -> Vec<u8> {
    let mut out = pm.data().to_vec();
    for px in out.chunks_exact_mut(4) {
        px.swap(0, 2);
        px[3] = 255;
    }
    out
}

/// Builds a BGRA pixmap from straight RGBA (or RGB) bytes.
pub fn from_rgba(data: &[u8], w: u32, h: u32, channels: usize) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    let n = w as usize * h as usize;
    if data.len() < n * channels || !(channels == 3 || channels == 4) {
        return None;
    }
    let out = pm.data_mut();
    for i in 0..n {
        let s = &data[i * channels..i * channels + channels];
        let o = i * 4;
        let a = if channels == 4 { s[3] as u32 } else { 255 };
        // Premultiply so tiny-skia blends it correctly.
        out[o] = (s[2] as u32 * a / 255) as u8;
        out[o + 1] = (s[1] as u32 * a / 255) as u8;
        out[o + 2] = (s[0] as u32 * a / 255) as u8;
        out[o + 3] = a as u8;
    }
    Some(pm)
}

/// Crops a region out of a pixmap (clamped to its bounds).
pub fn crop(src: &Pixmap, x: u32, y: u32, w: u32, h: u32) -> Option<Pixmap> {
    let x = x.min(src.width());
    let y = y.min(src.height());
    let w = w.min(src.width() - x);
    let h = h.min(src.height() - y);
    let mut out = Pixmap::new(w.max(1), h.max(1))?;
    {
        let mut m = out.as_mut();
        blit(&mut m, src, x, y, w, h, 0, 0);
    }
    Some(out)
}

/// HSV (h in 0..360, s and v in 0..1) to RGB.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Rgb {
    let f = |n: f32| {
        let k = (n + h / 60.0) % 6.0;
        let x = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
        (x * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}

pub fn rgb_to_hsv(c: Rgb) -> (f32, f32, f32) {
    let r = c[0] as f32 / 255.0;
    let g = c[1] as f32 / 255.0;
    let b = c[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let mut h = 0.0;
    if d > 0.0 {
        h = if max == r {
            ((g - b) / d) % 6.0
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        } * 60.0;
        if h < 0.0 {
            h += 360.0;
        }
    }
    (h, if max > 0.0 { d / max } else { 0.0 }, max)
}

/// True when dark text reads better than white text on this colour.
pub fn is_light(c: Rgb) -> bool {
    (c[0] as u32 * 299 + c[1] as u32 * 587 + c[2] as u32 * 114) / 1000 > 160
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#A855F7"), Some([0xa8, 0x55, 0xf7]));
        assert_eq!(parse_hex("f0a"), Some([0xff, 0x00, 0xaa]));
        assert_eq!(parse_hex("zz"), None);
        assert_eq!(parse_hex("12345"), None);
        assert_eq!(rgb_to_hex([0x0e, 0xa5, 0xe9]), "0EA5E9");
    }

    #[test]
    fn hsv_round_trip() {
        for c in [[255, 59, 71], [14, 165, 233], [0, 0, 0], [255, 255, 255], [47, 191, 113]] {
            let (h, s, v) = rgb_to_hsv(c);
            let back = hsv_to_rgb(h, s, v);
            for i in 0..3 {
                assert!((back[i] as i32 - c[i] as i32).abs() <= 1, "{c:?} -> {back:?}");
            }
        }
    }

    #[test]
    fn pixelate_destroys_detail() {
        let mut pm = Pixmap::new(32, 32).unwrap();
        for (i, px) in pm.data_mut().chunks_exact_mut(4).enumerate() {
            let v = if i % 2 == 0 { 255 } else { 0 };
            px.copy_from_slice(&[v, v, v, 255]);
        }
        pixelate(&mut pm.as_mut(), &R::new(0.0, 0.0, 32.0, 32.0), 16);
        let first = &pm.data()[0..4].to_vec();
        for y in 0..16 {
            for x in 0..16 {
                let o = (y * 32 + x) * 4;
                assert_eq!(&pm.data()[o..o + 4], &first[..]);
            }
        }
    }
}
