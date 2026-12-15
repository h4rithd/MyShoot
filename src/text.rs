//! Text drawing with ab_glyph and a font that is already on the system.
//!
//! No font ships inside the app: macOS and Windows always have Arial or
//! Segoe UI, and Linux has DejaVu, Noto or Liberation. The font is loaded only
//! while a window needs it and dropped again when everything is closed.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;

use ab_glyph::{point, Font as _, FontVec, PxScale, ScaleFont};
use tiny_skia::PixmapMut;

use crate::gfx::Rgb;

pub struct Font {
    font: FontVec,
    /// Font units to pixels at 1 px of em size.
    em: f32,
    /// A second font for symbols the main one lacks (like ⌘ and ⇧), loaded on first need.
    fallback: OnceCell<Option<(FontVec, f32)>>,
    cache: RefCell<HashMap<(char, u32), Glyph>>,
}

#[cfg(target_os = "macos")]
const FALLBACK: &[&str] = &["/System/Library/Fonts/Menlo.ttc"];
#[cfg(windows)]
const FALLBACK: &[&str] = &["C:\\Windows\\Fonts\\seguisym.ttf"];
#[cfg(target_os = "linux")]
const FALLBACK: &[&str] = &["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"];

struct Glyph {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    advance: f32,
    cov: Vec<u8>,
}

#[cfg(target_os = "macos")]
const CANDIDATES: &[(&str, u32)] = &[
    ("/System/Library/Fonts/Supplemental/Arial.ttf", 0),
    ("/System/Library/Fonts/Helvetica.ttc", 0),
    ("/Library/Fonts/Arial.ttf", 0),
];

#[cfg(windows)]
const CANDIDATES: &[(&str, u32)] = &[
    ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
    ("C:\\Windows\\Fonts\\arial.ttf", 0),
    ("C:\\Windows\\Fonts\\tahoma.ttf", 0),
];

#[cfg(target_os = "linux")]
const CANDIDATES: &[(&str, u32)] = &[
    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
    ("/usr/share/fonts/TTF/DejaVuSans.ttf", 0),
    ("/usr/share/fonts/dejavu/DejaVuSans.ttf", 0),
    ("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf", 0),
    ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
    ("/usr/share/fonts/noto/NotoSans-Regular.ttf", 0),
    ("/usr/share/fonts/google-noto/NotoSans-Regular.ttf", 0),
    ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", 0),
    ("/usr/share/fonts/liberation/LiberationSans-Regular.ttf", 0),
    ("/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf", 0),
];

/// Font files bigger than this are skipped (a guard against odd files).
const MAX_FONT_BYTES: u64 = 40 * 1024 * 1024;

impl Font {
    pub fn load() -> Option<Font> {
        for (path, index) in CANDIDATES {
            if let Some(f) = Self::from_path(std::path::Path::new(path), *index) {
                return Some(f);
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(p) = linux_fc_match() {
            if let Some(f) = Self::from_path(&p, 0) {
                return Some(f);
            }
        }
        None
    }

    fn from_path(path: &std::path::Path, index: u32) -> Option<Font> {
        // Glyphs are read lazily, only the ones we draw.
        let (font, em) = Self::parse(path, index)?;
        Some(Font { font, em, fallback: OnceCell::new(), cache: RefCell::new(HashMap::new()) })
    }

    fn parse(path: &std::path::Path, index: u32) -> Option<(FontVec, f32)> {
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > MAX_FONT_BYTES {
            return None;
        }
        let font = FontVec::try_from_vec_and_index(std::fs::read(path).ok()?, index).ok()?;
        let em = font.height_unscaled() / font.units_per_em().unwrap_or(1000.0);
        Some((font, em))
    }

    /// The font that has this character, and its size factor.
    fn pick(&self, ch: char) -> (&FontVec, f32) {
        if self.font.glyph_id(ch).0 != 0 || ch.is_whitespace() {
            return (&self.font, self.em);
        }
        let fb = self.fallback.get_or_init(|| FALLBACK.iter().find_map(|p| Self::parse(std::path::Path::new(p), 0)));
        match fb {
            Some((f, em)) if f.glyph_id(ch).0 != 0 => (f, *em * 1.3),
            _ => (&self.font, self.em),
        }
    }

    fn scale(&self, px: f32) -> PxScale {
        PxScale::from(px * self.em)
    }

    fn with_glyph<R>(&self, ch: char, px: f32, f: impl FnOnce(&Glyph) -> R) -> R {
        let key = (ch, (px * 4.0).round() as u32);
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 1000 {
            cache.clear();
        }
        let g = cache.entry(key).or_insert_with(|| {
            let (font, em) = self.pick(ch);
            let scale = PxScale::from(px * em);
            let id = font.glyph_id(ch);
            let advance = font.as_scaled(scale).h_advance(id);
            let glyph = id.with_scale_and_position(scale, point(0.0, 0.0));
            match font.outline_glyph(glyph) {
                Some(o) => {
                    let b = o.px_bounds();
                    let (w, h) = (b.width().max(0.0) as u32, b.height().max(0.0) as u32);
                    let mut cov = vec![0u8; (w * h) as usize];
                    o.draw(|x, y, c| {
                        if x < w && y < h {
                            cov[(y * w + x) as usize] = (c.clamp(0.0, 1.0) * 255.0) as u8;
                        }
                    });
                    Glyph { x: b.min.x as i32, y: b.min.y as i32, w, h, advance, cov }
                }
                None => Glyph { x: 0, y: 0, w: 0, h: 0, advance, cov: Vec::new() },
            }
        });
        f(g)
    }

    pub fn ascent(&self, px: f32) -> f32 {
        self.font.as_scaled(self.scale(px)).ascent()
    }

    pub fn line_height(&self, px: f32) -> f32 {
        let s = self.font.as_scaled(self.scale(px));
        s.height() + s.line_gap()
    }

    pub fn width(&self, s: &str, px: f32) -> f32 {
        s.chars().map(|c| self.with_glyph(c, px, |g| g.advance)).sum()
    }

    /// Draws one line of text with its top-left corner at (x, y).
    pub fn draw(&self, pm: &mut PixmapMut, s: &str, x: f32, y: f32, px: f32, color: Rgb, alpha: f32) {
        let baseline = (y + self.ascent(px)).round() as i32;
        let mut pen = x;
        let w = pm.width() as i32;
        let h = pm.height() as i32;
        let stride = pm.width() as usize * 4;
        let data = pm.data_mut();
        // BGRA order, see gfx.rs.
        let src = [color[2] as f32, color[1] as f32, color[0] as f32];
        let a = alpha.clamp(0.0, 1.0);
        for ch in s.chars() {
            let adv = self.with_glyph(ch, px, |g| {
                let gx = pen.round() as i32 + g.x;
                let gy = baseline + g.y;
                for row in 0..g.h as i32 {
                    let py = gy + row;
                    if py < 0 || py >= h {
                        continue;
                    }
                    for col in 0..g.w as i32 {
                        let pxx = gx + col;
                        if pxx < 0 || pxx >= w {
                            continue;
                        }
                        let c = g.cov[(row * g.w as i32 + col) as usize] as f32 / 255.0 * a;
                        if c <= 0.0 {
                            continue;
                        }
                        let o = py as usize * stride + pxx as usize * 4;
                        for i in 0..3 {
                            data[o + i] = (src[i] * c + data[o + i] as f32 * (1.0 - c)).round() as u8;
                        }
                        data[o + 3] = ((255.0 * c) + data[o + 3] as f32 * (1.0 - c)).round() as u8;
                    }
                }
                g.advance
            });
            pen += adv;
        }
    }

    /// Draws text centred in a box.
    pub fn draw_centered(&self, pm: &mut PixmapMut, s: &str, cx: f32, cy: f32, px: f32, color: Rgb, alpha: f32) {
        let tw = self.width(s, px);
        let th = self.ascent(px);
        self.draw(pm, s, cx - tw / 2.0, cy - th / 2.0 - px * 0.06, px, color, alpha);
    }

    /// Cuts text with an ellipsis so it fits `max` pixels.
    pub fn ellipsize(&self, s: &str, px: f32, max: f32) -> String {
        if self.width(s, px) <= max {
            return s.to_string();
        }
        let mut out: String = s.to_string();
        while !out.is_empty() && self.width(&out, px) + self.width("...", px) > max {
            out.pop();
        }
        out.push_str("...");
        out
    }
}

#[cfg(target_os = "linux")]
fn linux_fc_match() -> Option<std::path::PathBuf> {
    let out = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "sans-serif:style=Regular"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let p = String::from_utf8(out.stdout).ok()?;
    let p = std::path::PathBuf::from(p.trim());
    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
    (p.is_absolute() && (ext == "ttf" || ext == "otf")).then_some(p)
}
