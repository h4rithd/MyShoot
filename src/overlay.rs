//! The capture overlay: a frozen copy of the screen, dimmed, where you drag a
//! selection, draw on it and finish with Enter (copy), save or pin.

use std::time::{Duration, Instant};

use tiny_skia::{Pixmap, PixmapMut, Transform};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::CursorIcon;

use crate::canvas::Canvas;
use crate::capture::WinRect;
use crate::gfx::{self, col, is_light, pixel_at, rgb_to_hex, Rgb, R};
use crate::icons::{self, Icon};
use crate::picker::{PickHit, PickKey, Picker};
use crate::shapes::{self, Shape, Tool};
use crate::text::Font;
use crate::theme::{Theme, PRESETS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finish {
    Copy,
    Save,
    Pin,
}

#[derive(Debug, PartialEq)]
pub enum Act {
    None,
    Redraw,
    Cancel,
    Finish(Finish),
    CopyText(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Tool(Tool),
    Swatch(usize),
    Custom,
    Undo,
    Pin,
    Save,
    Copy,
}

#[derive(Clone, Copy, Debug)]
enum Drag {
    None,
    Select { start: (f32, f32) },
    Move { last: (f32, f32) },
    Resize { handle: usize, orig: R },
    Draw,
    PickerSv,
    PickerHue,
}

const TOOLS: [(Tool, Icon, &str); 9] = [
    (Tool::Move, Icon::Move, "Move or resize selection (M)"),
    (Tool::Rect, Icon::Rect, "Rectangle (R)"),
    (Tool::FilledRect, Icon::FilledRect, "Filled box (F)"),
    (Tool::Arrow, Icon::Arrow, "Arrow (A)"),
    (Tool::Pen, Icon::Pen, "Pen (P)"),
    (Tool::Marker, Icon::Marker, "Highlighter (H)"),
    (Tool::Text, Icon::Text, "Text (T)"),
    (Tool::Number, Icon::Number, "Step number (N)"),
    (Tool::Pixelate, Icon::Pixelate, "Pixelate to hide (B)"),
];

macro_rules! draw_state {
    ($s:ident) => {
        DrawState {
            sel: $s.sel.map(|r| r.round()),
            hover_win: $s.hover_win,
            shapes: &$s.shapes,
            cur: $s.cur.as_ref(),
            editing: $s.editing.as_ref(),
            toolbar: $s.toolbar(),
            tool: $s.tool,
            color: $s.color,
            custom: $s.custom,
            hover: $s.hover,
            mouse: $s.mouse,
            magnifier: $s.magnifier && ($s.sel.is_none() || matches!($s.drag, Drag::Select { .. }) || $s.eyedrop),
            window_mode: $s.window_mode,
            picker: $s.picker.as_ref(),
            recent: &$s.recent,
            eyedrop: $s.eyedrop,
            flash: $s.flash.as_ref().map(|(m, _)| m.as_str()),
        }
    };
}

pub struct Overlay {
    pub canvas: Canvas,
    shot: Pixmap,
    /// Window pixels per screen-image pixel (1.0 unless the OS scaled the window).
    k: f32,
    windows: Vec<R>,
    hover_win: Option<R>,
    sel: Option<R>,
    drag: Drag,
    mouse: (f32, f32),
    mods: ModifiersState,
    tool: Tool,
    pub color: Rgb,
    width: f32,
    pub custom: Rgb,
    pub recent: Vec<Rgb>,
    shapes: Vec<Shape>,
    redo: Vec<Shape>,
    cur: Option<Shape>,
    editing: Option<Shape>,
    picker: Option<Picker>,
    eyedrop: bool,
    flash: Option<(String, Instant)>,
    hover: Option<Hit>,
    magnifier: bool,
    window_mode: bool,
    pub theme: Theme,
    cursor: CursorIcon,
    last_click: Option<(Instant, (f32, f32))>,
    pub shown: bool,
    /// The monitor's top-left corner in desktop pixels (for the toast position).
    pub origin: (i32, i32),
}

pub struct Init {
    pub color: Rgb,
    pub width: f32,
    pub custom: Rgb,
    pub recent: Vec<Rgb>,
    pub magnifier: bool,
    pub window_mode: bool,
    pub theme: Theme,
    pub origin: (i32, i32),
}

impl Overlay {
    pub fn new(canvas: Canvas, shot: Pixmap, windows: Vec<WinRect>, init: Init) -> Overlay {
        let k = if shot.width() > 0 { canvas.w as f32 / shot.width() as f32 } else { 1.0 };
        let wk = if (k - 1.0).abs() < 0.001 { 1.0 } else { k };
        let windows = windows
            .into_iter()
            .map(|r| R::new(r.x as f32 * wk, r.y as f32 * wk, r.w as f32 * wk, r.h as f32 * wk))
            .filter_map(|r| r.intersect(&R::new(0.0, 0.0, canvas.w as f32, canvas.h as f32)))
            .collect();
        let ui = canvas.scale();
        Overlay {
            canvas,
            shot,
            k: wk,
            windows,
            hover_win: None,
            sel: None,
            drag: Drag::None,
            mouse: (-1000.0, -1000.0),
            mods: ModifiersState::empty(),
            tool: Tool::Rect,
            color: init.color,
            width: init.width * ui,
            custom: init.custom,
            recent: init.recent,
            shapes: Vec::new(),
            redo: Vec::new(),
            cur: None,
            editing: None,
            picker: None,
            eyedrop: false,
            flash: None,
            hover: None,
            magnifier: init.magnifier,
            window_mode: init.window_mode,
            theme: init.theme,
            cursor: CursorIcon::Crosshair,
            last_click: None,
            shown: false,
            origin: init.origin,
        }
    }

    fn ui(&self) -> f32 {
        self.canvas.scale()
    }

    fn bounds(&self) -> R {
        R::new(0.0, 0.0, self.canvas.w as f32, self.canvas.h as f32)
    }

    pub fn has_selection(&self) -> bool {
        self.sel.is_some()
    }

    pub fn selection(&self) -> Option<R> {
        self.sel
    }

    /// Test hooks (used by `--selftest`, which cannot fake key presses).
    pub fn test_tool(&mut self, t: Tool) {
        self.set_tool(t);
    }

    pub fn test_type(&mut self, text: &str) {
        if let Some(s) = &mut self.editing {
            s.text.push_str(text);
        }
        self.commit_text();
    }

    pub fn shape_count(&self) -> usize {
        self.shapes.len()
    }

    /// When the flash message should disappear (for the event loop timer).
    pub fn deadline(&self) -> Option<Instant> {
        self.flash.as_ref().map(|(_, t)| *t)
    }

    pub fn tick(&mut self, now: Instant) -> Act {
        if let Some((_, t)) = &self.flash {
            if now >= *t {
                self.flash = None;
                return Act::Redraw;
            }
        }
        Act::None
    }

    pub fn flash(&mut self, msg: impl Into<String>) {
        self.flash = Some((msg.into(), Instant::now() + Duration::from_millis(1300)));
    }

    // ----- toolbar -----

    fn toolbar(&self) -> Option<(R, Vec<(Hit, R)>)> {
        let sel = self.sel?;
        if matches!(self.drag, Drag::Select { .. }) {
            return None;
        }
        let ui = self.ui();
        let (btn, sw, cu, sep, pad, gap, h) = (32.0, 26.0, 30.0, 9.0, 5.0, 2.0, 42.0);
        let mut items: Vec<(Option<Hit>, f32)> = Vec::new();
        items.push((Some(Hit::Tool(Tool::Move)), btn));
        items.push((None, sep));
        for (t, _, _) in TOOLS.iter().skip(1) {
            items.push((Some(Hit::Tool(*t)), btn));
        }
        items.push((None, sep));
        for i in 0..PRESETS.len() {
            items.push((Some(Hit::Swatch(i)), sw));
        }
        items.push((Some(Hit::Custom), cu));
        items.push((None, sep));
        items.push((Some(Hit::Undo), btn));
        items.push((None, sep));
        items.push((Some(Hit::Pin), btn));
        items.push((Some(Hit::Save), btn));
        items.push((Some(Hit::Copy), btn));
        let total: f32 = items.iter().map(|(_, w)| w + gap).sum::<f32>() - gap + 2.0 * pad;
        let (bw, bh) = (total * ui, h * ui);
        let b = self.bounds();
        let margin = 10.0 * ui;
        let mut x = (sel.right() - bw).min(b.w - bw - 8.0 * ui).max(8.0 * ui);
        if bw > b.w - 16.0 * ui {
            x = ((b.w - bw) / 2.0).max(0.0);
        }
        let y = if sel.bottom() + margin + bh <= b.h - 8.0 * ui {
            sel.bottom() + margin
        } else if sel.y - margin - bh >= 8.0 * ui {
            sel.y - margin - bh
        } else {
            (sel.bottom() - bh - margin).max(8.0 * ui)
        };
        let bar = R::new(x, y, bw, bh);
        let mut cx = x + pad * ui;
        let mut out = Vec::new();
        for (hit, w) in items {
            if let Some(hit) = hit {
                let hh = if matches!(hit, Hit::Swatch(_) | Hit::Custom) { w } else { btn };
                out.push((hit, R::new(cx, y + (bh - hh * ui) / 2.0, w * ui, hh * ui)));
            }
            cx += (w + gap) * ui;
        }
        Some((bar, out))
    }

    fn toolbar_hit(&self, p: (f32, f32)) -> Option<Hit> {
        let (_, items) = self.toolbar()?;
        items.iter().find(|(_, r)| r.contains(p)).map(|(h, _)| *h)
    }

    fn in_toolbar(&self, p: (f32, f32)) -> bool {
        self.toolbar().map(|(r, _)| r.contains(p)).unwrap_or(false)
    }

    fn open_picker(&mut self) {
        let ui = self.ui();
        let mut p = Picker::new(self.custom);
        let ph = Picker::height(ui, self.recent.len());
        let pw = crate::picker::W * ui;
        let b = self.bounds();
        let (bar, items) = match self.toolbar() {
            Some(t) => t,
            None => (R::new(b.w / 2.0, b.h / 2.0, 0.0, 0.0), Vec::new()),
        };
        let anchor = items.iter().find(|(h, _)| *h == Hit::Custom).map(|(_, r)| *r).unwrap_or(bar);
        let x = (anchor.center().0 - pw / 2.0).clamp(8.0 * ui, (b.w - pw - 8.0 * ui).max(8.0 * ui));
        let below = bar.bottom() + 8.0 * ui;
        let above = bar.y - 8.0 * ui - ph;
        let sel_mid = self.sel.map(|s| s.center().1).unwrap_or(b.h / 2.0);
        let y = if bar.y < sel_mid && below + ph <= b.h { below } else if above >= 0.0 { above } else { below.min(b.h - ph).max(0.0) };
        p.origin = (x, y);
        self.picker = Some(p);
        self.color = self.custom;
        self.eyedrop = false;
    }

    fn close_picker(&mut self, keep: bool) {
        if let Some(p) = self.picker.take() {
            if keep && p.hex_valid() {
                let c = p.color();
                self.custom = c;
                self.color = c;
                self.recent.retain(|x| *x != c);
                self.recent.insert(0, c);
                self.recent.truncate(8);
            }
        }
    }

    // ----- shapes -----

    fn commit_text(&mut self) {
        if let Some(s) = self.editing.take() {
            if s.is_meaningful() {
                self.shapes.push(s);
                self.redo.clear();
            }
        }
    }

    fn undo(&mut self) {
        if self.editing.take().is_some() {
            return;
        }
        if let Some(s) = self.shapes.pop() {
            self.redo.push(s);
        }
    }

    fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.shapes.push(s);
        }
    }

    fn next_number(&self) -> u32 {
        self.shapes.iter().filter(|s| s.tool == Tool::Number).count() as u32 + 1
    }

    fn set_tool(&mut self, t: Tool) {
        self.commit_text();
        self.tool = t;
    }

    fn handles(&self) -> Vec<(f32, f32)> {
        let Some(s) = self.sel else { return Vec::new() };
        let (x0, x1, xm) = (s.x, s.right(), s.x + s.w / 2.0);
        let (y0, y1, ym) = (s.y, s.bottom(), s.y + s.h / 2.0);
        vec![(x0, y0), (xm, y0), (x1, y0), (x1, ym), (x1, y1), (xm, y1), (x0, y1), (x0, ym)]
    }

    fn handle_at(&self, p: (f32, f32)) -> Option<usize> {
        let r = 9.0 * self.ui();
        self.handles().iter().position(|h| (h.0 - p.0).abs() <= r && (h.1 - p.1).abs() <= r)
    }

    fn clamp_sel(&mut self) {
        if let Some(s) = self.sel {
            self.sel = s.intersect(&self.bounds()).map(|r| r.round());
        }
    }

    // ----- input -----

    pub fn modifiers(&mut self, m: ModifiersState) {
        self.mods = m;
    }

    fn cmd(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.mods.super_key()
        } else {
            self.mods.control_key()
        }
    }

    pub fn mouse_move(&mut self, p: (f32, f32)) -> Act {
        self.mouse = p;
        let ui = self.ui();
        let n = self.recent.len();
        match self.drag {
            Drag::Select { start } => {
                if (p.0 - start.0).abs() > 4.0 * ui || (p.1 - start.1).abs() > 4.0 * ui || self.sel.is_some() {
                    self.sel = R::from_points(start, p).intersect(&self.bounds()).or(Some(R::new(p.0, p.1, 1.0, 1.0)));
                    self.hover_win = None;
                }
            }
            Drag::Move { last } => {
                if let Some(s) = self.sel {
                    let b = self.bounds();
                    let nx = (s.x + p.0 - last.0).clamp(0.0, (b.w - s.w).max(0.0));
                    let ny = (s.y + p.1 - last.1).clamp(0.0, (b.h - s.h).max(0.0));
                    self.sel = Some(R::new(nx, ny, s.w, s.h));
                }
                self.drag = Drag::Move { last: p };
            }
            Drag::Resize { handle, orig } => {
                let (mut x0, mut y0, mut x1, mut y1) = (orig.x, orig.y, orig.right(), orig.bottom());
                match handle {
                    0 => (x0, y0) = p,
                    1 => y0 = p.1,
                    2 => (x1, y0) = p,
                    3 => x1 = p.0,
                    4 => (x1, y1) = p,
                    5 => y1 = p.1,
                    6 => (x0, y1) = p,
                    _ => x0 = p.0,
                }
                self.sel = R::from_points((x0, y0), (x1, y1)).intersect(&self.bounds());
            }
            Drag::Draw => {
                if let Some(c) = &mut self.cur {
                    match c.tool {
                        Tool::Pen | Tool::Marker => {
                            let last = c.end();
                            if (last.0 - p.0).abs() + (last.1 - p.1).abs() >= 1.5 {
                                c.pts.push(p);
                            }
                        }
                        _ => {
                            let n = c.pts.len();
                            c.pts[n - 1] = p;
                        }
                    }
                }
            }
            Drag::PickerSv => {
                if let Some(pk) = &mut self.picker {
                    pk.drag_sv(p, ui, n);
                    self.color = pk.color();
                }
            }
            Drag::PickerHue => {
                if let Some(pk) = &mut self.picker {
                    pk.drag_hue(p, ui, n);
                    self.color = pk.color();
                }
            }
            Drag::None => {
                self.hover = if self.picker.as_ref().map(|pk| pk.hit(p, ui, n) != PickHit::Outside).unwrap_or(false) {
                    None
                } else {
                    self.toolbar_hit(p)
                };
                if self.sel.is_none() {
                    self.hover_win = self.windows.iter().find(|r| r.contains(p)).copied();
                }
            }
        }
        self.update_cursor();
        Act::Redraw
    }

    fn update_cursor(&mut self) {
        let p = self.mouse;
        let c = if self.eyedrop {
            CursorIcon::Crosshair
        } else if self.picker.as_ref().map(|pk| pk.hit(p, self.ui(), self.recent.len()) != PickHit::Outside).unwrap_or(false)
            || self.in_toolbar(p)
        {
            CursorIcon::Default
        } else if let Drag::Move { .. } = self.drag {
            CursorIcon::Grabbing
        } else if let Some(h) = self.handle_at(p).filter(|_| self.sel.is_some() && matches!(self.drag, Drag::None)) {
            [
                CursorIcon::NwResize,
                CursorIcon::NResize,
                CursorIcon::NeResize,
                CursorIcon::EResize,
                CursorIcon::SeResize,
                CursorIcon::SResize,
                CursorIcon::SwResize,
                CursorIcon::WResize,
            ][h]
        } else if self.sel.map(|s| s.contains(p)).unwrap_or(false) && matches!(self.drag, Drag::None) {
            match self.tool {
                Tool::Move => CursorIcon::Move,
                Tool::Text => CursorIcon::Text,
                _ => CursorIcon::Crosshair,
            }
        } else {
            CursorIcon::Crosshair
        };
        if c != self.cursor {
            self.cursor = c;
            self.canvas.window.set_cursor(c);
        }
    }

    pub fn mouse_button(&mut self, button: MouseButton, state: ElementState) -> Act {
        let p = self.mouse;
        let ui = self.ui();
        let n = self.recent.len();
        if button == MouseButton::Right && state == ElementState::Pressed {
            if self.picker.is_some() {
                self.close_picker(false);
                return Act::Redraw;
            }
            if self.sel.is_none() {
                return Act::Cancel;
            }
            return Act::None;
        }
        if button != MouseButton::Left {
            return Act::None;
        }
        if state == ElementState::Released {
            return self.release();
        }

        // Eyedropper: the next click picks a colour from the screen image.
        if self.eyedrop {
            self.eyedrop = false;
            if let Some(c) = pixel_at(&self.shot, (p.0 / self.k) as i64, (p.1 / self.k) as i64) {
                if let Some(pk) = &mut self.picker {
                    pk.set(c);
                    self.color = c;
                }
            }
            self.update_cursor();
            return Act::Redraw;
        }

        if let Some(pk) = &mut self.picker {
            match pk.hit(p, ui, n) {
                PickHit::Sv => {
                    pk.drag_sv(p, ui, n);
                    self.color = pk.color();
                    self.drag = Drag::PickerSv;
                }
                PickHit::Hue => {
                    pk.drag_hue(p, ui, n);
                    self.color = pk.color();
                    self.drag = Drag::PickerHue;
                }
                PickHit::Eye => self.eyedrop = true,
                PickHit::Use => self.close_picker(true),
                PickHit::Recent(i) => {
                    if let Some(c) = self.recent.get(i).copied() {
                        pk.set(c);
                        self.color = c;
                    }
                }
                PickHit::Field | PickHit::Inside => {}
                PickHit::Outside => {
                    self.close_picker(true);
                    if !self.in_toolbar(p) {
                        return Act::Redraw;
                    }
                }
            }
            if self.picker.is_some() {
                return Act::Redraw;
            }
        }

        if let Some(hit) = self.toolbar_hit(p) {
            return self.click_toolbar(hit);
        }
        if self.in_toolbar(p) {
            return Act::None;
        }

        // Double click inside the selection copies, like pressing Enter.
        let now = Instant::now();
        let double = self
            .last_click
            .map(|(t, q)| now.duration_since(t) < Duration::from_millis(400) && (q.0 - p.0).abs() < 5.0 && (q.1 - p.1).abs() < 5.0)
            .unwrap_or(false);
        self.last_click = Some((now, p));

        if self.editing.is_some() {
            self.commit_text();
            if self.tool == Tool::Text {
                return Act::Redraw;
            }
        }

        if let Some(sel) = self.sel {
            if let Some(h) = self.handle_at(p) {
                self.drag = Drag::Resize { handle: h, orig: sel };
                return Act::Redraw;
            }
            if sel.contains(p) {
                if double && matches!(self.tool, Tool::Move) {
                    return Act::Finish(Finish::Copy);
                }
                match self.tool {
                    Tool::Move => self.drag = Drag::Move { last: p },
                    Tool::Text => {
                        self.editing = Some(Shape::new(Tool::Text, self.color, self.width, p));
                    }
                    Tool::Number => {
                        let mut s = Shape::new(Tool::Number, self.color, self.width, p);
                        s.number = self.next_number();
                        self.shapes.push(s);
                        self.redo.clear();
                    }
                    t => {
                        self.cur = Some(Shape::new(t, self.color, self.width, p));
                        self.drag = Drag::Draw;
                    }
                }
                return Act::Redraw;
            }
            if !self.shapes.is_empty() {
                self.flash("Press Esc to start over");
                return Act::Redraw;
            }
            self.sel = None;
        }
        self.drag = Drag::Select { start: p };
        Act::Redraw
    }

    fn release(&mut self) -> Act {
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::Select { .. } => {
                if self.sel.is_none() {
                    if let Some(w) = self.hover_win {
                        self.sel = Some(w);
                    }
                }
                if let Some(s) = self.sel {
                    if s.w < 3.0 || s.h < 3.0 {
                        self.sel = None;
                    }
                }
                self.clamp_sel();
                if self.sel.is_some() {
                    self.hover_win = None;
                    if self.tool == Tool::Move {
                        self.tool = Tool::Rect;
                    }
                }
            }
            Drag::Resize { .. } | Drag::Move { .. } => self.clamp_sel(),
            Drag::Draw => {
                if let Some(s) = self.cur.take() {
                    if s.is_meaningful() {
                        self.shapes.push(s);
                        self.redo.clear();
                    }
                }
            }
            Drag::PickerSv | Drag::PickerHue | Drag::None => {}
        }
        self.update_cursor();
        Act::Redraw
    }

    fn click_toolbar(&mut self, hit: Hit) -> Act {
        match hit {
            Hit::Tool(t) => self.set_tool(t),
            Hit::Swatch(i) => {
                self.color = PRESETS[i].0;
                self.close_picker(false);
                self.recolor_editing();
            }
            Hit::Custom => {
                if self.picker.is_some() {
                    self.close_picker(true);
                } else {
                    self.open_picker();
                }
                self.recolor_editing();
            }
            Hit::Undo => self.undo(),
            Hit::Pin => return self.finish(Finish::Pin),
            Hit::Save => return self.finish(Finish::Save),
            Hit::Copy => return self.finish(Finish::Copy),
        }
        Act::Redraw
    }

    fn recolor_editing(&mut self) {
        let c = self.color;
        if let Some(s) = &mut self.editing {
            s.color = c;
        }
    }

    fn finish(&mut self, f: Finish) -> Act {
        self.commit_text();
        self.close_picker(true);
        if self.sel.is_some() {
            Act::Finish(f)
        } else {
            Act::None
        }
    }

    pub fn wheel(&mut self, d: MouseScrollDelta) -> Act {
        let dy = match d {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(p) => (p.y / 20.0) as f32,
        };
        if dy.abs() < 0.01 || self.sel.is_none() {
            return Act::None;
        }
        let ui = self.ui();
        let step = if dy > 0.0 { 1.0 } else { -1.0 };
        let w = ((self.width / ui).round() + step).clamp(1.0, 24.0);
        self.width = w * ui;
        if let Some(s) = &mut self.editing {
            s.width = w * ui;
        }
        self.flash(format!("Size {}", w as u32));
        Act::Redraw
    }

    pub fn key(&mut self, ev: &KeyEvent) -> Act {
        if ev.state != ElementState::Pressed {
            return Act::None;
        }
        let cmd = self.cmd();

        if let Some(pk) = &mut self.picker {
            match &ev.logical_key {
                Key::Named(NamedKey::Escape) => self.close_picker(true),
                Key::Named(NamedKey::Enter) => {
                    if let PickKey::Apply = pk.enter() {
                        self.color = pk.color();
                        self.close_picker(true);
                    }
                }
                Key::Named(NamedKey::Backspace) => {
                    pk.backspace();
                    self.color = pk.color();
                }
                Key::Character(s) if cmd && s.as_str().eq_ignore_ascii_case("v") => return Act::None, // handled by app (paste)
                Key::Character(s) if cmd && s.as_str().eq_ignore_ascii_case("a") => pk.clear(),
                _ => {
                    if let Some(t) = &ev.text {
                        if !cmd {
                            pk.type_text(t);
                            self.color = pk.color();
                        }
                    }
                }
            }
            return Act::Redraw;
        }

        if let Some(s) = &mut self.editing {
            match &ev.logical_key {
                Key::Named(NamedKey::Escape) => self.editing = None,
                Key::Named(NamedKey::Enter) if self.mods.shift_key() => {
                    if s.text.len() < 2000 {
                        s.text.push('\n');
                    }
                }
                Key::Named(NamedKey::Enter) => self.commit_text(),
                Key::Named(NamedKey::Backspace) => {
                    s.text.pop();
                }
                _ => {
                    if let Some(t) = &ev.text {
                        if !cmd {
                            for ch in t.chars().filter(|c| !c.is_control()) {
                                if s.text.len() < 2000 {
                                    s.text.push(ch);
                                }
                            }
                        }
                    }
                }
            }
            return Act::Redraw;
        }

        match &ev.logical_key {
            Key::Named(NamedKey::Escape) => {
                if self.eyedrop {
                    self.eyedrop = false;
                    return Act::Redraw;
                }
                if !matches!(self.drag, Drag::None) {
                    self.drag = Drag::None;
                    self.cur = None;
                    return Act::Redraw;
                }
                return Act::Cancel;
            }
            Key::Named(NamedKey::Enter) => return self.finish(Finish::Copy),
            Key::Named(k @ (NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::ArrowUp | NamedKey::ArrowDown)) => {
                if let Some(s) = self.sel {
                    let d = if self.mods.shift_key() { 10.0 } else { 1.0 };
                    let (dx, dy) = match k {
                        NamedKey::ArrowLeft => (-d, 0.0),
                        NamedKey::ArrowRight => (d, 0.0),
                        NamedKey::ArrowUp => (0.0, -d),
                        _ => (0.0, d),
                    };
                    let b = self.bounds();
                    let nx = (s.x + dx).clamp(0.0, (b.w - s.w).max(0.0));
                    let ny = (s.y + dy).clamp(0.0, (b.h - s.h).max(0.0));
                    self.sel = Some(R::new(nx, ny, s.w, s.h));
                    return Act::Redraw;
                }
                return Act::None;
            }
            Key::Character(s) => {
                let s = s.as_str().to_ascii_lowercase();
                if cmd {
                    return match s.as_str() {
                        "c" => {
                            if self.sel.is_some() {
                                self.finish(Finish::Copy)
                            } else {
                                self.copy_hex()
                            }
                        }
                        "s" => self.finish(Finish::Save),
                        "p" => self.finish(Finish::Pin),
                        "z" if self.mods.shift_key() => {
                            self.redo();
                            Act::Redraw
                        }
                        "z" => {
                            self.undo();
                            Act::Redraw
                        }
                        "y" => {
                            self.redo();
                            Act::Redraw
                        }
                        "a" => {
                            self.sel = Some(self.bounds());
                            Act::Redraw
                        }
                        _ => Act::None,
                    };
                }
                if self.mods.alt_key() {
                    return Act::None;
                }
                match s.as_str() {
                    "1" | "2" | "3" | "4" | "5" | "6" => {
                        let i = s.parse::<usize>().unwrap_or(1) - 1;
                        self.color = PRESETS[i].0;
                    }
                    "7" if self.sel.is_some() => self.open_picker(),
                    "c" => return self.copy_hex(),
                    "m" => self.set_tool(Tool::Move),
                    "r" => self.set_tool(Tool::Rect),
                    "f" => self.set_tool(Tool::FilledRect),
                    "a" => self.set_tool(Tool::Arrow),
                    "p" => self.set_tool(Tool::Pen),
                    "h" => self.set_tool(Tool::Marker),
                    "t" => self.set_tool(Tool::Text),
                    "n" => self.set_tool(Tool::Number),
                    "b" => self.set_tool(Tool::Pixelate),
                    _ => return Act::None,
                }
                return Act::Redraw;
            }
            _ => {}
        }
        Act::None
    }

    /// Cmd/Ctrl+V while the colour picker is open.
    pub fn paste(&mut self, text: &str) -> Act {
        if let Some(pk) = &mut self.picker {
            pk.paste(text);
            self.color = pk.color();
            return Act::Redraw;
        }
        Act::None
    }

    pub fn picker_open(&self) -> bool {
        self.picker.is_some()
    }

    fn copy_hex(&mut self) -> Act {
        match pixel_at(&self.shot, (self.mouse.0 / self.k) as i64, (self.mouse.1 / self.k) as i64) {
            Some(c) => {
                let h = format!("#{}", rgb_to_hex(c));
                self.flash(format!("Copied {h}"));
                Act::CopyText(h)
            }
            None => Act::None,
        }
    }

    // ----- output -----

    /// The selected area with all annotations, in full screen resolution.
    pub fn render(&mut self, font: Option<&Font>) -> Option<Pixmap> {
        self.commit_text();
        let sel = self.sel?.round();
        let k = self.k;
        let x = (sel.x / k).round().max(0.0) as u32;
        let y = (sel.y / k).round().max(0.0) as u32;
        let w = (sel.w / k).round().max(1.0) as u32;
        let h = (sel.h / k).round().max(1.0) as u32;
        let mut out = gfx::crop(&self.shot, x, y, w, h)?;
        let tf = Transform::from_translate(-(x as f32), -(y as f32)).pre_scale(1.0 / k, 1.0 / k);
        {
            let mut m = out.as_mut();
            for s in &self.shapes {
                shapes::draw(&mut m, s, tf, 1.0 / k, font);
            }
        }
        Some(out)
    }

    // ----- drawing -----

    pub fn draw(&mut self, font: Option<&Font>) {
        let (k, ui, th) = (self.k, self.ui(), self.theme);
        let st = draw_state!(self);
        let shot = &self.shot;
        self.canvas.present(|pm| paint_frame(pm, shot, k, ui, &th, font, &st));
        self.shown = true;
    }

    /// The current frame as an image (for `--selftest` screenshots).
    pub fn snapshot(&self, font: Option<&Font>) -> Option<Pixmap> {
        let mut pm = Pixmap::new(self.canvas.w, self.canvas.h)?;
        let st = draw_state!(self);
        paint_frame(&mut pm.as_mut(), &self.shot, self.k, self.ui(), &self.theme, font, &st);
        Some(pm)
    }

    pub fn test_open_picker(&mut self) {
        self.open_picker();
    }
}

impl Picker {
    pub fn hex_valid(&self) -> bool {
        gfx::parse_hex(&self.hex).is_some()
    }
}

struct DrawState<'a> {
    sel: Option<R>,
    hover_win: Option<R>,
    shapes: &'a [Shape],
    cur: Option<&'a Shape>,
    editing: Option<&'a Shape>,
    toolbar: Option<(R, Vec<(Hit, R)>)>,
    tool: Tool,
    color: Rgb,
    custom: Rgb,
    hover: Option<Hit>,
    mouse: (f32, f32),
    magnifier: bool,
    window_mode: bool,
    picker: Option<&'a Picker>,
    recent: &'a [Rgb],
    eyedrop: bool,
    flash: Option<&'a str>,
}

const DIM: f32 = 0.45;

fn put_shot(pm: &mut PixmapMut, shot: &Pixmap, k: f32, r: &R) {
    let r = r.round();
    if r.w <= 0.0 || r.h <= 0.0 {
        return;
    }
    if k == 1.0 {
        gfx::blit(pm, shot, r.x as u32, r.y as u32, r.w as u32, r.h as u32, r.x as u32, r.y as u32);
    } else {
        let full = R::new(0.0, 0.0, shot.width() as f32 * k, shot.height() as f32 * k);
        if r == full.round() {
            gfx::draw_scaled(pm, shot, &full);
        } else {
            // Rare path (scaled window): redraw the whole image clipped by painting order.
            gfx::draw_scaled(pm, shot, &full);
        }
    }
}

fn paint_frame(pm: &mut PixmapMut, shot: &Pixmap, k: f32, ui: f32, th: &Theme, font: Option<&Font>, st: &DrawState) {
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    let full = R::new(0.0, 0.0, w, h);
    put_shot(pm, shot, k, &full);
    let dim = col([0, 0, 0], DIM);

    match st.sel {
        Some(sel) => {
            let id = Transform::identity();
            for s in st.shapes {
                shapes::draw(pm, s, id, 1.0, font);
            }
            if let Some(c) = st.cur {
                shapes::draw(pm, c, id, 1.0, font);
            }
            if let Some(e) = st.editing {
                shapes::draw(pm, e, id, 1.0, font);
                if let Some(f) = font {
                    let size = e.text_size();
                    let last = e.text.split('\n').next_back().unwrap_or("");
                    let lines = e.text.split('\n').count().max(1) as f32;
                    let cx = e.start().0 + f.width(last, size) + 1.0;
                    let cy = e.start().1 + (lines - 1.0) * f.line_height(size);
                    gfx::fill_rect(pm, &R::new(cx, cy, 2.0 * ui, f.ascent(size) * 1.15), col(e.color, 1.0));
                }
            }
            // Everything outside the selection: original image again (so shapes are clipped), then dim.
            let outer = [
                R::new(0.0, 0.0, w, sel.y),
                R::new(0.0, sel.bottom(), w, h - sel.bottom()),
                R::new(0.0, sel.y, sel.x, sel.h),
                R::new(sel.right(), sel.y, w - sel.right(), sel.h),
            ];
            for r in &outer {
                if r.w > 0.0 && r.h > 0.0 {
                    if k == 1.0 {
                        put_shot(pm, shot, k, r);
                    }
                    gfx::fill_rect(pm, r, dim);
                }
            }
            let border = R::new(sel.x - 0.5 * ui, sel.y - 0.5 * ui, sel.w + ui, sel.h + ui);
            gfx::stroke_rrect(pm, &border, 0.0, col(th.accent, 1.0), 1.5 * ui);
            let (x0, x1, xm) = (sel.x, sel.right(), sel.x + sel.w / 2.0);
            let (y0, y1, ym) = (sel.y, sel.bottom(), sel.y + sel.h / 2.0);
            for (hx, hy) in [(x0, y0), (xm, y0), (x1, y0), (x1, ym), (x1, y1), (xm, y1), (x0, y1), (x0, ym)] {
                gfx::fill_circle(pm, hx, hy, 4.5 * ui, col(th.accent, 1.0));
                gfx::fill_circle(pm, hx, hy, 3.2 * ui, col([255; 3], 1.0));
            }
            if let Some(f) = font {
                let label = format!("{} × {}", (sel.w / k).round() as i64, (sel.h / k).round() as i64);
                let px = 11.5 * ui;
                let tw = f.width(&label, px) + 14.0 * ui;
                let bh = 20.0 * ui;
                let ly = if sel.y > bh + 6.0 * ui { sel.y - bh - 6.0 * ui } else { sel.y + 6.0 * ui };
                let lx = sel.x.min(w - tw - 4.0 * ui).max(4.0 * ui);
                let r = R::new(lx, ly, tw, bh);
                gfx::fill_rrect(pm, &r, 6.0 * ui, col([0, 0, 0], 0.72));
                f.draw(pm, &label, lx + 7.0 * ui, ly + (bh - f.ascent(px)) / 2.0 - 1.0 * ui, px, [255; 3], 1.0);
            }
            if let Some((bar, items)) = &st.toolbar {
                draw_toolbar(pm, ui, th, font, bar, items, st);
            }
        }
        None => {
            gfx::fill_rect(pm, &full, dim);
            if let Some(win) = st.hover_win {
                if k == 1.0 {
                    put_shot(pm, shot, k, &win);
                }
                gfx::stroke_rrect(pm, &win.inset(1.0 * ui), 0.0, col(th.accent, 1.0), 3.0 * ui);
            }
            if let Some(f) = font {
                let msg = if st.window_mode {
                    "Click a window to capture it  ·  Or drag an area  ·  Esc cancels"
                } else {
                    "Drag to select an area  ·  Click a window  ·  Esc cancels"
                };
                let px = 13.0 * ui;
                let tw = f.width(msg, px) + 28.0 * ui;
                let r = R::new((w - tw) / 2.0, h - 64.0 * ui, tw, 32.0 * ui);
                gfx::fill_rrect(pm, &r, 16.0 * ui, col([0, 0, 0], 0.62));
                f.draw_centered(pm, msg, r.center().0, r.center().1, px, [255; 3], 1.0);
            }
        }
    }

    if st.magnifier {
        draw_magnifier(pm, shot, k, ui, th, font, st.mouse, st.eyedrop);
    }
    if let Some(pk) = st.picker {
        pk.draw(pm, ui, th, font, st.recent, st.eyedrop);
    }
    if let (Some(msg), Some(f)) = (st.flash, font) {
        let px = 14.0 * ui;
        let tw = f.width(msg, px) + 32.0 * ui;
        let r = R::new((w - tw) / 2.0, h / 2.0 - 20.0 * ui, tw, 40.0 * ui);
        gfx::fill_rrect(pm, &r, 10.0 * ui, col([0, 0, 0], 0.78));
        f.draw_centered(pm, msg, r.center().0, r.center().1, px, [255; 3], 1.0);
    }
}

fn draw_toolbar(pm: &mut PixmapMut, ui: f32, th: &Theme, font: Option<&Font>, bar: &R, items: &[(Hit, R)], st: &DrawState) {
    gfx::shadow(pm, bar, 12.0 * ui, ui);
    gfx::fill_rrect(pm, bar, 12.0 * ui, col(th.panel, th.panel_alpha));
    gfx::stroke_rrect(pm, bar, 12.0 * ui, col(th.border, th.border_alpha), 1.0 * ui);

    // Separators sit in the gaps between groups.
    let mut prev: Option<(Hit, R)> = None;
    for (hit, r) in items {
        if let Some((ph, pr)) = prev {
            let group = |h: Hit| match h {
                Hit::Tool(Tool::Move) => 0,
                Hit::Tool(_) => 1,
                Hit::Swatch(_) | Hit::Custom => 2,
                Hit::Undo => 3,
                _ => 4,
            };
            if group(ph) != group(*hit) {
                let x = (pr.right() + r.x) / 2.0;
                gfx::fill_rect(pm, &R::new(x - 0.5 * ui, bar.y + 11.0 * ui, 1.0 * ui, bar.h - 22.0 * ui), col(th.sep, th.sep_alpha));
            }
        }
        prev = Some((*hit, *r));

        let hovered = st.hover == Some(*hit);
        match hit {
            Hit::Swatch(i) => {
                let c = PRESETS[*i].0;
                let (cx, cy) = r.center();
                if st.color == c && st.picker.is_none() {
                    gfx::fill_circle(pm, cx, cy, 11.0 * ui, col(th.text, 1.0));
                    gfx::fill_circle(pm, cx, cy, 9.5 * ui, col(th.panel, 1.0));
                }
                let rad = if hovered { 8.6 } else { 8.0 } * ui;
                gfx::fill_circle(pm, cx, cy, rad, col(c, 1.0));
                gfx::fill_circle(pm, cx, cy, rad, col([0; 3], 0.0));
                if let Some(p) = gfx::circle_path(cx, cy, rad) {
                    gfx::stroke_path(pm, &p, col(th.border, 0.3), 1.0 * ui);
                }
            }
            Hit::Custom => {
                let (cx, cy) = r.center();
                let active = st.picker.is_some() || (st.color == st.custom && !PRESETS.iter().any(|p| p.0 == st.custom));
                if active {
                    gfx::fill_circle(pm, cx, cy, 14.0 * ui, col(th.text, 1.0));
                    gfx::fill_circle(pm, cx, cy, 12.6 * ui, col(th.panel, 1.0));
                }
                // Rainbow ring made of short segments.
                let ring = 11.0 * ui;
                let segs = 36;
                for s in 0..segs {
                    let a0 = s as f32 / segs as f32 * std::f32::consts::TAU;
                    let a1 = (s + 1) as f32 / segs as f32 * std::f32::consts::TAU + 0.05;
                    let mut pb = tiny_skia::PathBuilder::new();
                    pb.move_to(cx + ring * a0.cos(), cy + ring * a0.sin());
                    pb.line_to(cx + ring * a1.cos(), cy + ring * a1.sin());
                    if let Some(p) = pb.finish() {
                        let hue = (s as f32 / segs as f32 * 360.0 + 90.0) % 360.0;
                        gfx::stroke_path(pm, &p, col(gfx::hsv_to_rgb(hue, 0.85, 1.0), 1.0), 3.6 * ui);
                    }
                }
                gfx::fill_circle(pm, cx, cy, 8.0 * ui, col(th.panel, 1.0));
                gfx::fill_circle(pm, cx, cy, 6.6 * ui, col(st.custom, 1.0));
            }
            _ => {
                let active = match hit {
                    Hit::Tool(t) => *t == st.tool,
                    Hit::Copy => true,
                    _ => false,
                };
                if active {
                    gfx::fill_rrect(pm, r, 8.0 * ui, col(th.accent, 1.0));
                } else if hovered {
                    gfx::fill_rrect(pm, r, 8.0 * ui, col(th.hover, th.hover_alpha));
                }
                let icon = match hit {
                    Hit::Tool(t) => TOOLS.iter().find(|x| x.0 == *t).map(|x| x.1).unwrap_or(Icon::Rect),
                    Hit::Undo => Icon::Undo,
                    Hit::Pin => Icon::Pin,
                    Hit::Save => Icon::Save,
                    _ => Icon::Copy,
                };
                let ic = if active { [255; 3] } else { th.text };
                let (cx, cy) = r.center();
                icons::draw(pm, icon, cx, cy, 17.0 * ui, col(ic, 1.0));
            }
        }
    }

    if let (Some(h), Some(f)) = (st.hover, font) {
        if let Some((_, r)) = items.iter().find(|(x, _)| *x == h) {
            let tip = match h {
                Hit::Tool(t) => TOOLS.iter().find(|x| x.0 == t).map(|x| x.2.to_string()).unwrap_or_default(),
                Hit::Swatch(i) => format!("{} ({})", PRESETS[i].1, i + 1),
                Hit::Custom => "Custom colour (7)".into(),
                Hit::Undo => if cfg!(target_os = "macos") { "Undo (⌘Z)" } else { "Undo (Ctrl+Z)" }.into(),
                Hit::Pin => if cfg!(target_os = "macos") { "Pin to screen (⌘P)" } else { "Pin to screen (Ctrl+P)" }.into(),
                Hit::Save => if cfg!(target_os = "macos") { "Save (⌘S)" } else { "Save (Ctrl+S)" }.into(),
                Hit::Copy => "Copy and close (Enter)".into(),
            };
            let px = 11.5 * ui;
            let tw = f.width(&tip, px) + 14.0 * ui;
            let th_ = 22.0 * ui;
            let above = bar.y - th_ - 6.0 * ui;
            let ty = if above > 0.0 { above } else { bar.bottom() + 6.0 * ui };
            let tx = (r.center().0 - tw / 2.0).max(2.0);
            let tr = R::new(tx, ty, tw, th_);
            gfx::fill_rrect(pm, &tr, 6.0 * ui, col([0, 0, 0], 0.9));
            f.draw(pm, &tip, tx + 7.0 * ui, ty + (th_ - f.ascent(px)) / 2.0 - 1.0 * ui, px, [255; 3], 1.0);
        }
    }
}

fn draw_magnifier(pm: &mut PixmapMut, shot: &Pixmap, k: f32, ui: f32, th: &Theme, font: Option<&Font>, m: (f32, f32), eyedrop: bool) {
    if m.0 < 0.0 || m.1 < 0.0 {
        return;
    }
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    let cells = 11i64;
    let cell = 9.0 * ui;
    let grid = cells as f32 * cell;
    let pad = 8.0 * ui;
    let text_w = if font.is_some() { 92.0 * ui } else { 0.0 };
    let bw = grid + pad * 2.0 + text_w;
    let bh = grid + pad * 2.0;
    let mut x = m.0 + 22.0 * ui;
    let mut y = m.1 + 22.0 * ui;
    if x + bw > w {
        x = m.0 - 22.0 * ui - bw;
    }
    if y + bh > h {
        y = m.1 - 22.0 * ui - bh;
    }
    let panel = R::new(x, y, bw, bh);
    gfx::fill_rrect(pm, &panel, 10.0 * ui, col(th.panel, 0.96));
    gfx::stroke_rrect(pm, &panel, 10.0 * ui, col(th.border, th.border_alpha), 1.0 * ui);
    let sx = (m.0 / k).floor() as i64;
    let sy = (m.1 / k).floor() as i64;
    for j in 0..cells {
        for i in 0..cells {
            let c = pixel_at(shot, sx + i - cells / 2, sy + j - cells / 2).unwrap_or([0, 0, 0]);
            let r = R::new(x + pad + i as f32 * cell, y + pad + j as f32 * cell, cell + 0.5, cell + 0.5);
            gfx::fill_rect(pm, &r, col(c, 1.0));
        }
    }
    let center = R::new(x + pad + (cells / 2) as f32 * cell, y + pad + (cells / 2) as f32 * cell, cell, cell);
    let c = pixel_at(shot, sx, sy).unwrap_or([0, 0, 0]);
    let ring = if is_light(c) { [0, 0, 0] } else { [255, 255, 255] };
    gfx::stroke_rrect(pm, &center, 0.0, col(ring, 1.0), 1.5 * ui);
    if let Some(f) = font {
        let px = 11.5 * ui;
        let tx = x + pad + grid + 10.0 * ui;
        f.draw(pm, &format!("{sx}, {sy}"), tx, y + pad + 2.0 * ui, px, th.text, 1.0);
        let sw = R::new(tx, y + pad + 24.0 * ui, 14.0 * ui, 14.0 * ui);
        gfx::fill_rrect(pm, &sw, 3.0 * ui, col(c, 1.0));
        f.draw(pm, &format!("#{}", rgb_to_hex(c)), tx + 19.0 * ui, y + pad + 24.0 * ui, px, th.text, 1.0);
        let hint = if eyedrop { "Click to pick" } else { "C copies" };
        f.draw(pm, hint, tx, y + pad + 48.0 * ui, px * 0.95, th.mute, 1.0);
    }
}
