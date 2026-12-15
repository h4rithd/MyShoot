//! The Settings window: five short pages, every option one row.
//! It exists only while open; closing it frees everything it used.

use std::collections::HashMap;
use std::path::PathBuf;

use tiny_skia::PixmapMut;
use winit::event::{ElementState, KeyEvent, MouseButton};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

use crate::canvas::Canvas;
use crate::config::{Config, Format, HotkeyAction, Monitors, ThemeChoice, DELAYS, WIDTHS};
use crate::gfx::{self, col, R};
use crate::icons::{self, Icon};
use crate::text::Font;
use crate::theme::{Theme, PRESETS};

pub const WIDTH: f64 = 720.0;
pub const HEIGHT: f64 = 500.0;

const PAGES: [&str; 5] = ["General", "Shortcuts", "Capture", "Saving", "About"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tg {
    Login,
    Preview,
    Magnifier,
    SaveOnCopy,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ch {
    Theme,
    Width,
    Monitors,
    Format,
    Delay,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fd {
    Folder,
    Pattern,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bt {
    OpenFolder,
    ResetFolder,
    Project,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wid {
    Page(usize),
    Toggle(Tg),
    Choice(Ch, usize),
    Hotkey(HotkeyAction),
    Clear(HotkeyAction),
    Field(Fd),
    Button(Bt),
    Swatch(usize),
}

/// What the app has to do after an input event.
#[derive(Default, Debug)]
pub struct SetAct {
    pub redraw: bool,
    pub saved: bool,
    pub hotkeys: bool,
    pub autostart: bool,
    pub theme: bool,
    pub tray: bool,
    /// Some(true): stop global shortcuts while a new one is recorded.
    pub suspend_hotkeys: Option<bool>,
    pub open_folder: bool,
    pub project: bool,
}

pub struct Settings {
    pub canvas: Canvas,
    pub st: State,
}

pub struct State {
    page: usize,
    hover: Option<Wid>,
    mouse: (f32, f32),
    mods: ModifiersState,
    recording: Option<HotkeyAction>,
    editing: Option<(Fd, String, usize)>,
    field_error: Option<String>,
    pub errors: HashMap<HotkeyAction, String>,
    pub autostart_error: Option<String>,
    pub theme: Theme,
}

struct Ui<'a, 'b> {
    pm: Option<&'a mut PixmapMut<'b>>,
    font: Option<&'a Font>,
    s: f32,
    w: f32,
    h: f32,
    th: Theme,
    hits: Vec<(Wid, R)>,
}

impl Ui<'_, '_> {
    fn text(&mut self, t: &str, x: f32, y: f32, px: f32, c: gfx::Rgb) {
        if let (Some(pm), Some(f)) = (self.pm.as_deref_mut(), self.font) {
            f.draw(pm, t, x, y, px * self.s, c, 1.0);
        }
    }
    fn text_w(&self, t: &str, px: f32) -> f32 {
        self.font.map(|f| f.width(t, px * self.s)).unwrap_or(t.len() as f32 * px * 0.55 * self.s)
    }
    fn rrect(&mut self, r: &R, rad: f32, c: tiny_skia::Color) {
        if let Some(pm) = self.pm.as_deref_mut() {
            gfx::fill_rrect(pm, r, rad, c);
        }
    }
    fn stroke(&mut self, r: &R, rad: f32, c: tiny_skia::Color, w: f32) {
        if let Some(pm) = self.pm.as_deref_mut() {
            gfx::stroke_rrect(pm, r, rad, c, w);
        }
    }
    fn circle(&mut self, x: f32, y: f32, r: f32, c: tiny_skia::Color) {
        if let Some(pm) = self.pm.as_deref_mut() {
            gfx::fill_circle(pm, x, y, r, c);
        }
    }
    fn icon(&mut self, i: Icon, x: f32, y: f32, size: f32, c: tiny_skia::Color) {
        if let Some(pm) = self.pm.as_deref_mut() {
            icons::draw(pm, i, x, y, size, c);
        }
    }
    fn centered(&mut self, t: &str, r: &R, px: f32, c: gfx::Rgb) {
        if let (Some(pm), Some(f)) = (self.pm.as_deref_mut(), self.font) {
            let (cx, cy) = r.center();
            f.draw_centered(pm, t, cx, cy, px * self.s, c, 1.0);
        }
    }
    fn hit(&mut self, w: Wid, r: R) {
        self.hits.push((w, r));
    }
}

impl Settings {
    pub fn new(canvas: Canvas, theme: Theme) -> Settings {
        Settings { canvas, st: State::new(theme) }
    }

    fn dims(&self) -> (f32, f32, f32) {
        (self.canvas.w as f32, self.canvas.h as f32, self.canvas.scale())
    }

    pub fn draw(&mut self, cfg: &Config, font: Option<&Font>) {
        let (w, h, s) = self.dims();
        let st = &self.st;
        let th = st.theme;
        self.canvas.present(|pm| {
            pm.fill(col(th.window, 1.0));
            let mut ui = Ui { pm: Some(pm), font, s, w, h, th, hits: Vec::new() };
            st.build(&mut ui, cfg);
        });
    }

    /// The current page as an image (for `--selftest` screenshots).
    pub fn snapshot(&self, cfg: &Config, font: Option<&Font>) -> Option<tiny_skia::Pixmap> {
        let (w, h, s) = self.dims();
        let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32)?;
        let mut m = pm.as_mut();
        m.fill(col(self.st.theme.window, 1.0));
        let mut ui = Ui { pm: Some(&mut m), font, s, w, h, th: self.st.theme, hits: Vec::new() };
        self.st.build(&mut ui, cfg);
        drop(ui);
        Some(pm)
    }

    pub fn mouse_move(&mut self, p: (f32, f32), cfg: &Config, font: Option<&Font>) -> SetAct {
        let d = self.dims();
        self.st.mouse_move(p, cfg, font, d)
    }

    pub fn mouse_button(&mut self, b: MouseButton, st: ElementState, cfg: &mut Config, font: Option<&Font>) -> SetAct {
        let d = self.dims();
        self.st.mouse_button(b, st, cfg, font, d)
    }
}

impl State {
    fn new(theme: Theme) -> State {
        State {
            page: 0,
            hover: None,
            mouse: (0.0, 0.0),
            mods: ModifiersState::empty(),
            recording: None,
            editing: None,
            field_error: None,
            errors: HashMap::new(),
            autostart_error: None,
            theme,
        }
    }

    pub fn test_page(&mut self, p: usize) {
        self.page = p.min(PAGES.len() - 1);
    }

    pub fn recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn modifiers(&mut self, m: ModifiersState) {
        self.mods = m;
    }

    fn layout(&self, cfg: &Config, font: Option<&Font>, d: (f32, f32, f32)) -> Vec<(Wid, R)> {
        let mut ui = Ui { pm: None, font, s: d.2, w: d.0, h: d.1, th: self.theme, hits: Vec::new() };
        self.build(&mut ui, cfg);
        ui.hits
    }

    fn build(&self, ui: &mut Ui, cfg: &Config) {
        let s = ui.s;
        let th = ui.th;
        let (w, h) = (ui.w, ui.h);

        // Sidebar
        let side = R::new(0.0, 0.0, 190.0 * s, h);
        ui.rrect(&side, 0.0, col(th.sidebar, 1.0));
        ui.icon(Icon::Logo, 30.0 * s, 34.0 * s, 22.0 * s, col(th.accent, 1.0));
        ui.text("MyShoot", 48.0 * s, 25.0 * s, 15.0, th.text);
        for (i, name) in PAGES.iter().enumerate() {
            let r = R::new(10.0 * s, (66.0 + i as f32 * 38.0) * s, 170.0 * s, 32.0 * s);
            if self.page == i {
                ui.rrect(&r, 8.0 * s, col(th.accent, 0.18));
            } else if self.hover == Some(Wid::Page(i)) {
                ui.rrect(&r, 8.0 * s, col(th.hover, th.hover_alpha));
            }
            let c = if self.page == i { th.text } else { th.mute };
            ui.text(name, r.x + 14.0 * s, r.y + 8.0 * s, 13.5, c);
            ui.hit(Wid::Page(i), r);
        }

        let x0 = side.right() + 30.0 * s;
        let right = w - 30.0 * s;
        let mut y = 30.0 * s;
        ui.text(PAGES[self.page], x0, y, 19.0, th.text);
        y += 46.0 * s;

        let row = |ui: &mut Ui, y: &mut f32, label: &str, desc: &str| -> R {
            let rh = if desc.is_empty() { 46.0 } else { 54.0 } * s;
            let r = R::new(x0, *y, right - x0, rh);
            let ty = if desc.is_empty() { r.y + 14.0 * s } else { r.y + 9.0 * s };
            ui.text(label, x0, ty, 13.5, th.text);
            if !desc.is_empty() {
                ui.text(desc, x0, ty + 20.0 * s, 11.5, th.mute);
            }
            ui.rrect(&R::new(x0, r.bottom() - 1.0 * s, right - x0, 1.0 * s), 0.0, col(th.sep, th.sep_alpha * 0.6));
            *y += rh;
            r
        };

        match self.page {
            0 => {
                let desc = self.autostart_error.clone().unwrap_or_default();
                let r = row(ui, &mut y, "Launch at login", &desc);
                self.toggle(ui, &r, Tg::Login, cfg.launch_at_login);
                let r = row(ui, &mut y, "Show preview after capture", "Small thumbnail in the corner for 5 seconds");
                self.toggle(ui, &r, Tg::Preview, cfg.show_preview);
                let r = row(ui, &mut y, "Theme", "");
                let sel = match cfg.theme {
                    ThemeChoice::System => 0,
                    ThemeChoice::Dark => 1,
                    ThemeChoice::Light => 2,
                };
                self.choice(ui, &r, Ch::Theme, &["System", "Dark", "Light"], sel);
            }
            1 => {
                for a in HotkeyAction::ALL {
                    let err = self.errors.get(&a).cloned().unwrap_or_default();
                    let r = row(ui, &mut y, a.label(), &err);
                    if !err.is_empty() {
                        // Re-draw the error line in red over the grey description.
                        ui.text(&err, x0, r.y + 29.0 * s, 11.5, th.danger);
                    }
                    let label = if self.recording == Some(a) {
                        "Press keys…".to_string()
                    } else if cfg.hotkey(a).is_empty() {
                        "Not set".to_string()
                    } else {
                        crate::hotkeys::pretty(cfg.hotkey(a))
                    };
                    let bw = (ui.text_w(&label, 12.5) + 28.0 * s).max(110.0 * s);
                    let clear = R::new(r.right() - 26.0 * s, r.y + (r.h - 26.0 * s) / 2.0, 26.0 * s, 26.0 * s);
                    let field = R::new(clear.x - 8.0 * s - bw, r.y + (r.h - 30.0 * s) / 2.0, bw, 30.0 * s);
                    let active = self.recording == Some(a);
                    ui.rrect(&field, 7.0 * s, col(th.field, 1.0));
                    let bc = if active { th.accent } else if !err.is_empty() { th.danger } else { th.field_border };
                    ui.stroke(&field, 7.0 * s, col(bc, 1.0), if active { 1.6 * s } else { 1.0 * s });
                    let tc = if cfg.hotkey(a).is_empty() && !active { th.mute } else { th.text };
                    ui.centered(&label, &field, 12.5, tc);
                    ui.hit(Wid::Hotkey(a), field);
                    if !cfg.hotkey(a).is_empty() {
                        if self.hover == Some(Wid::Clear(a)) {
                            ui.rrect(&clear, 7.0 * s, col(th.hover, th.hover_alpha));
                        }
                        let (cx, cy) = clear.center();
                        ui.icon(Icon::Close, cx, cy, 13.0 * s, col(th.mute, 1.0));
                        ui.hit(Wid::Clear(a), clear);
                    }
                }
                y += 14.0 * s;
                ui.text("Click a shortcut, then press the new keys. Backspace clears it, Esc cancels.", x0, y, 11.5, th.mute);
                #[cfg(target_os = "linux")]
                if crate::capture::is_wayland() {
                    ui.text("On Wayland, add a shortcut in your desktop settings that runs: myshoot capture", x0, y + 20.0 * s, 11.5, th.mute);
                }
            }
            2 => {
                let r = row(ui, &mut y, "Default colour", "");
                let mut cx = r.right() - 13.0 * s;
                let all: Vec<gfx::Rgb> = PRESETS.iter().map(|p| p.0).chain(std::iter::once(cfg.custom)).collect();
                for (i, c) in all.iter().enumerate().rev() {
                    let cy = r.y + r.h / 2.0;
                    if cfg.color == *c && (i < PRESETS.len() || !PRESETS.iter().any(|p| p.0 == *c)) {
                        ui.circle(cx, cy, 12.0 * s, col(th.text, 1.0));
                        ui.circle(cx, cy, 10.5 * s, col(th.window, 1.0));
                    }
                    ui.circle(cx, cy, 8.5 * s, col(*c, 1.0));
                    ui.hit(Wid::Swatch(i), R::new(cx - 12.0 * s, cy - 12.0 * s, 24.0 * s, 24.0 * s));
                    cx -= 28.0 * s;
                }
                let r = row(ui, &mut y, "Default line width", "");
                let sel = WIDTHS.iter().position(|(v, _)| (*v - cfg.width).abs() < 0.5).unwrap_or(1);
                let names: Vec<&str> = WIDTHS.iter().map(|(_, n)| *n).collect();
                self.choice(ui, &r, Ch::Width, &names, sel);
                let r = row(ui, &mut y, "Multiple monitors", "Which screen the capture opens on");
                self.choice(ui, &r, Ch::Monitors, &["Screen with cursor", "All screens"], (cfg.monitors == Monitors::All) as usize);
                let r = row(ui, &mut y, "Show magnifier", "Pixel zoom and colour code next to the cursor");
                self.toggle(ui, &r, Tg::Magnifier, cfg.magnifier);
                let r = row(ui, &mut y, "Delayed capture", "");
                let sel = DELAYS.iter().position(|d| *d == cfg.delay_secs).unwrap_or(0);
                self.choice(ui, &r, Ch::Delay, &["3 s", "5 s", "10 s"], sel);
            }
            3 => {
                let r = row(ui, &mut y, "Save folder", "");
                let open = R::new(r.right() - 34.0 * s, r.y + 8.0 * s, 30.0 * s, 30.0 * s);
                if self.hover == Some(Wid::Button(Bt::OpenFolder)) {
                    ui.rrect(&open, 7.0 * s, col(th.hover, th.hover_alpha));
                }
                let (ox, oy) = open.center();
                ui.icon(Icon::Folder, ox, oy, 17.0 * s, col(th.text, 1.0));
                ui.hit(Wid::Button(Bt::OpenFolder), open);
                let reset = R::new(open.x - 64.0 * s, r.y + 8.0 * s, 58.0 * s, 30.0 * s);
                ui.rrect(&reset, 7.0 * s, col(th.hover, if self.hover == Some(Wid::Button(Bt::ResetFolder)) { th.hover_alpha * 2.0 } else { th.hover_alpha }));
                ui.centered("Default", &reset, 12.0, th.text);
                ui.hit(Wid::Button(Bt::ResetFolder), reset);
                let field = R::new(r.x + 120.0 * s, r.y + 8.0 * s, reset.x - 8.0 * s - (r.x + 120.0 * s), 30.0 * s);
                self.field(ui, &field, Fd::Folder, &cfg.save_dir.to_string_lossy());

                let preview = format!("Next file: {}.{}", crate::output::file_stem(&cfg.file_pattern), if cfg.format == Format::Jpeg { "jpg" } else { "png" });
                let r = row(ui, &mut y, "File name", "{date} and {time} are filled in");
                let field = R::new(r.right() - 250.0 * s, r.y + 12.0 * s, 250.0 * s, 30.0 * s);
                self.field(ui, &field, Fd::Pattern, &cfg.file_pattern);
                let r = row(ui, &mut y, "Format", "");
                self.choice(ui, &r, Ch::Format, &["PNG", "JPEG"], (cfg.format == Format::Jpeg) as usize);
                let r = row(ui, &mut y, "Also save to file when copying", "");
                self.toggle(ui, &r, Tg::SaveOnCopy, cfg.save_on_copy);
                if let Some(e) = &self.field_error {
                    ui.text(e, x0, y + 12.0 * s, 11.5, th.danger);
                } else {
                    ui.text(&preview, x0, y + 12.0 * s, 11.5, th.mute);
                }
            }
            _ => {
                let logo = R::new(x0, y, 56.0 * s, 56.0 * s);
                ui.rrect(&logo, 14.0 * s, col(th.accent, 1.0));
                let (lx, ly) = logo.center();
                ui.icon(Icon::Logo, lx, ly, 40.0 * s, col([255; 3], 1.0));
                ui.text(&format!("MyShoot {}", env!("CARGO_PKG_VERSION")), x0 + 72.0 * s, y + 6.0 * s, 17.0, th.text);
                ui.text("Written by Harith Dilshan", x0 + 72.0 * s, y + 32.0 * s, 12.5, th.mute);
                y += 84.0 * s;
                let mem = crate::platform::memory_bytes().map(|b| format!("{:.1} MB", b as f64 / 1_048_576.0)).unwrap_or_else(|| "unknown".into());
                ui.text(&format!("Memory in use right now: {mem}"), x0, y, 13.0, th.text);
                y += 26.0 * s;
                ui.text("Free software, GPL-3.0. Works offline, sends nothing anywhere.", x0, y, 12.5, th.mute);
                y += 40.0 * s;
                let b = R::new(x0, y, 130.0 * s, 32.0 * s);
                ui.rrect(&b, 8.0 * s, col(th.accent, if self.hover == Some(Wid::Button(Bt::Project)) { 1.0 } else { 0.9 }));
                ui.centered("Project page", &b, 12.5, [255; 3]);
                ui.hit(Wid::Button(Bt::Project), b);
            }
        }
    }

    fn toggle(&self, ui: &mut Ui, row: &R, t: Tg, on: bool) {
        let s = ui.s;
        let th = ui.th;
        let r = R::new(row.right() - 38.0 * s, row.y + (row.h - 22.0 * s) / 2.0, 38.0 * s, 22.0 * s);
        ui.rrect(&r, 11.0 * s, col(if on { th.accent } else { th.toggle_off }, 1.0));
        let kx = if on { r.right() - 11.0 * s } else { r.x + 11.0 * s };
        ui.circle(kx, r.y + 11.0 * s, 8.0 * s, col([255; 3], 1.0));
        ui.hit(Wid::Toggle(t), r.inset(-4.0 * s));
    }

    fn choice(&self, ui: &mut Ui, row: &R, c: Ch, opts: &[&str], sel: usize) {
        let s = ui.s;
        let th = ui.th;
        let widths: Vec<f32> = opts.iter().map(|o| ui.text_w(o, 12.5) + 24.0 * s).collect();
        let total: f32 = widths.iter().sum::<f32>() + 6.0 * s;
        let bg = R::new(row.right() - total, row.y + (row.h - 32.0 * s) / 2.0, total, 32.0 * s);
        ui.rrect(&bg, 8.0 * s, col(th.field, 1.0));
        ui.stroke(&bg, 8.0 * s, col(th.field_border, 1.0), 1.0 * s);
        let mut x = bg.x + 3.0 * s;
        for (i, o) in opts.iter().enumerate() {
            let r = R::new(x, bg.y + 3.0 * s, widths[i], bg.h - 6.0 * s);
            if i == sel {
                ui.rrect(&r, 6.0 * s, col(th.accent, 1.0));
            } else if self.hover == Some(Wid::Choice(c, i)) {
                ui.rrect(&r, 6.0 * s, col(th.hover, th.hover_alpha));
            }
            ui.centered(o, &r, 12.5, if i == sel { [255; 3] } else { th.text });
            ui.hit(Wid::Choice(c, i), r);
            x += widths[i];
        }
    }

    fn field(&self, ui: &mut Ui, r: &R, f: Fd, value: &str) {
        let s = ui.s;
        let th = ui.th;
        let editing = self.editing.as_ref().filter(|(ef, _, _)| *ef == f);
        ui.rrect(r, 7.0 * s, col(th.field, 1.0));
        ui.stroke(r, 7.0 * s, col(if editing.is_some() { th.accent } else { th.field_border }, 1.0), if editing.is_some() { 1.6 * s } else { 1.0 * s });
        let px = 12.5;
        let inner = r.w - 20.0 * s;
        let (text, cursor) = match editing {
            Some((_, buf, cur)) => (buf.clone(), Some(*cur)),
            None => (value.to_string(), None),
        };
        // Show the end of long paths, where the interesting part is.
        let mut shown = text.clone();
        let mut skipped = 0;
        while ui.text_w(&shown, px) > inner && !shown.is_empty() {
            let mut it = shown.chars();
            it.next();
            shown = it.as_str().to_string();
            skipped += 1;
        }
        let ty = r.y + (r.h - 12.5 * s * 0.75) / 2.0 - 3.0 * s;
        ui.text(&shown, r.x + 10.0 * s, ty, px, th.text);
        if let Some(c) = cursor {
            let before: String = text.chars().skip(skipped).take(c.saturating_sub(skipped)).collect();
            let cx = r.x + 10.0 * s + ui.text_w(&before, px);
            ui.rrect(&R::new(cx, r.y + 7.0 * s, 1.5 * s, r.h - 14.0 * s), 0.0, col(th.text, 1.0));
        }
        ui.hit(Wid::Field(f), *r);
    }

    // ----- input -----

    fn mouse_move(&mut self, p: (f32, f32), cfg: &Config, font: Option<&Font>, d: (f32, f32, f32)) -> SetAct {
        self.mouse = p;
        let hits = self.layout(cfg, font, d);
        let h = hits.iter().find(|(_, r)| r.contains(p)).map(|(w, _)| *w);
        let mut a = SetAct::default();
        if h != self.hover {
            self.hover = h;
            a.redraw = true;
        }
        a
    }

    fn mouse_button(&mut self, b: MouseButton, st: ElementState, cfg: &mut Config, font: Option<&Font>, d: (f32, f32, f32)) -> SetAct {
        let mut a = SetAct { redraw: true, ..Default::default() };
        if b != MouseButton::Left || st != ElementState::Pressed {
            a.redraw = false;
            return a;
        }
        let hits = self.layout(cfg, font, d);
        let hit = hits.iter().find(|(_, r)| r.contains(self.mouse)).map(|(w, _)| *w);
        if !matches!(hit, Some(Wid::Field(_))) {
            self.commit_field(cfg, &mut a);
        }
        if self.recording.is_some() && !matches!(hit, Some(Wid::Hotkey(_))) {
            self.recording = None;
            a.suspend_hotkeys = Some(false);
        }
        let Some(hit) = hit else { return a };
        match hit {
            Wid::Page(i) => {
                self.page = i;
                self.field_error = None;
            }
            Wid::Toggle(t) => {
                match t {
                    Tg::Login => {
                        cfg.launch_at_login = !cfg.launch_at_login;
                        a.autostart = true;
                    }
                    Tg::Preview => cfg.show_preview = !cfg.show_preview,
                    Tg::Magnifier => cfg.magnifier = !cfg.magnifier,
                    Tg::SaveOnCopy => cfg.save_on_copy = !cfg.save_on_copy,
                }
                a.saved = true;
            }
            Wid::Choice(c, i) => {
                match c {
                    Ch::Theme => {
                        cfg.theme = [ThemeChoice::System, ThemeChoice::Dark, ThemeChoice::Light][i.min(2)];
                        a.theme = true;
                    }
                    Ch::Width => cfg.width = WIDTHS[i.min(2)].0,
                    Ch::Monitors => cfg.monitors = if i == 1 { Monitors::All } else { Monitors::Cursor },
                    Ch::Format => cfg.format = if i == 1 { Format::Jpeg } else { Format::Png },
                    Ch::Delay => {
                        cfg.delay_secs = DELAYS[i.min(2)];
                        a.tray = true;
                    }
                }
                a.saved = true;
            }
            Wid::Hotkey(h) => {
                if self.recording == Some(h) {
                    self.recording = None;
                    a.suspend_hotkeys = Some(false);
                } else {
                    self.recording = Some(h);
                    a.suspend_hotkeys = Some(true);
                }
            }
            Wid::Clear(h) => {
                cfg.set_hotkey(h, String::new());
                a.saved = true;
                a.hotkeys = true;
            }
            Wid::Field(f) => {
                if self.editing.as_ref().map(|e| e.0) != Some(f) {
                    let v = match f {
                        Fd::Folder => cfg.save_dir.to_string_lossy().into_owned(),
                        Fd::Pattern => cfg.file_pattern.clone(),
                    };
                    let n = v.chars().count();
                    self.editing = Some((f, v, n));
                    self.field_error = None;
                }
            }
            Wid::Button(Bt::OpenFolder) => a.open_folder = true,
            Wid::Button(Bt::ResetFolder) => {
                cfg.save_dir = crate::config::default_save_dir();
                self.editing = None;
                a.saved = true;
            }
            Wid::Button(Bt::Project) => a.project = true,
            Wid::Swatch(i) => {
                cfg.color = if i < PRESETS.len() { PRESETS[i].0 } else { cfg.custom };
                a.saved = true;
            }
        }
        a
    }

    fn commit_field(&mut self, cfg: &mut Config, a: &mut SetAct) {
        let Some((f, buf, _)) = self.editing.take() else { return };
        match f {
            Fd::Folder => {
                let t = buf.trim();
                let p = PathBuf::from(t);
                if t.is_empty() || !p.is_absolute() || t.contains('\0') {
                    self.field_error = Some("The save folder must be a full path, for example /Users/me/Pictures.".into());
                } else if p != cfg.save_dir {
                    cfg.save_dir = p;
                    a.saved = true;
                }
            }
            Fd::Pattern => {
                let p = crate::config::sanitize_pattern(&buf);
                if p.is_empty() {
                    self.field_error = Some("The file name cannot be empty.".into());
                } else if p != cfg.file_pattern {
                    cfg.file_pattern = p;
                    a.saved = true;
                }
            }
        }
    }

    pub fn paste(&mut self, text: &str) -> SetAct {
        if let Some((_, buf, cur)) = &mut self.editing {
            let clean: String = text.chars().filter(|c| !c.is_control()).take(400).collect();
            let byte = buf.char_indices().nth(*cur).map(|(i, _)| i).unwrap_or(buf.len());
            buf.insert_str(byte, &clean);
            *cur += clean.chars().count();
            return SetAct { redraw: true, ..Default::default() };
        }
        SetAct::default()
    }

    pub fn wants_paste(&self) -> bool {
        self.editing.is_some()
    }

    pub fn key(&mut self, ev: &KeyEvent, cfg: &mut Config) -> SetAct {
        let mut a = SetAct::default();
        if ev.state != ElementState::Pressed {
            return a;
        }
        a.redraw = true;
        if let Some(action) = self.recording {
            match (&ev.logical_key, ev.physical_key) {
                (Key::Named(NamedKey::Escape), _) => {}
                (Key::Named(NamedKey::Backspace | NamedKey::Delete), _) if self.mods.is_empty() => {
                    cfg.set_hotkey(action, String::new());
                    a.saved = true;
                    a.hotkeys = true;
                }
                (_, PhysicalKey::Code(code)) => match crate::hotkeys::from_key(self.mods, code) {
                    Some(s) => {
                        cfg.set_hotkey(action, s);
                        a.saved = true;
                        a.hotkeys = true;
                    }
                    None => return a, // keep waiting (for example only a modifier so far)
                },
                _ => return a,
            }
            self.recording = None;
            a.suspend_hotkeys = Some(false);
            a.hotkeys = true;
            return a;
        }
        if let Some((_, buf, cur)) = &mut self.editing {
            let n = buf.chars().count();
            let byte_at = |b: &String, i: usize| b.char_indices().nth(i).map(|(x, _)| x).unwrap_or(b.len());
            match &ev.logical_key {
                Key::Named(NamedKey::Enter) => self.commit_field(cfg, &mut a),
                Key::Named(NamedKey::Escape) => self.editing = None,
                Key::Named(NamedKey::Backspace) => {
                    if *cur > 0 {
                        let i = byte_at(buf, *cur - 1);
                        buf.remove(i);
                        *cur -= 1;
                    }
                }
                Key::Named(NamedKey::Delete) => {
                    if *cur < n {
                        let i = byte_at(buf, *cur);
                        buf.remove(i);
                    }
                }
                Key::Named(NamedKey::ArrowLeft) => *cur = cur.saturating_sub(1),
                Key::Named(NamedKey::ArrowRight) => *cur = (*cur + 1).min(n),
                Key::Named(NamedKey::Home) | Key::Named(NamedKey::ArrowUp) => *cur = 0,
                Key::Named(NamedKey::End) | Key::Named(NamedKey::ArrowDown) => *cur = n,
                _ => {
                    let cmd = if cfg!(target_os = "macos") { self.mods.super_key() } else { self.mods.control_key() };
                    if !cmd {
                        if let Some(t) = &ev.text {
                            for ch in t.chars().filter(|c| !c.is_control()) {
                                if buf.chars().count() < 400 {
                                    let i = byte_at(buf, *cur);
                                    buf.insert(i, ch);
                                    *cur += 1;
                                }
                            }
                        }
                    }
                }
            }
            return a;
        }
        if let Key::Named(NamedKey::Escape) = ev.logical_key {
            a.redraw = false;
        }
        if ev.physical_key == PhysicalKey::Code(KeyCode::Tab) {
            self.page = (self.page + 1) % PAGES.len();
        }
        a
    }
}
