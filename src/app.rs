//! The app: one event loop, a tray icon, global shortcuts, and windows that
//! exist only while they are needed.

use std::rc::Rc;
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState};
use winit::monitor::MonitorHandle;
use winit::window::{Theme as WinTheme, WindowAttributes, WindowId, WindowLevel};

use crate::canvas::Canvas;
use crate::config::{Config, HotkeyAction, Monitors, ThemeChoice};
use crate::hotkeys::Hotkeys;
use crate::ipc::Command;
use crate::output::{Clipboard, Image};
use crate::overlay::{Act, Finish, Init, Overlay};
use crate::pin::{Pin, PinAct};
use crate::platform::{self, Layer};
use crate::settings::Settings;
use crate::text::Font;
use crate::theme::{Theme, DARK, LIGHT};
use crate::toast::{Toast, ToastAct, ToastBtn};

#[derive(Debug, Clone, Copy)]
pub enum UserEvent {
    Cmd(Command),
    Hotkey(u32),
}

pub struct App {
    proxy: EventLoopProxy<UserEvent>,
    pub cfg: Config,
    ctx: Option<crate::canvas::Ctx>,
    tray: Option<crate::tray::Tray>,
    hotkeys: Option<Hotkeys>,
    _ipc: Option<crate::ipc::Listener>,
    pub(crate) overlays: Vec<Overlay>,
    pub(crate) pins: Vec<Pin>,
    pub(crate) toast: Option<Toast>,
    pub(crate) settings: Option<Settings>,
    font: Option<Rc<Font>>,
    clipboard: Clipboard,
    delay_until: Option<Instant>,
    initial: Option<Command>,
    autostarted: bool,
    started: bool,
    mods: ModifiersState,
    last_saved: Option<std::path::PathBuf>,
    pub selftest: Option<crate::selftest::State>,
    pub selftest_end: Option<Instant>,
    started_at: Instant,
}

impl App {
    pub fn new(proxy: EventLoopProxy<UserEvent>, initial: Option<Command>, autostarted: bool) -> App {
        App {
            proxy,
            cfg: Config::load(),
            ctx: None,
            tray: None,
            hotkeys: None,
            _ipc: None,
            overlays: Vec::new(),
            pins: Vec::new(),
            toast: None,
            settings: None,
            font: None,
            clipboard: Clipboard::default(),
            delay_until: None,
            initial,
            autostarted,
            started: false,
            mods: ModifiersState::empty(),
            last_saved: None,
            selftest: None,
            selftest_end: None,
            started_at: Instant::now(),
        }
    }

    /// Self test: create the tray icon and report whether it worked.
    pub fn test_tray(&mut self) -> bool {
        self.tray = crate::tray::Tray::new(self.proxy.clone(), &self.cfg);
        let ok = self.tray.is_some();
        self.tray = None;
        ok
    }

    /// Self test: register test shortcuts and return any errors.
    pub fn test_hotkeys(&mut self) -> Vec<String> {
        let mut cfg = Config::default();
        // Unusual combinations, so a running app's own shortcuts do not clash.
        cfg.hotkeys = [
            "shift+alt+control+F7".into(),
            "shift+alt+control+F8".into(),
            String::new(),
            String::new(),
            String::new(),
        ];
        let mut hk = Hotkeys::new();
        hk.apply(&cfg);
        let errs = hk.errors.values().cloned().collect();
        hk.apply(&Config { hotkeys: Default::default(), ..cfg });
        errs
    }

    pub fn drop_font(&mut self) {
        self.font = None;
    }

    pub fn set_ipc(&mut self, l: crate::ipc::Listener) {
        self._ipc = Some(l);
    }

    fn font(&mut self) -> Option<Rc<Font>> {
        if self.font.is_none() {
            self.font = Font::load().map(Rc::new);
        }
        self.font.clone()
    }

    pub fn theme(&self, el: &ActiveEventLoop) -> Theme {
        match self.cfg.theme {
            ThemeChoice::Dark => DARK,
            ThemeChoice::Light => LIGHT,
            ThemeChoice::System => match el.system_theme() {
                Some(WinTheme::Light) => LIGHT,
                _ => DARK,
            },
        }
    }

    fn any_window(&self) -> bool {
        !self.overlays.is_empty() || !self.pins.is_empty() || self.toast.is_some() || self.settings.is_some()
    }

    fn start(&mut self, el: &ActiveEventLoop) {
        if self.started {
            return;
        }
        self.started = true;
        self.ctx = crate::canvas::Ctx::new(el.owned_display_handle());
        if self.selftest.is_some() {
            return;
        }
        crate::output::clear_last();
        let mut hk = Hotkeys::new();
        hk.apply(&self.cfg);
        self.hotkeys = Some(hk);
        self.tray = crate::tray::Tray::new(self.proxy.clone(), &self.cfg);
        if self.cfg.launch_at_login {
            // Keep the login entry pointing at wherever the app lives now.
            let _ = crate::autostart::set(true);
        }
        #[cfg(target_os = "macos")]
        if !crate::capture::has_permission() {
            crate::capture::request_permission();
        }
        match self.initial.take() {
            Some(c) => self.command(el, c),
            None if !self.autostarted => {
                let hk = self.cfg.hotkey(HotkeyAction::Area);
                let how = if hk.is_empty() {
                    "Use the icon in the menu bar to capture.".to_string()
                } else {
                    format!("Press {} to capture.", crate::hotkeys::pretty(hk))
                };
                let place = if cfg!(target_os = "macos") { "menu bar" } else { "system tray" };
                self.show_toast(el, None, format!("MyShoot is running in the {place}"), how, Vec::new(), 6);
                if !self.cfg.welcomed {
                    self.cfg.welcomed = true;
                    self.cfg.save();
                }
            }
            None => {}
        }
    }

    pub fn command(&mut self, el: &ActiveEventLoop, c: Command) {
        match c {
            Command::Area => self.start_capture(el, false),
            Command::Window => self.start_capture(el, true),
            Command::Screen => self.capture_screen(el),
            Command::Delay => {
                let secs = self.cfg.delay_secs;
                self.delay_until = Some(Instant::now() + Duration::from_secs(secs as u64));
                self.show_toast(el, None, format!("Capturing in {secs} seconds"), "Get the screen ready.".into(), Vec::new(), secs as u64);
            }
            Command::CopyLast => match crate::output::load_last() {
                Some(pm) => {
                    let img = Image::from_pixmap(&pm);
                    let png = crate::output::encode_png(&img).unwrap_or_default();
                    match self.clipboard.set_image(&img, &png) {
                        Ok(()) => self.show_toast(el, Some(&pm), "Copied the last capture again".into(), format!("{} × {}", img.w, img.h), vec![ToastBtn::Close], 4),
                        Err(e) => self.show_toast(el, None, "Could not copy".into(), e, Vec::new(), 5),
                    }
                }
                None => self.show_toast(el, None, "No capture yet".into(), "Take a screenshot first.".into(), Vec::new(), 4),
            },
            Command::Settings => self.open_settings(el),
            Command::Show => {
                if self.started_at.elapsed() > Duration::from_secs(20) {
                    self.open_settings(el);
                }
            }
            Command::OpenFolder => {
                let _ = std::fs::create_dir_all(&self.cfg.save_dir);
                platform::open_path(&self.cfg.save_dir);
            }
            Command::Quit => el.exit(),
        }
    }

    // ----- capture -----

    fn start_capture(&mut self, el: &ActiveEventLoop, window_mode: bool) {
        if !self.overlays.is_empty() {
            return;
        }
        if !crate::capture::has_permission() {
            crate::capture::request_permission();
            if !crate::capture::has_permission() {
                self.show_toast(
                    el,
                    None,
                    "Screen Recording is off for MyShoot".into(),
                    "Allow it in System Settings, Privacy & Security, then reopen MyShoot.".into(),
                    Vec::new(),
                    8,
                );
                return;
            }
        }
        self.toast = None;
        let all: Vec<MonitorHandle> = el.available_monitors().collect();
        let targets: Vec<MonitorHandle> = match self.cfg.monitors {
            Monitors::All => all.clone(),
            Monitors::Cursor => crate::capture::cursor_monitor(el).into_iter().collect(),
        };
        let mut shots = Vec::new();
        for m in &targets {
            match crate::capture::grab(m, &all) {
                Ok(pm) => shots.push((m.clone(), pm)),
                Err(e) => {
                    self.show_toast(el, None, "Could not capture the screen".into(), e, Vec::new(), 6);
                    return;
                }
            }
        }
        for (m, shot) in shots {
            let wins = crate::capture::window_rects(&m);
            if let Err(e) = self.open_overlay(el, &m, shot, wins, window_mode) {
                self.overlays.clear();
                self.show_toast(el, None, "Could not open the capture window".into(), e, Vec::new(), 6);
                return;
            }
        }
    }

    pub fn open_overlay(
        &mut self,
        el: &ActiveEventLoop,
        m: &MonitorHandle,
        shot: Pixmap,
        wins: Vec<crate::capture::WinRect>,
        window_mode: bool,
    ) -> Result<(), String> {
        let ctx = self.ctx.as_ref().ok_or("No drawing context.")?;
        #[allow(unused_mut)]
        let mut attrs = WindowAttributes::default()
            .with_title("MyShoot capture")
            .with_decorations(false)
            .with_resizable(false)
            .with_visible(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_position(m.position())
            .with_inner_size(m.size());
        #[cfg(target_os = "linux")]
        {
            attrs = attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(Some(m.clone()))));
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_skip_taskbar(true);
        }
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attrs = attrs.with_has_shadow(false);
        }
        let w = el.create_window(attrs).map_err(|e| e.to_string())?;
        platform::set_layer(&w, Layer::Overlay);
        let canvas = Canvas::new(ctx, w)?;
        let init = Init {
            color: self.cfg.color,
            width: self.cfg.width,
            custom: self.cfg.custom,
            recent: self.cfg.recent.clone(),
            magnifier: self.cfg.magnifier,
            window_mode,
            theme: self.theme(el),
            origin: (m.position().x, m.position().y),
        };
        let mut ov = Overlay::new(canvas, shot, wins, init);
        let font = self.font();
        ov.draw(font.as_deref());
        ov.canvas.window.set_visible(true);
        ov.canvas.window.set_cursor(winit::window::CursorIcon::Crosshair);
        platform::activate_app();
        ov.canvas.window.focus_window();
        self.overlays.push(ov);
        Ok(())
    }

    pub(crate) fn close_overlays(&mut self) {
        for ov in &self.overlays {
            if ov.custom != self.cfg.custom || ov.recent != self.cfg.recent {
                self.cfg.custom = ov.custom;
                self.cfg.recent = ov.recent.clone();
                self.cfg.save();
            }
        }
        self.overlays.clear();
        platform::trim_memory();
    }

    fn finish(&mut self, el: &ActiveEventLoop, idx: usize, f: Finish) {
        let font = self.font();
        let ov = &mut self.overlays[idx];
        let sel_origin = ov.origin;
        let Some(pm) = ov.render(font.as_deref()) else { return };
        let win_pos = ov.canvas.window.inner_position().unwrap_or(PhysicalPosition::new(sel_origin.0, sel_origin.1));
        let sel_pos = ov.selection_origin();
        self.close_overlays();
        match f {
            Finish::Copy => self.deliver(el, pm, false),
            Finish::Save => self.deliver(el, pm, true),
            Finish::Pin => {
                let at = PhysicalPosition::new(win_pos.x + sel_pos.0 as i32, win_pos.y + sel_pos.1 as i32);
                self.open_pin(el, pm, at);
            }
        }
        platform::trim_memory();
    }

    /// Copies (or saves) a finished capture and shows the preview.
    fn deliver(&mut self, el: &ActiveEventLoop, pm: Pixmap, save: bool) {
        let img = Image::from_pixmap(&pm);
        let png = match crate::output::encode_png(&img) {
            Ok(b) => b,
            Err(e) => {
                self.show_toast(el, None, "Could not encode the capture".into(), e, Vec::new(), 6);
                return;
            }
        };
        let mut notes: Vec<String> = Vec::new();
        let mut saved = None;
        let mut copy_error = None;
        if !save {
            if let Err(e) = self.clipboard.set_image(&img, &png) {
                copy_error = Some(e);
            }
        }
        if save || self.cfg.save_on_copy {
            match crate::output::save(&self.cfg, &img, Some(&png)) {
                Ok(p) => saved = Some(p),
                Err(e) => notes.push(e),
            }
        }
        crate::output::store_last(&png);
        drop(png);
        let title = match (&copy_error, save, &saved) {
            (Some(_), _, _) => "Could not copy the capture".to_string(),
            (None, true, Some(p)) => format!("Saved {}", p.file_name().and_then(|n| n.to_str()).unwrap_or("")),
            (None, true, None) => "Could not save the capture".to_string(),
            (None, false, _) => "Copied to clipboard".to_string(),
        };
        let mut sub = format!("{} × {}", img.w, img.h);
        if let Some(e) = copy_error {
            sub = e;
        } else if let Some(e) = notes.first() {
            sub = e.clone();
        }
        drop(img);
        self.last_saved = saved.clone();
        let thumb = thumbnail(&pm);
        // The full image is not kept in memory: Save and Pin read it back from disk.
        drop(pm);
        if self.cfg.show_preview || saved.is_none() && save || !notes.is_empty() {
            let mut buttons = Vec::new();
            if saved.is_none() {
                buttons.push(ToastBtn::Save);
            } else {
                buttons.push(ToastBtn::Open);
            }
            buttons.push(ToastBtn::Pin);
            buttons.push(ToastBtn::Close);
            self.show_toast(el, thumb.as_ref(), title, sub, buttons, 5);
        }
    }

    fn capture_screen(&mut self, el: &ActiveEventLoop) {
        if !crate::capture::has_permission() {
            self.start_capture(el, false);
            return;
        }
        self.toast = None;
        let all: Vec<MonitorHandle> = el.available_monitors().collect();
        let Some(m) = crate::capture::cursor_monitor(el) else { return };
        match crate::capture::grab(&m, &all) {
            Ok(pm) => self.deliver(el, pm, false),
            Err(e) => self.show_toast(el, None, "Could not capture the screen".into(), e, Vec::new(), 6),
        }
    }

    // ----- small windows -----

    pub(crate) fn open_pin(&mut self, el: &ActiveEventLoop, img: Pixmap, at: PhysicalPosition<i32>) {
        let Some(ctx) = self.ctx.as_ref() else { return };
        #[allow(unused_mut)]
        let mut attrs = WindowAttributes::default()
            .with_title("MyShoot pin")
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_position(at)
            .with_inner_size(PhysicalSize::new(img.width().max(40), img.height().max(30)));
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_skip_taskbar(true);
        }
        let Ok(w) = el.create_window(attrs) else { return };
        platform::set_layer(&w, Layer::Floating);
        let Ok(canvas) = Canvas::new(ctx, w) else { return };
        let mut pin = Pin::new(canvas, img, self.theme(el));
        let font = self.font();
        pin.draw(font.as_deref());
        self.pins.push(pin);
    }

    pub fn show_toast(&mut self, el: &ActiveEventLoop, thumb: Option<&Pixmap>, title: String, sub: String, buttons: Vec<ToastBtn>, secs: u64) {
        self.toast = None;
        let Some(ctx) = self.ctx.as_ref() else { return };
        let monitor = crate::capture::cursor_monitor(el).or_else(|| el.primary_monitor());
        let scale = monitor.as_ref().map(|m| m.scale_factor()).unwrap_or(1.0);
        let lw = crate::toast::WIDTH as f64;
        let lh = crate::toast::height(thumb.is_some(), !buttons.is_empty()) as f64;
        #[allow(unused_mut)]
        let mut attrs = WindowAttributes::default()
            .with_title("MyShoot")
            .with_decorations(false)
            .with_resizable(false)
            .with_active(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_inner_size(LogicalSize::new(lw, lh));
        if let Some(m) = &monitor {
            let pw = (lw * scale) as i32;
            let ph = (lh * scale) as i32;
            let margin_x = (18.0 * scale) as i32;
            let margin_y = (if cfg!(target_os = "macos") { 18.0 } else { 64.0 } * scale) as i32;
            let top = cfg!(target_os = "macos");
            let x = m.position().x + m.size().width as i32 - pw - margin_x;
            let y = if top { m.position().y + (36.0 * scale) as i32 } else { m.position().y + m.size().height as i32 - ph - margin_y };
            attrs = attrs.with_position(PhysicalPosition::new(x, y));
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_skip_taskbar(true);
        }
        let Ok(w) = el.create_window(attrs) else { return };
        platform::set_layer(&w, Layer::Toast);
        let Ok(canvas) = Canvas::new(ctx, w) else { return };
        let mut t = Toast::new(canvas, thumb.cloned(), title, sub, buttons, secs, self.theme(el));
        let font = self.font();
        t.draw(font.as_deref());
        self.toast = Some(t);
    }

    pub fn open_settings(&mut self, el: &ActiveEventLoop) {
        if let Some(s) = &self.settings {
            platform::activate_app();
            s.canvas.window.focus_window();
            return;
        }
        let Some(ctx) = self.ctx.as_ref() else { return };
        let attrs = WindowAttributes::default()
            .with_title("MyShoot Settings")
            .with_resizable(false)
            .with_inner_size(LogicalSize::new(crate::settings::WIDTH, crate::settings::HEIGHT))
            .with_visible(false);
        let Ok(w) = el.create_window(attrs) else { return };
        if let Some(m) = w.current_monitor().or_else(|| el.primary_monitor()) {
            let size = w.outer_size();
            let x = m.position().x + (m.size().width as i32 - size.width as i32) / 2;
            let y = m.position().y + (m.size().height as i32 - size.height as i32) / 3;
            w.set_outer_position(PhysicalPosition::new(x, y));
        }
        let Ok(canvas) = Canvas::new(ctx, w) else { return };
        let mut s = Settings::new(canvas, self.theme(el));
        if let Some(hk) = &self.hotkeys {
            s.st.errors = hk.errors.clone();
        }
        let font = self.font();
        s.draw(&self.cfg, font.as_deref());
        s.canvas.window.set_visible(true);
        platform::activate_app();
        s.canvas.window.focus_window();
        self.settings = Some(s);
    }

    fn apply_settings(&mut self, el: &ActiveEventLoop, a: crate::settings::SetAct) {
        if let Some(suspend) = a.suspend_hotkeys {
            if let Some(hk) = &mut self.hotkeys {
                if suspend {
                    hk.apply(&Config { hotkeys: Default::default(), ..self.cfg.clone() });
                } else {
                    hk.apply(&self.cfg);
                }
            }
        }
        if a.saved {
            self.cfg.save();
        }
        if a.hotkeys {
            if let Some(hk) = &mut self.hotkeys {
                hk.apply(&self.cfg);
                if let Some(s) = &mut self.settings {
                    s.st.errors = hk.errors.clone();
                }
            }
        }
        if a.hotkeys || a.tray {
            if let Some(t) = &mut self.tray {
                t.update(&self.cfg);
            }
        }
        if a.autostart {
            let r = crate::autostart::set(self.cfg.launch_at_login);
            if let Some(s) = &mut self.settings {
                s.st.autostart_error = r.err();
            }
        }
        if a.theme {
            let t = self.theme(el);
            if let Some(s) = &mut self.settings {
                s.st.theme = t;
            }
        }
        if a.open_folder {
            let _ = std::fs::create_dir_all(&self.cfg.save_dir);
            platform::open_path(&self.cfg.save_dir);
        }
        if a.project {
            platform::open_project_page();
        }
        if a.redraw || a.saved || a.hotkeys || a.theme {
            let font = self.font();
            if let Some(s) = &mut self.settings {
                s.draw(&self.cfg, font.as_deref());
            }
        }
    }

    fn handle_overlay_act(&mut self, el: &ActiveEventLoop, idx: usize, act: Act) {
        match act {
            Act::None => {}
            Act::Redraw => {
                let font = self.font();
                if let Some(ov) = self.overlays.get_mut(idx) {
                    ov.draw(font.as_deref());
                }
            }
            Act::Cancel => self.close_overlays(),
            Act::Finish(f) => self.finish(el, idx, f),
            Act::CopyText(t) => {
                let _ = self.clipboard.set_text(&t);
                let font = self.font();
                if let Some(ov) = self.overlays.get_mut(idx) {
                    ov.draw(font.as_deref());
                }
            }
        }
    }

    fn clipboard_text(&mut self) -> Option<String> {
        self.clipboard.get_text().map(|s| s.chars().take(1000).collect())
    }

    fn is_paste(&self, ev: &winit::event::KeyEvent) -> bool {
        let cmd = if cfg!(target_os = "macos") { self.mods.super_key() } else { self.mods.control_key() };
        cmd && ev.state.is_pressed() && matches!(&ev.logical_key, Key::Character(s) if s.as_str().eq_ignore_ascii_case("v"))
    }
}

/// A preview no bigger than the toast's thumbnail box (keeps memory small).
fn thumbnail(pm: &Pixmap) -> Option<Pixmap> {
    let max_w = crate::toast::THUMB_W * 2.0;
    let max_h = crate::toast::THUMB_H * 2.0;
    let s = (max_w / pm.width() as f32).min(max_h / pm.height() as f32).min(1.0);
    let w = (pm.width() as f32 * s).round().max(1.0) as u32;
    let h = (pm.height() as f32 * s).round().max(1.0) as u32;
    let mut t = Pixmap::new(w, h)?;
    {
        let mut m = t.as_mut();
        crate::gfx::draw_scaled(&mut m, pm, &crate::gfx::R::new(0.0, 0.0, w as f32, h as f32));
    }
    Some(t)
}

impl ApplicationHandler<UserEvent> for App {
    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::Init = cause {
            self.start(el);
            if self.selftest.is_some() {
                crate::selftest::run(self, el);
            }
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        self.start(el);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, ev: UserEvent) {
        match ev {
            UserEvent::Cmd(c) => self.command(el, c),
            UserEvent::Hotkey(id) => {
                if self.settings.as_ref().map(|s| s.st.recording()).unwrap_or(false) {
                    return;
                }
                let action = self.hotkeys.as_ref().and_then(|h| h.action(id));
                let cmd = match action {
                    Some(HotkeyAction::Area) => Command::Area,
                    Some(HotkeyAction::Window) => Command::Window,
                    Some(HotkeyAction::Screen) => Command::Screen,
                    Some(HotkeyAction::Delay) => Command::Delay,
                    Some(HotkeyAction::CopyLast) => Command::CopyLast,
                    None => return,
                };
                self.command(el, cmd);
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WindowEvent) {
        if let WindowEvent::ModifiersChanged(m) = &ev {
            self.mods = m.state();
        }

        if let Some(idx) = self.overlays.iter().position(|o| o.canvas.window.id() == id) {
            let act = match ev {
                WindowEvent::RedrawRequested => Act::Redraw,
                WindowEvent::Resized(s) => {
                    self.overlays[idx].canvas.resize(s.width, s.height);
                    Act::Redraw
                }
                WindowEvent::CursorMoved { position, .. } => self.overlays[idx].mouse_move((position.x as f32, position.y as f32)),
                WindowEvent::MouseInput { state, button, .. } => self.overlays[idx].mouse_button(button, state),
                WindowEvent::MouseWheel { delta, .. } => self.overlays[idx].wheel(delta),
                WindowEvent::ModifiersChanged(m) => {
                    self.overlays[idx].modifiers(m.state());
                    Act::None
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    if self.is_paste(&event) && self.overlays[idx].picker_open() {
                        let t = self.clipboard_text().unwrap_or_default();
                        self.overlays[idx].paste(&t)
                    } else {
                        self.overlays[idx].key(&event)
                    }
                }
                WindowEvent::CloseRequested => Act::Cancel,
                WindowEvent::Focused(false) if cfg!(target_os = "linux") => Act::None,
                _ => Act::None,
            };
            self.handle_overlay_act(el, idx, act);
            return;
        }

        if let Some(idx) = self.pins.iter().position(|p| p.canvas.window.id() == id) {
            let act = match ev {
                WindowEvent::RedrawRequested | WindowEvent::Resized(_) => PinAct::Redraw,
                WindowEvent::CursorMoved { position, .. } => self.pins[idx].mouse_move((position.x as f32, position.y as f32)),
                WindowEvent::CursorLeft { .. } => self.pins[idx].hover(false),
                WindowEvent::MouseInput { state, button, .. } => self.pins[idx].mouse_button(button, state),
                WindowEvent::MouseWheel { delta, .. } => self.pins[idx].wheel(delta),
                WindowEvent::ModifiersChanged(m) => {
                    self.pins[idx].modifiers(m.state());
                    PinAct::None
                }
                WindowEvent::KeyboardInput { event, .. } => self.pins[idx].key(&event),
                WindowEvent::CloseRequested => PinAct::Close,
                _ => PinAct::None,
            };
            match act {
                PinAct::None => {}
                PinAct::Redraw => {
                    let font = self.font();
                    self.pins[idx].draw(font.as_deref());
                }
                PinAct::Close => {
                    self.pins.remove(idx);
                    platform::trim_memory();
                }
                PinAct::Copy => {
                    let img = Image::from_pixmap(&self.pins[idx].img);
                    let png = crate::output::encode_png(&img).unwrap_or_default();
                    let _ = self.clipboard.set_image(&img, &png);
                }
            }
            return;
        }

        if self.toast.as_ref().map(|t| t.canvas.window.id() == id).unwrap_or(false) {
            let Some(t) = self.toast.as_mut() else { return };
            let act = match ev {
                WindowEvent::RedrawRequested | WindowEvent::Resized(_) => ToastAct::Redraw,
                WindowEvent::CursorMoved { position, .. } => t.mouse_move((position.x as f32, position.y as f32)),
                WindowEvent::CursorLeft { .. } => t.hover(false),
                WindowEvent::MouseInput { state, button, .. } => t.mouse_button(button, state),
                WindowEvent::CloseRequested => ToastAct::Close,
                _ => ToastAct::None,
            };
            match act {
                ToastAct::None => {}
                ToastAct::Redraw => {
                    let font = self.font();
                    if let Some(t) = self.toast.as_mut() {
                        t.draw(font.as_deref());
                    }
                }
                ToastAct::Close | ToastAct::Button(ToastBtn::Close) => {
                    self.toast = None;
                }
                ToastAct::Button(ToastBtn::Save) => {
                    let img = crate::output::load_last();
                    self.toast = None;
                    if let Some(pm) = img {
                        match crate::output::save(&self.cfg, &Image::from_pixmap(&pm), None) {
                            Ok(p) => {
                                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                                self.last_saved = Some(p);
                                self.show_toast(el, None, format!("Saved {name}"), self.cfg.save_dir.to_string_lossy().into_owned(), vec![ToastBtn::Open, ToastBtn::Close], 5);
                            }
                            Err(e) => self.show_toast(el, None, "Could not save".into(), e, Vec::new(), 6),
                        }
                    }
                }
                ToastAct::Button(ToastBtn::Pin) => {
                    let img = crate::output::load_last();
                    self.toast = None;
                    if let Some(pm) = img {
                        let at = crate::capture::cursor_monitor(el)
                            .map(|m| PhysicalPosition::new(m.position().x + 80, m.position().y + 80))
                            .unwrap_or(PhysicalPosition::new(80, 80));
                        self.open_pin(el, pm, at);
                    }
                }
                ToastAct::Button(ToastBtn::Open) => {
                    match &self.last_saved {
                        Some(p) => platform::open_path(p),
                        None => {
                            let _ = std::fs::create_dir_all(&self.cfg.save_dir);
                            platform::open_path(&self.cfg.save_dir);
                        }
                    }
                    self.toast = None;
                }
            }
            return;
        }

        if self.settings.as_ref().map(|s| s.canvas.window.id() == id).unwrap_or(false) {
            let font = self.font();
            let act = {
                let s = self.settings.as_mut().expect("checked");
                match ev {
                    WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                        let recording = s.st.recording();
                        self.settings = None;
                        if recording {
                            if let Some(hk) = &mut self.hotkeys {
                                hk.apply(&self.cfg);
                            }
                        }
                        platform::trim_memory();
                        return;
                    }
                    WindowEvent::RedrawRequested | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                        crate::settings::SetAct { redraw: true, ..Default::default() }
                    }
                    WindowEvent::CursorMoved { position, .. } => s.mouse_move((position.x as f32, position.y as f32), &self.cfg, font.as_deref()),
                    WindowEvent::MouseInput { state, button, .. } => s.mouse_button(button, state, &mut self.cfg, font.as_deref()),
                    WindowEvent::ModifiersChanged(m) => {
                        s.st.modifiers(m.state());
                        Default::default()
                    }
                    WindowEvent::KeyboardInput { event, .. } => {
                        let cmd = if cfg!(target_os = "macos") { self.mods.super_key() } else { self.mods.control_key() };
                        let is_v = matches!(&event.logical_key, Key::Character(c) if c.as_str().eq_ignore_ascii_case("v"));
                        let is_w = matches!(&event.logical_key, Key::Character(c) if c.as_str().eq_ignore_ascii_case("w"));
                        if cmd && event.state.is_pressed() && is_w && !s.st.recording() {
                            self.settings = None;
                            platform::trim_memory();
                            return;
                        }
                        if cmd && is_v && event.state.is_pressed() && s.st.wants_paste() && !s.st.recording() {
                            let t = self.clipboard.get_text().unwrap_or_default();
                            let s = self.settings.as_mut().expect("checked");
                            s.st.paste(&t)
                        } else {
                            s.st.key(&event, &mut self.cfg)
                        }
                    }
                    WindowEvent::ThemeChanged(_) => crate::settings::SetAct { theme: true, ..Default::default() },
                    _ => Default::default(),
                }
            };
            self.apply_settings(el, act);
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if let Some(t) = self.selftest_end {
            if now >= t {
                crate::selftest::finish(self, el);
                return;
            }
            el.set_control_flow(ControlFlow::WaitUntil(t));
            return;
        }
        if let Some(t) = self.delay_until {
            if now >= t {
                self.delay_until = None;
                self.toast = None;
                self.start_capture(el, false);
            }
        }
        if self.toast.as_ref().map(|t| t.expired(now)).unwrap_or(false) {
            self.toast = None;
            platform::trim_memory();
        }
        let mut redraw = Vec::new();
        for (i, ov) in self.overlays.iter_mut().enumerate() {
            if ov.tick(now) == Act::Redraw {
                redraw.push(i);
            }
        }
        if !redraw.is_empty() {
            let font = self.font();
            for i in redraw {
                self.overlays[i].draw(font.as_deref());
            }
        }
        // The toast's countdown bar moves, so redraw it a few times a second.
        let mut next: Option<Instant> = self.delay_until;
        if let Some(t) = &mut self.toast {
            if let Some(d) = t.deadline() {
                let tick = now + Duration::from_millis(250);
                next = Some(next.map_or(d.min(tick), |n| n.min(d).min(tick)));
                let font = self.font.clone();
                t.draw(font.as_deref());
            }
        }
        for ov in &self.overlays {
            if let Some(d) = ov.deadline() {
                next = Some(next.map_or(d, |n| n.min(d)));
            }
        }
        if !self.any_window() && self.font.is_some() {
            // Nothing on screen: give the font memory back.
            self.font = None;
        }
        match next {
            Some(t) => el.set_control_flow(ControlFlow::WaitUntil(t)),
            None => el.set_control_flow(ControlFlow::Wait),
        }
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        crate::output::clear_last();
    }
}

impl Overlay {
    /// The selection's top-left corner in window pixels.
    pub fn selection_origin(&self) -> (f32, f32) {
        self.selection().map(|r| (r.x, r.y)).unwrap_or((0.0, 0.0))
    }
}
