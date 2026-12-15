//! `myshoot --selftest`: runs the real code paths once, without user input,
//! and exits with 0 when everything worked. Used by CI on every system.

use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton};
use winit::event_loop::ActiveEventLoop;

use crate::app::App;
use crate::shapes::Tool;

#[derive(Default)]
pub struct State {
    failures: Vec<String>,
}

impl State {
    pub fn code(&self) -> i32 {
        if self.failures.is_empty() { 0 } else { 1 }
    }
}

fn log(s: &str) {
    println!("selftest: {s}");
}

pub fn run(app: &mut App, el: &ActiveEventLoop) {
    let mut st = app.selftest.take().unwrap_or_default();
    let mut check = |ok: bool, what: &str| {
        if ok {
            log(&format!("ok    {what}"));
        } else {
            log(&format!("FAIL  {what}"));
            st.failures.push(what.to_string());
        }
    };

    let all: Vec<_> = el.available_monitors().collect();
    check(!all.is_empty(), "found a monitor");
    let Some(m) = crate::capture::cursor_monitor(el).or_else(|| all.first().cloned()) else {
        app.selftest = Some(st);
        el.exit();
        return;
    };
    log(&format!("monitor {}x{} scale {}", m.size().width, m.size().height, m.scale_factor()));

    let t0 = std::time::Instant::now();
    let shot = match crate::capture::grab(&m, &all) {
        Ok(p) => {
            check(p.width() > 0 && p.height() > 0, &format!("captured the screen in {:?}", t0.elapsed()));
            p
        }
        Err(e) => {
            // A CI Mac has no Screen Recording permission; use a test pattern there.
            let allowed = cfg!(target_os = "macos") && !crate::capture::has_permission();
            check(allowed, &format!("screen capture ({e})"));
            let mut p = tiny_skia::Pixmap::new(m.size().width.max(800), m.size().height.max(600)).expect("pixmap");
            for (i, px) in p.data_mut().chunks_exact_mut(4).enumerate() {
                px.copy_from_slice(&[(i % 251) as u8, (i % 241) as u8, (i % 239) as u8, 255]);
            }
            p
        }
    };
    let (sw, sh) = (shot.width(), shot.height());
    check(crate::text::Font::load().is_some(), "found a system font");
    let wins = crate::capture::window_rects(&m);
    log(&format!("{} windows on this screen", wins.len()));

    let opened = app.open_overlay(el, &m, shot, wins, false);
    check(opened.is_ok(), &format!("opened the capture overlay {:?}", opened.err()));
    if let Some(ov) = app.overlays.first_mut() {
        let (w, h) = (ov.canvas.w as f32, ov.canvas.h as f32);
        let (x0, y0, x1, y1) = (w * 0.2, h * 0.2, w * 0.7, h * 0.7);
        ov.mouse_move((x0, y0));
        ov.mouse_button(MouseButton::Left, ElementState::Pressed);
        ov.mouse_move(((x0 + x1) / 2.0, (y0 + y1) / 2.0));
        ov.mouse_move((x1, y1));
        ov.mouse_button(MouseButton::Left, ElementState::Released);
        check(ov.has_selection(), "drag selects an area");
        let tools = [Tool::Rect, Tool::FilledRect, Tool::Arrow, Tool::Pen, Tool::Marker, Tool::Pixelate];
        for (i, t) in tools.iter().enumerate() {
            ov.test_tool(*t);
            let off = i as f32 * 20.0;
            ov.mouse_move((x0 + 30.0 + off, y0 + 30.0 + off));
            ov.mouse_button(MouseButton::Left, ElementState::Pressed);
            for k in 1..6 {
                ov.mouse_move((x0 + 30.0 + off + k as f32 * 15.0, y0 + 30.0 + off + k as f32 * 9.0));
            }
            ov.mouse_button(MouseButton::Left, ElementState::Released);
        }
        ov.test_tool(Tool::Number);
        ov.mouse_move((x0 + 200.0, y0 + 40.0));
        ov.mouse_button(MouseButton::Left, ElementState::Pressed);
        ov.mouse_button(MouseButton::Left, ElementState::Released);
        ov.test_tool(Tool::Text);
        ov.mouse_move((x0 + 220.0, y0 + 80.0));
        ov.mouse_button(MouseButton::Left, ElementState::Pressed);
        ov.mouse_button(MouseButton::Left, ElementState::Released);
        ov.test_type("Hello MyShoot");
        check(ov.shape_count() == 8, &format!("drew 8 annotations (got {})", ov.shape_count()));
        let t1 = std::time::Instant::now();
        let font = crate::text::Font::load();
        ov.draw(font.as_ref());
        if let Some(dir) = dump_dir() {
            // Hover the toolbar's custom colour button for a tooltip, then open the picker.
            if let Some(img) = ov.snapshot(font.as_ref()) {
                check(write_png(&dir.join("overlay.png"), &img), "wrote overlay screenshot");
            }
            ov.test_open_picker();
            if let Some(img) = ov.snapshot(font.as_ref()) {
                check(write_png(&dir.join("overlay-picker.png"), &img), "wrote picker screenshot");
            }
        }
        log(&format!("one overlay frame took {:?}", t1.elapsed()));
        let mem = crate::platform::memory_bytes().unwrap_or(0);
        log(&format!("memory with overlay open: {:.1} MB (screen {}x{})", mem as f64 / 1048576.0, sw, sh));
        let out = ov.render(font.as_ref());
        let sel = ov.selection().map(|r| r.round());
        check(out.is_some(), "rendered the selection");
        if let (Some(out), Some(sel)) = (out, sel) {
            let k = sw as f32 / w;
            let ew = (sel.w * k).round() as i64;
            check((out.width() as i64 - ew).abs() <= 1, &format!("output width {} matches selection {}", out.width(), ew));
            let img = crate::output::Image::from_pixmap(&out);
            let png = crate::output::encode_png(&img);
            check(png.is_ok(), "encoded PNG");
            if let Ok(bytes) = png {
                let back = crate::output::decode_png(std::io::Cursor::new(bytes));
                check(back.map(|b| b.width() == out.width()).unwrap_or(false), "PNG reads back");
            }
            // Only on CI: this replaces whatever is on the clipboard.
            if std::env::var_os("CI").is_some() {
                let png = crate::output::encode_png(&img).unwrap_or_default();
                let mut cb = crate::output::Clipboard::default();
                check(cb.set_image(&img, &png).is_ok(), "copied the image to the clipboard");
                check(cb.set_text("#0EA5E9").is_ok(), "copied text to the clipboard");
            }
            let mut cfg = app.cfg.clone();
            let dir = std::env::temp_dir().join(format!("myshoot-selftest-{}", std::process::id()));
            cfg.save_dir = dir.clone();
            let saved = crate::output::save(&cfg, &img, None);
            check(saved.as_ref().map(|p| p.is_file()).unwrap_or(false), "saved a file");
            let _ = std::fs::remove_dir_all(&dir);
            app.close_overlays();
            check(app.overlays.is_empty(), "closed the overlay");
            app.open_pin(el, out, PhysicalPosition::new(m.position().x + 40, m.position().y + 40));
            check(app.pins.len() == 1, "opened a pinned image");
            app.pins.clear();
        }
    }

    // Tray icon and global shortcuts (Linux has no tray without a desktop session).
    let tray_ok = app.test_tray();
    check(tray_ok || cfg!(target_os = "linux"), &format!("created the tray icon ({tray_ok})"));
    let hk = app.test_hotkeys();
    check(hk.is_empty() || cfg!(target_os = "linux"), &format!("registered global shortcuts {hk:?}"));

    // Single-instance channel: listen, send one command, check it arrives.
    {
        crate::ipc::use_test_channel();
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let listener = crate::ipc::listen(move |c| {
            if let Ok(t) = tx.lock() {
                let _ = t.send(c);
            }
        });
        check(listener.is_ok(), &format!("opened the private command channel {:?}", listener.as_ref().err()));
        let sent = crate::ipc::send(crate::ipc::Command::Show);
        let got = rx.recv_timeout(std::time::Duration::from_secs(5)).ok();
        check(sent && got == Some(crate::ipc::Command::Show), &format!("a second launch can reach the running app (sent {sent}, got {got:?})"));
        // And again once the listener is waiting, like a real second launch.
        std::thread::sleep(std::time::Duration::from_millis(300));
        let sent2 = crate::ipc::send(crate::ipc::Command::Area);
        let got2 = rx.recv_timeout(std::time::Duration::from_secs(5)).ok();
        check(sent2 && got2 == Some(crate::ipc::Command::Area), &format!("a later launch can reach it too (sent {sent2}, got {got2:?})"));
        drop(listener);
    }

    app.show_toast(el, None, "Self test".into(), "Toast window".into(), vec![crate::toast::ToastBtn::Close], 2);
    check(app.toast.is_some(), "opened the preview toast");
    app.toast = None;

    app.open_settings(el);
    check(app.settings.is_some(), "opened Settings");
    let font = crate::text::Font::load();
    if let Some(s) = app.settings.as_mut() {
        for p in 0..5 {
            s.st.test_page(p);
            s.draw(&app.cfg, font.as_ref());
        }
    }
    if let (Some(dir), true) = (dump_dir(), app.settings.is_some()) {
        for p in 0..5 {
            let mut snap_ok = false;
            if let Some(s2) = app.settings.as_mut() {
                s2.st.test_page(p);
            }
            if let Some(img) = app.settings.as_ref().and_then(|s| s.snapshot(&app.cfg, font.as_ref())) {
                snap_ok = write_png(&dir.join(format!("settings-{p}.png")), &img);
            }
            check(snap_ok, &format!("wrote settings page {p} screenshot"));
        }
    }
    app.settings = None;
    crate::platform::trim_memory();
    app.selftest = Some(st);
    // Let the event loop run once so the OS really closes the windows, then measure.
    app.selftest_end = Some(std::time::Instant::now() + std::time::Duration::from_millis(1500));
}

pub fn finish(app: &mut App, el: &ActiveEventLoop) {
    app.selftest_end = None;
    app.drop_font();
    crate::platform::trim_memory();
    let mem = crate::platform::memory_bytes().unwrap_or(0);
    log(&format!("memory after closing everything: {:.1} MB", mem as f64 / 1048576.0));
    let ok = app.selftest.as_ref().map(|s| s.code() == 0).unwrap_or(false);
    log(if ok { "PASSED" } else { "FAILED" });
    if let Some(secs) = std::env::var("MYSHOOT_SELFTEST_PAUSE").ok().and_then(|v| v.parse::<u64>().ok()) {
        std::thread::sleep(std::time::Duration::from_secs(secs.min(120)));
    }
    el.exit();
}

fn dump_dir() -> Option<std::path::PathBuf> {
    let d = std::path::PathBuf::from(std::env::var_os("MYSHOOT_SELFTEST_DUMP")?);
    (d.is_absolute() && std::fs::create_dir_all(&d).is_ok()).then_some(d)
}

fn write_png(path: &std::path::Path, pm: &tiny_skia::Pixmap) -> bool {
    crate::output::encode_png(&crate::output::Image::from_pixmap(pm)).map(|b| std::fs::write(path, b).is_ok()).unwrap_or(false)
}
