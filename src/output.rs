//! Where finished captures go: the clipboard, a PNG or JPEG file, and the
//! "last capture" file used by "Copy last capture again".

use std::io::{BufRead, Seek, Write};
use std::path::PathBuf;

use tiny_skia::Pixmap;

use crate::config::{sanitize_pattern, Config, Format};

/// A finished capture as straight RGBA bytes.
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn from_pixmap(pm: &Pixmap) -> Image {
        Image { w: pm.width(), h: pm.height(), rgba: crate::gfx::to_rgba(pm) }
    }

    fn rgb(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w as usize * self.h as usize * 3);
        for px in self.rgba.chunks_exact(4) {
            out.extend_from_slice(&px[..3]);
        }
        out
    }
}

pub fn encode_png(img: &Image) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.w, img.h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(&img.rgb()).map_err(|e| e.to_string())?;
        wr.finish().map_err(|e| e.to_string())?;
    }
    Ok(out)
}

pub fn encode_jpeg(img: &Image) -> Result<Vec<u8>, String> {
    if img.w > u16::MAX as u32 || img.h > u16::MAX as u32 {
        return Err("The image is too large for JPEG.".into());
    }
    let mut out = Vec::new();
    let enc = jpeg_encoder::Encoder::new(&mut out, 92);
    enc.encode(&img.rgb(), img.w as u16, img.h as u16, jpeg_encoder::ColorType::Rgb).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Reads a PNG into a BGRA pixmap, with a size limit so a hostile file
/// cannot make us allocate gigabytes.
pub fn decode_png<R: BufRead + Seek>(r: R) -> Result<Pixmap, String> {
    let mut dec = png::Decoder::new_with_limits(r, png::Limits { bytes: 600 * 1024 * 1024 });
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| format!("Not a readable PNG: {e}"))?;
    let size = reader.output_buffer_size().ok_or("The PNG is too large.")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("Not a readable PNG: {e}"))?;
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha => {
            let ch = if info.color_type == png::ColorType::Grayscale { 1 } else { 2 };
            let mut rgba = Vec::with_capacity(info.width as usize * info.height as usize * 4);
            for px in buf[..info.buffer_size()].chunks_exact(ch) {
                rgba.extend_from_slice(&[px[0], px[0], px[0], if ch == 2 { px[1] } else { 255 }]);
            }
            return crate::gfx::from_rgba(&rgba, info.width, info.height, 4).ok_or_else(|| "Bad PNG size.".into());
        }
        _ => return Err("Unsupported PNG colour type.".into()),
    };
    crate::gfx::from_rgba(&buf[..info.buffer_size()], info.width, info.height, channels)
        .ok_or_else(|| "Bad PNG size.".into())
}

/// Builds the file name from the pattern, for example `MyShoot 2026-12-16 10.43.12`.
pub fn file_stem(pattern: &str) -> String {
    let (y, mo, d, h, mi, s) = crate::platform::local_time();
    let date = format!("{y:04}-{mo:02}-{d:02}");
    let time = format!("{h:02}.{mi:02}.{s:02}");
    let name = sanitize_pattern(&pattern.replace("{date}", &date).replace("{time}", &time));
    if name.is_empty() {
        format!("MyShoot {date} {time}")
    } else {
        name
    }
}

/// Saves into the configured folder. Never overwrites an existing file.
pub fn save(cfg: &Config, img: &Image, png: Option<&[u8]>) -> Result<PathBuf, String> {
    let (bytes, ext) = match cfg.format {
        Format::Png => (match png {
            Some(b) => b.to_vec(),
            None => encode_png(img)?,
        }, "png"),
        Format::Jpeg => (encode_jpeg(img)?, "jpg"),
    };
    let dir = &cfg.save_dir;
    if !dir.is_absolute() {
        return Err("The save folder must be a full path.".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let stem = file_stem(&cfg.file_pattern);
    for i in 0..1000 {
        let name = if i == 0 { format!("{stem}.{ext}") } else { format!("{stem} ({}).{ext}", i + 1) };
        let path = dir.join(&name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                f.write_all(&bytes).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Could not save to {}: {e}", dir.display())),
        }
    }
    Err("Too many files with the same name.".into())
}

/// The system clipboard.
///
/// macOS: PNG data goes straight onto the pasteboard, so nothing big stays in
/// this app afterwards. Windows and Linux use arboard; on Linux the app must
/// keep serving the image to other apps, so the clipboard object is kept.
#[derive(Default)]
pub struct Clipboard {
    #[cfg(not(target_os = "macos"))]
    cb: Option<arboard::Clipboard>,
}

impl Clipboard {
    #[cfg(not(target_os = "macos"))]
    fn get(&mut self) -> Result<&mut arboard::Clipboard, String> {
        if self.cb.is_none() {
            self.cb = Some(arboard::Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?);
        }
        Ok(self.cb.as_mut().expect("set above"))
    }

    /// Copies an image. `png` is the same image already encoded (used on macOS).
    pub fn set_image(&mut self, img: &Image, png: &[u8]) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let _ = img;
            mac::set_data(png, "public.png")
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = png;
            let data = arboard::ImageData {
                width: img.w as usize,
                height: img.h as usize,
                bytes: std::borrow::Cow::Borrowed(&img.rgba),
            };
            self.get()?.set_image(data).map_err(|e| format!("Could not copy the image: {e}"))
        }
    }

    pub fn set_text(&mut self, s: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        return mac::set_data(s.as_bytes(), "public.utf8-plain-text");
        #[cfg(not(target_os = "macos"))]
        self.get()?.set_text(s.to_string()).map_err(|e| format!("Could not copy: {e}"))
    }

    pub fn get_text(&mut self) -> Option<String> {
        #[cfg(target_os = "macos")]
        return mac::get_text();
        #[cfg(not(target_os = "macos"))]
        self.get().ok()?.get_text().ok()
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    use objc2::rc::{autoreleasepool, Retained};
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::{msg_send, msg_send_id};
    use objc2_foundation::NSString;

    fn pasteboard() -> Option<*mut AnyObject> {
        let cls = AnyClass::get("NSPasteboard")?;
        let pb: *mut AnyObject = unsafe { msg_send![cls, generalPasteboard] };
        (!pb.is_null()).then_some(pb)
    }

    pub fn set_data(bytes: &[u8], uti: &str) -> Result<(), String> {
        autoreleasepool(|_| unsafe {
            let pb = pasteboard().ok_or("No pasteboard.")?;
            let data_cls = AnyClass::get("NSData").ok_or("No NSData.")?;
            let data: *mut AnyObject = msg_send![data_cls, dataWithBytes: bytes.as_ptr() as *const c_void, length: bytes.len()];
            if data.is_null() {
                return Err("Not enough memory to copy.".to_string());
            }
            let _: isize = msg_send![pb, clearContents];
            let ty = NSString::from_str(uti);
            let ok: Bool = msg_send![pb, setData: data, forType: &*ty];
            if ok.as_bool() {
                Ok(())
            } else {
                Err("The clipboard refused the data.".to_string())
            }
        })
    }

    pub fn get_text() -> Option<String> {
        autoreleasepool(|_| unsafe {
            let pb = pasteboard()?;
            let ty = NSString::from_str("public.utf8-plain-text");
            let s: Option<Retained<NSString>> = msg_send_id![pb, stringForType: &*ty];
            s.map(|s| s.to_string())
        })
    }
}

fn last_path() -> Option<PathBuf> {
    crate::config::cache_dir().map(|d| d.join("last.png"))
}

/// Keeps the last capture on disk (readable only by the user) so it can be
/// copied again. It is deleted when the app quits.
pub fn store_last(png: &[u8]) {
    if let Some(p) = last_path() {
        let _ = crate::config::write_private(&p, png);
    }
}

pub fn load_last() -> Option<Pixmap> {
    let p = last_path()?;
    let meta = std::fs::symlink_metadata(&p).ok()?;
    if !meta.is_file() {
        return None;
    }
    let f = std::fs::File::open(&p).ok()?;
    decode_png(std::io::BufReader::new(f)).ok()
}

pub fn clear_last() {
    if let Some(p) = last_path() {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip() {
        let mut pm = Pixmap::new(5, 3).unwrap();
        for (i, px) in pm.data_mut().chunks_exact_mut(4).enumerate() {
            px.copy_from_slice(&[i as u8, 100, 200, 255]); // BGRA
        }
        let img = Image::from_pixmap(&pm);
        assert_eq!(&img.rgba[0..4], &[200, 100, 0, 255]);
        let bytes = encode_png(&img).unwrap();
        let back = decode_png(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(back.data(), pm.data());
    }

    #[test]
    fn jpeg_encodes() {
        let pm = Pixmap::new(16, 16).unwrap();
        let bytes = encode_jpeg(&Image::from_pixmap(&pm)).unwrap();
        assert_eq!(&bytes[0..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn stem_is_clean() {
        let s = file_stem("A/B {date}");
        assert!(!s.contains('/'));
        assert!(s.starts_with("AB "));
        assert_eq!(file_stem("///").len(), "MyShoot 2026-01-01 00.00.00".len());
    }
}
