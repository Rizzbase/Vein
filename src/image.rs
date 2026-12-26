//! Image loading and decoding, proof 0.0.5.
//!
//! Decoding uses the pure Rust `image` crate with only png, jpeg, gif
//! and webp features. That is the documented vendor decision: writing
//! four decoders by hand would be a security liability, and the crate
//! tree is pure Rust with no C library. Animated images show the first
//! frame. SVG images are not decoded yet and land as alt placeholders.
//!
//! Caps: encoded bytes at most 4 MiB from the network or disk, data
//! URIs at most 2 MiB decoded, dimensions at most 8192 a side and at
//! most 16 megapixels decoded. Anything past a cap, undecodable, or
//! blocked by scheme becomes a broken image placeholder with alt text.
//! A page image cache means one fetch per unique resolved source.

use crate::dom::{Element, Node};
use crate::nav;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_DATA_URI_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_DIMENSION: u32 = 8192;
pub const MAX_PIXELS: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    /// RGBA8, row major, width * height * 4 bytes.
    pub rgba: Vec<u8>,
    /// Original encoded bytes and mime, kept so SVG paint can embed
    /// the image without re-encoding.
    pub encoded: Vec<u8>,
    pub mime: String,
}

pub type SharedImage = Arc<ImageData>;

#[derive(Debug, Default, Clone)]
pub struct ImageCache {
    /// Keyed by resolved source. None means tried and failed.
    pub entries: HashMap<String, Option<SharedImage>>,
    pub loaded: usize,
    pub failed: usize,
}

impl ImageCache {
    pub fn get(&self, resolved: &str) -> Option<&Option<SharedImage>> {
        self.entries.get(resolved)
    }
    pub fn summary(&self) -> String {
        format!("images: {} loaded, {} failed", self.loaded, self.failed)
    }
}

/// Decode encoded bytes to RGBA with dimension and pixel caps.
/// Format is sniffed from the bytes, not trusted from a header.
pub fn decode(bytes: &[u8]) -> Result<ImageData, String> {
    if bytes.is_empty() {
        return Err("empty image".into());
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(format!("image over {} byte cap", MAX_IMAGE_BYTES));
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes.to_vec()))
        .with_guessed_format()
        .map_err(|e| format!("image format: {e}"))?;
    let format = reader.format().ok_or("unknown image format")?;
    let mime = match format {
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::Gif => "image/gif",
        image::ImageFormat::WebP => "image/webp",
        other => return Err(format!("unsupported image format {other:?}")),
    };
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_PIXELS * 4);
    reader.limits(limits);
    let decoded = reader.decode().map_err(|e| format!("image decode: {e}"))?;
    let (width, height) = (decoded.width(), decoded.height());
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(format!("image dimensions {width}x{height} outside caps"));
    }
    if width as u64 * height as u64 > MAX_PIXELS {
        return Err(format!("image {width}x{height} over pixel cap"));
    }
    let rgba = decoded.to_rgba8().into_raw();
    Ok(ImageData {
        width,
        height,
        rgba,
        encoded: bytes.to_vec(),
        mime: mime.into(),
    })
}

fn base64_decode(s: &str) -> Result<Vec<u8>, String> {
    fn val(c: u8) -> Result<u32, String> {
        match c {
            b'A'..=b'Z' => Ok((c - b'A') as u32),
            b'a'..=b'z' => Ok((c - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((c - b'0' + 52) as u32),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("bad base64 character".into()),
        }
    }
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err("bad base64 length".into());
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        if pad > 2 {
            return Err("bad base64 padding".into());
        }
        let mut n: u32 = 0;
        for (i, &c) in chunk.iter().enumerate() {
            let v = if c == b'=' { 0 } else { val(c)? };
            if c == b'=' && i < 2 {
                return Err("bad base64 padding".into());
            }
            n = (n << 6) | v;
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
        if out.len() > MAX_DATA_URI_BYTES {
            return Err("data uri image over cap".into());
        }
    }
    Ok(out)
}

fn percent_decode(s: &str) -> Result<Vec<u8>, String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if i + 2 >= b.len() {
                return Err("bad percent escape".into());
            }
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).map_err(|_| "bad percent escape")?;
            out.push(u8::from_str_radix(hex, 16).map_err(|_| "bad percent escape")?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
        if out.len() > MAX_DATA_URI_BYTES {
            return Err("data uri image over cap".into());
        }
    }
    Ok(out)
}

/// Parse a data: image URI. Only raster image types, size capped.
/// Returns decoded image data. Anything else is refused plainly.
pub fn decode_data_uri(src: &str) -> Result<ImageData, String> {
    let rest = src.strip_prefix("data:").ok_or("not a data uri")?;
    let (meta, payload) = rest.split_once(',').ok_or("data uri missing comma")?;
    let meta_lower = meta.to_ascii_lowercase();
    let mime = meta_lower.split(';').next().unwrap_or("");
    if !matches!(
        mime,
        "image/png" | "image/jpeg" | "image/gif" | "image/webp"
    ) {
        return Err(format!("blocked data uri type {mime}"));
    }
    let bytes = if meta_lower.ends_with(";base64") {
        base64_decode(payload)?
    } else {
        percent_decode(payload)?
    };
    if bytes.len() > MAX_DATA_URI_BYTES {
        return Err("data uri image over cap".into());
    }
    decode(&bytes)
}

/// Resolve an img src against the page address. Data URIs pass through
/// as their own key, http and https resolve like links, relative
/// sources on a local page stay local files. Other schemes blocked.
pub fn resolve_src(base: &str, src: &str) -> Result<String, String> {
    let src = src.trim();
    if src.is_empty() {
        return Err("empty image source".into());
    }
    if src.to_ascii_lowercase().starts_with("data:") {
        // Validate shape now so bad data URIs fail before layout.
        let _ = decode_data_uri(src)?;
        return Ok(src.to_string());
    }
    nav::resolve_href(base, src)
}

fn load_one(resolved: &str) -> Result<ImageData, String> {
    if resolved.to_ascii_lowercase().starts_with("data:") {
        return decode_data_uri(resolved);
    }
    if nav::is_web_url(resolved) {
        let r = crate::net::fetch_bytes(
            resolved,
            MAX_IMAGE_BYTES,
            "image/png,image/jpeg,image/gif,image/webp,*/*;q=0.5",
        )?;
        if r.status >= 400 {
            return Err(format!("HTTP {} for image", r.status));
        }
        return decode(&r.body);
    }
    // Local file. Refuse obvious escapes outside the working tree is
    // the shell's job later; the proof reads what the page names, with
    // the same byte cap, and never executes anything.
    let path = resolved.split(['?', '#']).next().unwrap_or(resolved);
    let meta = std::fs::metadata(path).map_err(|e| format!("image file {path}: {e}"))?;
    if meta.len() > MAX_IMAGE_BYTES as u64 {
        return Err("image file over cap".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("image file {path}: {e}"))?;
    decode(&bytes)
}

/// Walk the document, load every img source once per unique resolved
/// source, and return the per page cache. Failures are recorded, not
/// fatal: layout paints alt placeholders for them.
pub fn load_images(doc: &Element, base: &str) -> ImageCache {
    let mut cache = ImageCache::default();
    let mut sources: Vec<String> = vec![];
    collect_sources(doc, &mut sources);
    for src in sources {
        let key = match resolve_src(base, &src) {
            Ok(k) => k,
            Err(_) => {
                // Key failures by raw src so layout finds the failure.
                if !cache.entries.contains_key(&src) {
                    cache.entries.insert(src.clone(), None);
                    cache.failed += 1;
                }
                continue;
            }
        };
        if cache.entries.contains_key(&key) {
            continue;
        }
        match load_one(&key) {
            Ok(img) => {
                cache.entries.insert(key, Some(Arc::new(img)));
                cache.loaded += 1;
            }
            Err(_) => {
                cache.entries.insert(key, None);
                cache.failed += 1;
            }
        }
    }
    cache
}

fn collect_sources(el: &Element, out: &mut Vec<String>) {
    if el.tag == "img" {
        if let Some(src) = el.attr("src") {
            if !src.trim().is_empty() {
                out.push(src.to_string());
            }
        }
    }
    for child in &el.children {
        if let Node::Element(e) = child {
            collect_sources(e, out);
        }
    }
}

/// Display size decision, mirroring Blood image_fit numbers.
/// css_w/css_h and max_w/max_h are already resolved lengths in px.
/// Intrinsic ratio is kept when only one side is set. Width never
/// exceeds the available width in this proof.
pub fn fit_size(
    intrinsic: Option<(f32, f32)>,
    attr_w: Option<f32>,
    attr_h: Option<f32>,
    css_w: Option<f32>,
    css_h: Option<f32>,
    max_w: Option<f32>,
    max_h: Option<f32>,
    avail: f32,
) -> (f32, f32) {
    let (iw, ih) = intrinsic.unwrap_or((160.0, 90.0));
    let ratio = if ih > 0.0 { iw / ih } else { 1.0 };
    let mut w = css_w.or(attr_w);
    let mut h = css_h.or(attr_h);
    match (w, h) {
        (Some(_), Some(_)) => {}
        (Some(width), None) => h = Some(width / ratio),
        (None, Some(height)) => w = Some(height * ratio),
        (None, None) => {
            w = Some(iw);
            h = Some(ih);
        }
    }
    let mut w = w.unwrap().max(1.0);
    let mut h = h.unwrap().max(1.0);
    // Caps scale down keeping ratio, unless both sides were explicit.
    let explicit_both =
        (css_w.is_some() || attr_w.is_some()) && (css_h.is_some() || attr_h.is_some());
    let cap_w = max_w.unwrap_or(f32::INFINITY).min(avail.max(1.0));
    if w > cap_w {
        if explicit_both {
            w = cap_w;
        } else {
            h *= cap_w / w;
            w = cap_w;
        }
    }
    if let Some(mh) = max_h {
        if h > mh {
            if explicit_both {
                h = mh;
            } else {
                w *= mh / h;
                h = mh;
            }
        }
    }
    (w.max(1.0), h.max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    // 4x3 lime fixtures generated for this proof.
    const PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAADCAIAAAA7ljmRAAAAFElEQVR4nGM88TGTAQaYGJAACgcAT+UCKIUpNrUAAAAASUVORK5CYII=";
    const JPG_B64: &str = "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAADAAQDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD1WiiiviTnP//Z";
    const GIF_B64: &str = "R0lGODdhBAADAIEAAMjxaQAAAAAAAAAAACwAAAAABAADAAAICAABCBxIUGBAADs=";
    const WEBP_B64: &str =
        "UklGRjYAAABXRUJQVlA4ICoAAABwAQCdASoEAAMAAUAmJaACdAF1AAD++UMf/1lf//Mr//5lf8YCMJpI7AA=";

    #[test]
    fn decodes_png_jpeg_gif_webp() {
        for (b64, mime) in [
            (PNG_B64, "image/png"),
            (JPG_B64, "image/jpeg"),
            (GIF_B64, "image/gif"),
            (WEBP_B64, "image/webp"),
        ] {
            let bytes = base64_decode(b64).unwrap();
            let img = decode(&bytes).unwrap();
            assert_eq!((img.width, img.height), (4, 3), "{mime}");
            assert_eq!(img.mime, mime);
            assert_eq!(img.rgba.len(), 4 * 3 * 4);
        }
    }

    #[test]
    fn data_uri_rules() {
        let ok = format!("data:image/png;base64,{PNG_B64}");
        assert_eq!(decode_data_uri(&ok).unwrap().width, 4);
        assert!(decode_data_uri("data:text/html;base64,SGVsbG8=").is_err());
        assert!(decode_data_uri("data:image/svg+xml,<svg/>").is_err());
        assert!(decode_data_uri("data:image/png;base64,!!!").is_err());
        assert!(resolve_src("https://example.com/", &ok).is_ok());
        assert!(resolve_src("https://example.com/", "javascript:alert(1)").is_err());
        assert_eq!(
            resolve_src("https://example.com/a/page", "../img.png").unwrap(),
            "https://example.com/img.png"
        );
        assert_eq!(
            resolve_src("examples/page.html", "assets/x.png").unwrap(),
            "examples/assets/x.png"
        );
    }

    #[test]
    fn broken_and_caps_do_not_panic() {
        assert!(decode(b"not an image at all").is_err());
        assert!(decode(&[]).is_err());
        assert!(decode(&vec![0u8; MAX_IMAGE_BYTES + 1]).is_err());
    }

    #[test]
    fn fit_size_ratio_and_caps() {
        // Intrinsic only.
        assert_eq!(
            fit_size(
                Some((240.0, 160.0)),
                None,
                None,
                None,
                None,
                None,
                None,
                800.0
            ),
            (240.0, 160.0)
        );
        // CSS width keeps ratio.
        assert_eq!(
            fit_size(
                Some((240.0, 160.0)),
                None,
                None,
                Some(120.0),
                None,
                None,
                None,
                800.0
            ),
            (120.0, 80.0)
        );
        // Attr height keeps ratio.
        assert_eq!(
            fit_size(
                Some((240.0, 160.0)),
                None,
                Some(80.0),
                None,
                None,
                None,
                None,
                800.0
            ),
            (120.0, 80.0)
        );
        // Max width scales down.
        assert_eq!(
            fit_size(
                Some((240.0, 160.0)),
                None,
                None,
                None,
                None,
                Some(60.0),
                None,
                800.0
            ),
            (60.0, 40.0)
        );
        // Available width caps.
        assert_eq!(
            fit_size(
                Some((240.0, 160.0)),
                None,
                None,
                None,
                None,
                None,
                None,
                120.0
            ),
            (120.0, 80.0)
        );
        // Broken image placeholder default.
        assert_eq!(
            fit_size(None, None, None, None, None, None, None, 800.0),
            (160.0, 90.0)
        );
        // Both explicit sides kept, then capped by avail on width only.
        assert_eq!(
            fit_size(
                Some((240.0, 160.0)),
                Some(400.0),
                Some(100.0),
                None,
                None,
                None,
                None,
                200.0
            ),
            (200.0, 100.0)
        );
    }

    #[test]
    fn cache_loads_local_once_and_records_failures() {
        let doc = crate::html::parse(
            "<body><img src=\"assets/vein-mark.png\" alt=\"mark\">\
             <img src=\"assets/vein-mark.png\" alt=\"again\">\
             <img src=\"assets/missing.png\" alt=\"gone\">\
             <img src=\"javascript:alert(1)\" alt=\"blocked\"></body>",
        );
        let cache = load_images(&doc, "examples/images-flex.html");
        assert_eq!(
            cache.loaded,
            1,
            "same source fetched once: {:?}",
            cache.entries.keys().collect::<Vec<_>>()
        );
        assert_eq!(cache.failed, 2);
        let img = cache
            .get("examples/assets/vein-mark.png")
            .unwrap()
            .as_ref()
            .unwrap();
        assert_eq!((img.width, img.height), (240, 160));
    }
}
