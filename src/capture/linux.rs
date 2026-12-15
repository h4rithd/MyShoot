//! Linux: X11 GetImage, or the xdg-desktop-portal Screenshot call on Wayland.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use tiny_skia::Pixmap;
use winit::monitor::MonitorHandle;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, ImageFormat, ImageOrder, MapState};

use super::WinRect;

pub fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        || std::env::var("XDG_SESSION_TYPE").map(|v| v == "wayland").unwrap_or(false)
}

pub fn grab(m: &MonitorHandle, all: &[MonitorHandle]) -> Result<Pixmap, String> {
    if is_wayland() {
        let full = portal_screenshot()?;
        crop_to_monitor(full, m, all)
    } else {
        x11_grab(m)
    }
}

fn x11_grab(m: &MonitorHandle) -> Result<Pixmap, String> {
    let (conn, screen_num) = x11rb::connect(None).map_err(|e| format!("Could not reach the X server: {e}"))?;
    let setup = conn.setup();
    let screen = &setup.roots[screen_num];
    let pos = m.position();
    let size = m.size();
    let (w, h) = (size.width.min(u16::MAX as u32) as u16, size.height.min(u16::MAX as u32) as u16);
    let reply = conn
        .get_image(ImageFormat::Z_PIXMAP, screen.root, pos.x as i16, pos.y as i16, w, h, !0)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| format!("The X server refused the screen copy: {e}"))?;
    let bpp = setup.pixmap_formats.iter().find(|f| f.depth == reply.depth).map(|f| f.bits_per_pixel).unwrap_or(0);
    if bpp != 32 || setup.image_byte_order != ImageOrder::LSB_FIRST {
        return Err(format!("Unsupported X11 pixel format ({bpp} bits per pixel)."));
    }
    let need = w as usize * h as usize * 4;
    if reply.data.len() < need {
        return Err("The X server sent too little image data.".into());
    }
    let mut pm = Pixmap::new(w as u32, h as u32).ok_or("Not enough memory for the screen image.")?;
    pm.data_mut().copy_from_slice(&reply.data[..need]);
    for px in pm.data_mut().chunks_exact_mut(4) {
        px[3] = 255;
    }
    Ok(pm)
}

/// The monitor image is cut out of the whole-desktop picture the portal returns.
fn crop_to_monitor(full: Pixmap, m: &MonitorHandle, all: &[MonitorHandle]) -> Result<Pixmap, String> {
    if all.len() <= 1 {
        return Ok(full);
    }
    let min_x = all.iter().map(|m| m.position().x).min().unwrap_or(0);
    let min_y = all.iter().map(|m| m.position().y).min().unwrap_or(0);
    let max_x = all.iter().map(|m| m.position().x + m.size().width as i32).max().unwrap_or(1);
    let max_y = all.iter().map(|m| m.position().y + m.size().height as i32).max().unwrap_or(1);
    let fx = full.width() as f64 / (max_x - min_x).max(1) as f64;
    let fy = full.height() as f64 / (max_y - min_y).max(1) as f64;
    let x = ((m.position().x - min_x) as f64 * fx).round().max(0.0) as u32;
    let y = ((m.position().y - min_y) as f64 * fy).round().max(0.0) as u32;
    let w = (m.size().width as f64 * fx).round() as u32;
    let h = (m.size().height as f64 * fy).round() as u32;
    crate::gfx::crop(&full, x, y, w, h).ok_or_else(|| "Could not cut out the screen.".into())
}

fn portal_screenshot() -> Result<Pixmap, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(portal_call());
    });
    // The desktop may show a permission dialog first, so allow some time.
    let path = rx
        .recv_timeout(Duration::from_secs(120))
        .map_err(|_| "The screenshot portal did not answer.".to_string())??;
    let pm = load_png_file(&path)?;
    // The portal leaves a copy on disk. Remove it, but only once it has been read.
    let _ = std::fs::remove_file(&path);
    Ok(pm)
}

fn portal_call() -> Result<PathBuf, String> {
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    let e = |e: zbus::Error| format!("Screenshot portal error: {e}");
    let conn = Connection::session().map_err(e)?;
    let unique = conn.unique_name().ok_or("No D-Bus name")?.to_string();
    let sender = unique.trim_start_matches(':').replace('.', "_");
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let token = format!("myshoot{}_{}", std::process::id(), nanos);
    let req_path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    let request = Proxy::new(&conn, "org.freedesktop.portal.Desktop", req_path.as_str(), "org.freedesktop.portal.Request")
        .map_err(e)?;
    let mut responses = request.receive_signal("Response").map_err(e)?;
    let portal = Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Screenshot",
    )
    .map_err(e)?;
    let mut opts: HashMap<&str, Value> = HashMap::new();
    opts.insert("handle_token", Value::from(token.as_str()));
    opts.insert("interactive", Value::from(false));
    let _handle: OwnedObjectPath = portal.call("Screenshot", &("", opts)).map_err(e)?;
    let msg = responses.next().ok_or("The screenshot portal closed the request.")?;
    let (code, results): (u32, HashMap<String, OwnedValue>) =
        msg.body().deserialize().map_err(|err| format!("Bad portal reply: {err}"))?;
    if code != 0 {
        return Err("The screenshot was cancelled or not allowed.".into());
    }
    let uri: String = results
        .get("uri")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| String::try_from(v).ok())
        .ok_or("The portal did not return an image.")?;
    file_uri_to_path(&uri).ok_or_else(|| "The portal returned a location that is not a local file.".into())
}

/// Turns `file:///home/me/a%20b.png` into a path. Anything else is refused.
fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    if out.contains(&0) {
        return None;
    }
    use std::os::unix::ffi::OsStringExt;
    let p = PathBuf::from(std::ffi::OsString::from_vec(out));
    (p.is_absolute() && !p.components().any(|c| matches!(c, std::path::Component::ParentDir))).then_some(p)
}

pub fn load_png_file(path: &std::path::Path) -> Result<Pixmap, String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 1024 * 1024 * 1024 {
        return Err("The screenshot file is not usable.".into());
    }
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    crate::output::decode_png(std::io::BufReader::new(f))
}

pub fn window_rects(m: &MonitorHandle) -> Vec<WinRect> {
    if is_wayland() {
        return Vec::new();
    }
    x11_windows(m).unwrap_or_default()
}

fn x11_windows(m: &MonitorHandle) -> Option<Vec<WinRect>> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen_num].root;
    let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
    let stacking = atom("_NET_CLIENT_LIST_STACKING")?;
    let extents = atom("_NET_FRAME_EXTENTS")?;
    let list = conn.get_property(false, root, stacking, AtomEnum::WINDOW, 0, 1024).ok()?.reply().ok()?;
    let wins: Vec<u32> = list.value32()?.collect();
    let pos = m.position();
    let mut out = Vec::new();
    // The list is bottom to top; we want front to back.
    for &w in wins.iter().rev().take(256) {
        let Some(attr) = conn.get_window_attributes(w).ok().and_then(|c| c.reply().ok()) else { continue };
        if attr.map_state != MapState::VIEWABLE {
            continue;
        }
        let Some(geo) = conn.get_geometry(w).ok().and_then(|c| c.reply().ok()) else { continue };
        let Some(tr) = conn.translate_coordinates(w, root, 0, 0).ok().and_then(|c| c.reply().ok()) else { continue };
        let mut ext = [0i32; 4];
        if let Some(p) = conn.get_property(false, w, extents, AtomEnum::CARDINAL, 0, 4).ok().and_then(|c| c.reply().ok()) {
            if let Some(v) = p.value32() {
                for (i, x) in v.take(4).enumerate() {
                    ext[i] = x.min(500) as i32;
                }
            }
        }
        out.push(WinRect {
            x: tr.dst_x as i32 - ext[0] - pos.x,
            y: tr.dst_y as i32 - ext[2] - pos.y,
            w: geo.width as i32 + ext[0] + ext[1],
            h: geo.height as i32 + ext[2] + ext[3],
        });
    }
    Some(out)
}

pub fn cursor_monitor(all: &[MonitorHandle]) -> Option<MonitorHandle> {
    if is_wayland() {
        return None;
    }
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen_num].root;
    let p = conn.query_pointer(root).ok()?.reply().ok()?;
    let (x, y) = (p.root_x as i32, p.root_y as i32);
    all.iter()
        .find(|m| {
            let pos = m.position();
            let s = m.size();
            x >= pos.x && y >= pos.y && x < pos.x + s.width as i32 && y < pos.y + s.height as i32
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_parsing() {
        assert_eq!(file_uri_to_path("file:///tmp/a%20b.png"), Some(PathBuf::from("/tmp/a b.png")));
        assert_eq!(file_uri_to_path("https://x/y.png"), None);
        assert_eq!(file_uri_to_path("file://host/y.png"), None);
        assert_eq!(file_uri_to_path("file:///tmp/../etc/passwd"), None);
        assert_eq!(file_uri_to_path("file:///tmp/%00x"), None);
        assert_eq!(file_uri_to_path("file:///tmp/%zz"), None);
    }
}
