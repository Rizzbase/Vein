//! OS window slice 0.0.5: real window via minifb, software raster of
//! the box tree, text via fontdue and a system font. Chrome carries
//! back, forward, reload and an editable address bar. Links carry
//! rects from layout: hover highlights and shows the target, click
//! navigates. Loading paints before the blocking fetch; DNS, TLS and
//! HTTP errors land as plain status or an error page, never a crash.
//! Headless proof renders the same framebuffer to PPM.
use crate::dom::Element;
use crate::image::{load_images, ImageCache};
use crate::layout::{layout, layout_with_images, BoxNode, LinkRect};
use crate::nav::{self, History};

pub const CHROME_H: f32 = 84.0;

pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>, // 0x00RRGGBB
}

impl Frame {
    pub fn new(w: usize, h: usize, bg: u32) -> Frame {
        Frame {
            w,
            h,
            px: vec![bg; w * h],
        }
    }
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        for yy in y.max(0)..(y + h).min(self.h as i32) {
            for xx in x.max(0)..(x + w).min(self.w as i32) {
                self.px[yy as usize * self.w + xx as usize] = color;
            }
        }
    }
    pub fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.fill_rect(x, y, w, 2, color);
        self.fill_rect(x, y + h - 2, w, 2, color);
        self.fill_rect(x, y, 2, h, color);
        self.fill_rect(x + w - 2, y, 2, h, color);
    }
    pub fn blend(&mut self, x: i32, y: i32, color: u32, alpha: u8) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let i = y as usize * self.w + x as usize;
        let dst = self.px[i];
        let a = alpha as u32;
        let mix = |s: u32, d: u32| (s * a + d * (255 - a)) / 255;
        self.px[i] = (mix((color >> 16) & 255, (dst >> 16) & 255) << 16)
            | (mix((color >> 8) & 255, (dst >> 8) & 255) << 8)
            | mix(color & 255, dst & 255);
    }
    pub fn to_ppm(&self) -> Vec<u8> {
        let mut out = format!("P6\n{} {}\n255\n", self.w, self.h).into_bytes();
        for p in &self.px {
            out.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
        out
    }
}

pub fn parse_color(s: &str) -> Option<u32> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 {
            return u32::from_str_radix(hex, 16).ok();
        }
        if hex.len() == 3 {
            let v = u32::from_str_radix(hex, 16).ok()?;
            let (r, g, b) = ((v >> 8) & 15, (v >> 4) & 15, v & 15);
            return Some((r * 17) << 16 | (g * 17) << 8 | b * 17);
        }
        return None;
    }
    Some(match s.to_ascii_lowercase().as_str() {
        "black" => 0x000000,
        "white" => 0xffffff,
        "red" => 0xff0000,
        "green" => 0x008000,
        "blue" => 0x0000ff,
        "gray" | "grey" => 0x808080,
        "lime" => 0x00ff00,
        "yellow" => 0xffff00,
        "orange" => 0xffa500,
        "purple" => 0x800080,
        "pink" => 0xffc0cb,
        "brown" => 0xa52a2a,
        _ => return None,
    })
}

fn load_font() -> Option<fontdue::Font> {
    for path in [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(font) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) {
                return Some(font);
            }
        }
    }
    None
}

pub fn paint(root: &BoxNode, w: usize, h: usize, scroll: f32) -> Frame {
    let bg = root
        .style
        .get("background")
        .and_then(|s| parse_color(s))
        .unwrap_or(0xffffff);
    let mut frame = Frame::new(w, h, bg);
    let font = load_font();
    paint_box(&mut frame, root, -scroll, font.as_ref(), None);
    frame
}

fn paint_box(
    frame: &mut Frame,
    b: &BoxNode,
    dy: f32,
    font: Option<&fontdue::Font>,
    hover: Option<&LinkRect>,
) {
    if let Some(bg) = b
        .style
        .get("background")
        .or_else(|| b.style.get("background-color"))
        .and_then(|s| parse_color(s))
    {
        frame.fill_rect(b.x as i32, (b.y + dy) as i32, b.w as i32, b.h as i32, bg);
    }
    if let Some(img) = &b.image {
        paint_image(frame, b, img, dy, font);
    }
    if let Some(hov) = hover {
        for l in &b.links {
            if l.href == hov.href && (l.x - hov.x).abs() < 0.5 && (l.y - hov.y).abs() < 0.5 {
                frame.fill_rect(
                    l.x as i32 - 2,
                    (l.y + dy) as i32,
                    l.w as i32 + 4,
                    l.h as i32,
                    0xfff3b0,
                );
            }
        }
    }
    if !b.spans.is_empty() {
        for sp in &b.spans {
            let color = parse_color(&sp.color).unwrap_or(0x111111);
            draw_text(
                frame,
                &sp.text,
                sp.x,
                sp.y + dy + sp.font,
                sp.font,
                color,
                font,
            );
            if sp.href.is_some() {
                let w = sp.w;
                frame.fill_rect(
                    sp.x as i32,
                    (sp.y + dy + sp.font + 3.0) as i32,
                    w as i32,
                    1,
                    color,
                );
            }
        }
    } else if b.image.is_none() && b.children.iter().all(|c| c.image.is_none()) {
        if let Some(text) = &b.text {
            let color = b
                .style
                .get("color")
                .and_then(|s| parse_color(s))
                .unwrap_or(0x111111);
            let size = crate::css::px(b.style.get("font-size"), 16.0);
            for (i, line) in text.lines().enumerate() {
                let baseline = b.y + dy + size + i as f32 * size * 1.35;
                draw_text(frame, line, b.x, baseline, size, color, font);
            }
        }
    }
    for child in &b.children {
        paint_box(frame, child, dy, font, hover);
    }
}

/// Scaled image paint, nearest neighbour, alpha blended. Broken
/// images paint a placeholder box with alt text. Hover over a linked
/// image is handled by the link rect highlight in paint_box order:
/// image first, then the caller stroke below via hover rects.
fn paint_image(
    frame: &mut Frame,
    b: &BoxNode,
    img: &crate::layout::ImageBox,
    dy: f32,
    font: Option<&fontdue::Font>,
) {
    let x0 = b.x as i32;
    let y0 = (b.y + dy) as i32;
    let w = b.w as i32;
    let h = b.h as i32;
    match &img.data {
        Some(data) => {
            for yy in 0..h {
                let sy = ((yy as f32 / b.h.max(1.0)) * data.height as f32) as u32;
                let sy = sy.min(data.height - 1);
                for xx in 0..w {
                    let sx = ((xx as f32 / b.w.max(1.0)) * data.width as f32) as u32;
                    let sx = sx.min(data.width - 1);
                    let i = ((sy * data.width + sx) * 4) as usize;
                    let (r, g, bl, a) = (
                        data.rgba[i] as u32,
                        data.rgba[i + 1] as u32,
                        data.rgba[i + 2] as u32,
                        data.rgba[i + 3],
                    );
                    if a == 255 {
                        let (px, py) = (x0 + xx, y0 + yy);
                        if px >= 0 && py >= 0 && px < frame.w as i32 && py < frame.h as i32 {
                            frame.px[py as usize * frame.w + px as usize] =
                                (r << 16) | (g << 8) | bl;
                        }
                    } else if a > 0 {
                        frame.blend(x0 + xx, y0 + yy, (r << 16) | (g << 8) | bl, a);
                    }
                }
            }
        }
        None => {
            frame.fill_rect(x0, y0, w, h, 0xf0f0f0);
            frame.stroke_rect(x0, y0, w, h, 0x999999);
            let label = if img.alt.is_empty() {
                "[image]".to_string()
            } else {
                img.alt.clone()
            };
            let max_chars = ((b.w - 12.0) / 7.0).max(4.0) as usize;
            let shown: String = label.chars().take(max_chars).collect();
            draw_text(
                frame,
                &shown,
                b.x + 6.0,
                b.y + dy + 20.0,
                13.0,
                0x555555,
                font,
            );
        }
    }
}

fn draw_text(
    frame: &mut Frame,
    text: &str,
    x: f32,
    baseline: f32,
    size: f32,
    color: u32,
    font: Option<&fontdue::Font>,
) {
    let Some(font) = font else {
        frame.fill_rect(
            x as i32,
            (baseline - size * 0.7) as i32,
            (text.len() as f32 * size * 0.5) as i32,
            (size * 0.7) as i32,
            color,
        );
        return;
    };
    let mut cx = x;
    for ch in text.chars() {
        let (metrics, bitmap) = font.rasterize(ch, size);
        let gx = cx as i32 + metrics.xmin;
        let gy = baseline as i32 - metrics.height as i32 - metrics.ymin;
        for row in 0..metrics.height {
            for col in 0..metrics.width {
                let alpha = bitmap[row * metrics.width + col];
                if alpha > 0 {
                    frame.blend(gx + col as i32, gy + row as i32, color, alpha);
                }
            }
        }
        cx += metrics.advance_width;
    }
}

// ---------- Browser state ----------

pub struct Page {
    pub url: String,
    pub title: String,
    pub doc: Element,
    pub root: BoxNode,
    pub images: ImageCache,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pending {
    Push(String),
    Back,
    Forward,
    Reload,
}

pub struct Browser {
    pub history: History,
    pub page: Option<Page>,
    pub status: String,
    pub editing: Option<String>,
    pub select_all: bool,
    pub scroll: f32,
    pub pending: Option<Pending>,
    pub hover: Option<LinkRect>,
}

pub fn back_rect() -> (f32, f32, f32, f32) {
    (10.0, 12.0, 36.0, 36.0)
}
pub fn forward_rect() -> (f32, f32, f32, f32) {
    (52.0, 12.0, 36.0, 36.0)
}
pub fn reload_rect() -> (f32, f32, f32, f32) {
    (94.0, 12.0, 36.0, 36.0)
}
pub fn address_rect(w: usize) -> (f32, f32, f32, f32) {
    (138.0, 12.0, (w as f32 - 150.0).max(80.0), 36.0)
}
fn in_rect(r: (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

impl Browser {
    pub fn new(start: &str) -> Browser {
        Browser {
            history: History::new(start),
            page: None,
            status: format!("Loading {start}"),
            editing: None,
            select_all: false,
            scroll: 0.0,
            pending: Some(Pending::Reload),
            hover: None,
        }
    }
    pub fn current_url(&self) -> &str {
        self.history.current()
    }
    pub fn queue_push(&mut self, target: String) {
        // Fragment only: same page, plain status, no reload.
        let cur = self
            .current_url()
            .split('#')
            .next()
            .unwrap_or("")
            .to_string();
        if target.split('#').next() == Some(cur.as_str()) && target.contains('#') {
            self.status = format!("Same page anchor: {target} (anchor scrolling not built yet)");
            return;
        }
        self.status = format!("Loading {target}");
        self.pending = Some(Pending::Push(target));
        self.editing = None;
    }
    pub fn queue_back(&mut self) {
        if self.history.can_back() {
            self.status = "Loading previous page".into();
            self.pending = Some(Pending::Back);
        } else {
            self.status = "No previous page".into();
        }
    }
    pub fn queue_forward(&mut self) {
        if self.history.can_forward() {
            self.status = "Loading next page".into();
            self.pending = Some(Pending::Forward);
        } else {
            self.status = "No next page".into();
        }
    }
    pub fn queue_reload(&mut self) {
        self.status = format!("Reloading {}", self.current_url());
        self.pending = Some(Pending::Reload);
    }
    pub fn focus_address(&mut self) {
        self.editing = Some(self.current_url().to_string());
        self.select_all = true;
        self.status = "Type an address, Enter opens it, Escape cancels".into();
    }
    pub fn cancel_edit(&mut self) {
        self.editing = None;
        self.select_all = false;
        self.status = self
            .page
            .as_ref()
            .map(|p| p.title.clone())
            .unwrap_or_default();
    }
    pub fn type_char(&mut self, ch: char) {
        if let Some(text) = &mut self.editing {
            if self.select_all {
                text.clear();
                self.select_all = false;
            }
            if !ch.is_control() {
                text.push(ch);
            }
        }
    }
    pub fn backspace(&mut self) {
        if let Some(text) = &mut self.editing {
            if self.select_all {
                text.clear();
                self.select_all = false;
            } else {
                text.pop();
            }
        }
    }
    pub fn submit_address(&mut self) {
        let Some(text) = self.editing.clone() else {
            return;
        };
        match nav::parse_address(&text) {
            Ok(target) => self.queue_push(target),
            Err(e) => {
                self.status = e;
            }
        }
    }
    /// Click in window coordinates. Returns true if state changed.
    pub fn click(&mut self, x: f32, y: f32, w: usize) -> bool {
        if in_rect(back_rect(), x, y) {
            self.queue_back();
            return true;
        }
        if in_rect(forward_rect(), x, y) {
            self.queue_forward();
            return true;
        }
        if in_rect(reload_rect(), x, y) {
            self.queue_reload();
            return true;
        }
        if in_rect(address_rect(w), x, y) {
            self.focus_address();
            return true;
        }
        if y < CHROME_H {
            return false;
        }
        self.editing = None;
        let Some(page) = &self.page else { return false };
        let py = y - CHROME_H + self.scroll;
        if let Some(link) = page.root.link_at(x, py) {
            match nav::resolve_href(&page.url, &link.href) {
                Ok(target) => self.queue_push(target),
                Err(e) => self.status = e,
            }
            return true;
        }
        false
    }
    pub fn update_hover(&mut self, x: f32, y: f32) {
        self.hover = if y >= CHROME_H {
            self.page
                .as_ref()
                .and_then(|p| p.root.link_at(x, y - CHROME_H + self.scroll))
        } else {
            None
        };
    }
    pub fn relayout(&mut self, width: usize) {
        if let Some(page) = &mut self.page {
            page.root = layout_with_images(&page.doc, width as f32, &page.url, &page.images);
        }
    }
    /// Perform the pending navigation. Blocking fetch; caller paints
    /// the loading state first. Errors keep the current page.
    pub fn perform_pending(&mut self, width: usize) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let (target, mode) = match &pending {
            Pending::Push(t) => (t.clone(), "push"),
            Pending::Back => match self.history.back_target() {
                Some(t) => (t, "back"),
                None => return,
            },
            Pending::Forward => match self.history.forward_target() {
                Some(t) => (t, "forward"),
                None => return,
            },
            Pending::Reload => (self.current_url().to_string(), "reload"),
        };
        match load_page(&target, width) {
            Ok(page) => {
                let landed = page.url.clone();
                match mode {
                    "push" => self.history.push(&landed),
                    "back" => {
                        self.history.move_back();
                        self.history.replace_current(&landed);
                    }
                    "forward" => {
                        self.history.move_forward();
                        self.history.replace_current(&landed);
                    }
                    _ => self.history.replace_current(&landed),
                }
                self.status = if page.images.loaded + page.images.failed > 0 {
                    format!("{} | {}", page.title, page.images.summary())
                } else {
                    page.title.clone()
                };
                self.page = Some(page);
                self.scroll = 0.0;
                self.hover = None;
            }
            Err(e) => {
                if self.page.is_none() {
                    // First load failed: error page at the target so the
                    // window still shows something honest.
                    let doc = error_doc(&target, &e);
                    let root = layout(&doc, width as f32);
                    self.page = Some(Page {
                        url: target.clone(),
                        title: "Could not load page".into(),
                        doc,
                        root,
                        images: ImageCache::default(),
                    });
                }
                self.status = e;
            }
        }
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn error_doc(url: &str, message: &str) -> Element {
    crate::html::parse(&format!(
        "<html><head><title>Could not load page</title></head><body>\
         <h1>Could not load page</h1><p>{}</p><p>{}</p>\
         <p>Check the address, then reload. Vein did not crash and sent no cookies.</p>\
         </body></html>",
        esc(url),
        esc(message)
    ))
}

pub fn load_page(target: &str, width: usize) -> Result<Page, String> {
    if nav::is_web_url(target) {
        let r = crate::net::fetch(target).map_err(|e| format!("Could not load {target}: {e}"))?;
        if r.status >= 400 {
            let message = format!("HTTP {} from {}", r.status, r.final_url.display());
            let doc = error_doc(&r.final_url.display(), &message);
            let root = layout(&doc, width as f32);
            return Ok(Page {
                url: r.final_url.display(),
                title: format!("HTTP {}", r.status),
                doc,
                root,
                images: ImageCache::default(),
            });
        }
        let doc = crate::html::parse(&r.body);
        let title = doc
            .find("title")
            .map(|t| t.text())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| r.final_url.display());
        let url = r.final_url.display();
        let images = load_images(&doc, &url);
        let root = layout_with_images(&doc, width as f32, &url, &images);
        Ok(Page {
            url,
            title,
            doc,
            root,
            images,
        })
    } else {
        let path = target.split('#').next().unwrap_or(target);
        let source = std::fs::read_to_string(path)
            .map_err(|e| format!("Could not open local file {path}: {e}"))?;
        let doc = crate::html::parse(&source);
        let title = doc
            .find("title")
            .map(|t| t.text())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| target.to_string());
        let images = load_images(&doc, target);
        let root = layout_with_images(&doc, width as f32, target, &images);
        Ok(Page {
            url: target.to_string(),
            title,
            doc,
            root,
            images,
        })
    }
}

// ---------- Chrome paint ----------

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
    }
}

pub fn paint_browser(browser: &Browser, w: usize, h: usize) -> Frame {
    let mut frame = Frame::new(w, h, 0xffffff);
    let font = load_font();
    if let Some(page) = &browser.page {
        let bg = page
            .root
            .style
            .get("background")
            .and_then(|s| parse_color(s))
            .unwrap_or(0xffffff);
        frame.fill_rect(0, CHROME_H as i32, w as i32, h as i32, bg);
        paint_box(
            &mut frame,
            &page.root,
            CHROME_H - browser.scroll,
            font.as_ref(),
            browser.hover.as_ref(),
        );
    } else {
        draw_text(
            &mut frame,
            "Loading…",
            24.0,
            CHROME_H + 48.0,
            20.0,
            0x333333,
            font.as_ref(),
        );
    }
    // Chrome over the page top.
    frame.fill_rect(0, 0, w as i32, CHROME_H as i32, 0x0a0a0b);
    let btn = |frame: &mut Frame, r: (f32, f32, f32, f32), glyph: &str, enabled: bool| {
        frame.fill_rect(r.0 as i32, r.1 as i32, r.2 as i32, r.3 as i32, 0x1c1c1f);
        let color = if enabled { 0xf4f4f2 } else { 0x52525b };
        draw_text(
            frame,
            glyph,
            r.0 + 9.0,
            r.1 + 26.0,
            20.0,
            color,
            font.as_ref(),
        );
    };
    btn(&mut frame, back_rect(), "←", browser.history.can_back());
    btn(
        &mut frame,
        forward_rect(),
        "→",
        browser.history.can_forward(),
    );
    btn(&mut frame, reload_rect(), "↻", true);
    let ar = address_rect(w);
    frame.fill_rect(ar.0 as i32, ar.1 as i32, ar.2 as i32, ar.3 as i32, 0x1c1c1f);
    if browser.editing.is_some() {
        frame.stroke_rect(ar.0 as i32, ar.1 as i32, ar.2 as i32, ar.3 as i32, 0xc8f169);
    }
    let address_text = match &browser.editing {
        Some(t) if browser.select_all => t.clone(),
        Some(t) => format!("{t}|"),
        None => browser.current_url().to_string(),
    };
    let max_chars = ((ar.2 - 24.0) / 8.0).max(8.0) as usize;
    draw_text(
        &mut frame,
        &truncate(&address_text, max_chars),
        ar.0 + 14.0,
        ar.1 + 24.0,
        15.0,
        0xc8f169,
        font.as_ref(),
    );
    let status = if browser.pending.is_some() {
        browser.status.clone()
    } else if let Some(hov) = &browser.hover {
        match browser
            .page
            .as_ref()
            .map(|p| nav::resolve_href(&p.url, &hov.href))
        {
            Some(Ok(t)) => t,
            Some(Err(e)) => e,
            None => browser.status.clone(),
        }
    } else {
        browser.status.clone()
    };
    let max_status = ((w as f32 - 24.0) / 7.5).max(8.0) as usize;
    draw_text(
        &mut frame,
        &truncate(&status, max_status),
        12.0,
        72.0,
        13.0,
        0xa1a1aa,
        font.as_ref(),
    );
    frame
}

// ---------- OS window loop ----------

struct CharQueue(std::rc::Rc<std::cell::RefCell<Vec<char>>>);
impl minifb::InputCallback for CharQueue {
    fn add_char(&mut self, uni_char: u32) {
        if let Some(ch) = char::from_u32(uni_char) {
            self.0.borrow_mut().push(ch);
        }
    }
}

/// Open a real OS window on a start address or local file. Blocks
/// until closed. `seconds` auto closes, for headless proof runs.
pub fn run(start: &str, seconds: Option<f32>) -> Result<(), String> {
    let mut width = 900usize;
    let mut height = 700usize;
    let mut opts = minifb::WindowOptions::default();
    opts.resize = true;
    let mut win = minifb::Window::new("Vein", width, height, opts)
        .map_err(|e| format!("cannot open OS window (display?): {e:?}"))?;
    win.set_target_fps(60);
    let chars = std::rc::Rc::new(std::cell::RefCell::new(Vec::<char>::new()));
    win.set_input_callback(Box::new(CharQueue(chars.clone())));
    let mut browser = Browser::new(start);
    let started = std::time::Instant::now();
    let mut prev_mouse_down = false;
    let mut pending_painted = false;
    let mut last_title = String::new();
    while win.is_open() {
        if let Some(limit) = seconds {
            if started.elapsed().as_secs_f32() >= limit {
                break;
            }
        }
        let (w, h) = win.get_size();
        if w != width || h != height {
            width = w.max(320);
            height = h.max(240);
            browser.relayout(width);
        }
        let ctrl =
            win.is_key_down(minifb::Key::LeftCtrl) || win.is_key_down(minifb::Key::RightCtrl);
        let alt = win.is_key_down(minifb::Key::LeftAlt) || win.is_key_down(minifb::Key::RightAlt);
        if win.is_key_pressed(minifb::Key::Escape, minifb::KeyRepeat::No) {
            if browser.editing.is_some() {
                browser.cancel_edit();
            } else {
                break;
            }
        }
        if ctrl && win.is_key_pressed(minifb::Key::L, minifb::KeyRepeat::No) {
            browser.focus_address();
        }
        if (ctrl && win.is_key_pressed(minifb::Key::R, minifb::KeyRepeat::No))
            || win.is_key_pressed(minifb::Key::F5, minifb::KeyRepeat::No)
        {
            browser.queue_reload();
        }
        if alt && win.is_key_pressed(minifb::Key::Left, minifb::KeyRepeat::No) {
            browser.queue_back();
        }
        if alt && win.is_key_pressed(minifb::Key::Right, minifb::KeyRepeat::No) {
            browser.queue_forward();
        }
        if browser.editing.is_some() {
            for ch in chars.borrow_mut().drain(..) {
                browser.type_char(ch);
            }
            if win.is_key_pressed(minifb::Key::Backspace, minifb::KeyRepeat::Yes) {
                browser.backspace();
            }
            if win.is_key_pressed(minifb::Key::Enter, minifb::KeyRepeat::No)
                || win.is_key_pressed(minifb::Key::NumPadEnter, minifb::KeyRepeat::No)
            {
                browser.submit_address();
            }
        } else {
            chars.borrow_mut().clear();
            if let Some((_, wheel)) = win.get_scroll_wheel() {
                browser.scroll -= wheel * 40.0;
            }
            if win.is_key_down(minifb::Key::Down) {
                browser.scroll += 12.0;
            }
            if win.is_key_down(minifb::Key::Up) {
                browser.scroll -= 12.0;
            }
            if win.is_key_pressed(minifb::Key::PageDown, minifb::KeyRepeat::No) {
                browser.scroll += height as f32 - CHROME_H;
            }
            if win.is_key_pressed(minifb::Key::PageUp, minifb::KeyRepeat::No) {
                browser.scroll -= height as f32 - CHROME_H;
            }
        }
        if let Some((mx, my)) = win.get_mouse_pos(minifb::MouseMode::Clamp) {
            browser.update_hover(mx, my);
            let down = win.get_mouse_down(minifb::MouseButton::Left);
            if down && !prev_mouse_down {
                browser.click(mx, my, width);
            }
            prev_mouse_down = down;
            let cursor = if browser.hover.is_some()
                || in_rect(back_rect(), mx, my)
                || in_rect(forward_rect(), mx, my)
                || in_rect(reload_rect(), mx, my)
            {
                minifb::CursorStyle::OpenHand
            } else if in_rect(address_rect(width), mx, my) {
                minifb::CursorStyle::Ibeam
            } else {
                minifb::CursorStyle::Arrow
            };
            win.set_cursor_style(cursor);
        }
        let page_h = browser.page.as_ref().map(|p| p.root.h).unwrap_or(0.0);
        let max_scroll = (page_h - (height as f32 - CHROME_H)).max(0.0);
        browser.scroll = browser.scroll.clamp(0.0, max_scroll);
        let frame = paint_browser(&browser, width, height);
        win.update_with_buffer(&frame.px, width, height)
            .map_err(|e| format!("window update: {e}"))?;
        let title = browser
            .page
            .as_ref()
            .map(|p| format!("{} - Vein", p.title))
            .unwrap_or_else(|| "Vein".into());
        if title != last_title {
            win.set_title(&title);
            last_title = title;
        }
        // Loading state painted at least once before blocking fetch.
        if browser.pending.is_some() {
            if pending_painted {
                browser.perform_pending(width);
                pending_painted = false;
            } else {
                pending_painted = true;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn color_parse() {
        assert_eq!(parse_color("#c8f169"), Some(0xc8f169));
        assert_eq!(parse_color("#fff"), Some(0xffffff));
        assert_eq!(parse_color("red"), Some(0xff0000));
        assert_eq!(parse_color("nope"), None);
    }
    #[test]
    fn paint_framebuffer_has_text_pixels() {
        let doc = crate::html::parse(
            "<body><h1>Vein window</h1><p>Hello framebuffer world, this paints.</p></body>",
        );
        let root = layout(&doc, 800.0);
        let frame = paint(&root, 800, 400, 0.0);
        let dark = frame.px.iter().filter(|&&p| p < 0x444444).count();
        assert!(dark > 200, "expected glyph pixels, got {dark}");
        let ppm = frame.to_ppm();
        assert!(ppm.starts_with(b"P6\n800 400\n255\n"));
    }
    #[test]
    fn scroll_shifts_paint() {
        let doc = crate::html::parse("<body><h1>Top</h1><p>Below the fold text here.</p></body>");
        let root = layout(&doc, 800.0);
        let a = paint(&root, 800, 200, 0.0);
        let b = paint(&root, 800, 200, 60.0);
        assert_ne!(a.px, b.px);
    }
    #[test]
    fn browser_click_link_and_history() {
        // Local files so the test needs no network.
        let dir = std::env::temp_dir().join("vein_nav_test");
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.html");
        let b = dir.join("b.html");
        std::fs::write(
            &a,
            "<body><h1>A</h1><p>Go <a href=\"b.html\">to page B</a> now.</p></body>",
        )
        .unwrap();
        std::fs::write(
            &b,
            "<body><h1>B</h1><p>Back <a href=\"a.html\">to page A</a>.</p></body>",
        )
        .unwrap();
        let a_path = a.to_string_lossy().to_string();
        let mut browser = Browser::new(&a_path);
        browser.perform_pending(800);
        assert!(browser.page.is_some());
        let link = browser.page.as_ref().unwrap().root.all_links()[0].clone();
        assert!(browser.click(link.x + 2.0, CHROME_H + link.y + 2.0, 800));
        assert!(matches!(browser.pending, Some(Pending::Push(_))));
        browser.perform_pending(800);
        assert!(browser.current_url().ends_with("b.html"));
        assert!(browser.history.can_back());
        browser.queue_back();
        browser.perform_pending(800);
        assert!(browser.current_url().ends_with("a.html"));
        assert!(browser.history.can_forward());
        browser.queue_forward();
        browser.perform_pending(800);
        assert!(browser.current_url().ends_with("b.html"));
    }
    #[test]
    fn browser_blocked_link_and_address() {
        let mut browser = Browser::new("examples/nav.html");
        browser.perform_pending(800);
        // Address bar: bare domain, search text, blocked scheme.
        browser.focus_address();
        browser.editing = Some("example.com".into());
        browser.select_all = false;
        browser.submit_address();
        assert_eq!(
            browser.pending,
            Some(Pending::Push("https://example.com/".into()))
        );
        browser.pending = None;
        browser.focus_address();
        browser.editing = Some("how do browsers work".into());
        browser.select_all = false;
        browser.submit_address();
        assert!(browser.pending.is_none());
        assert!(browser.status.contains("no search"));
        browser.focus_address();
        browser.editing = Some("javascript:alert(1)".into());
        browser.select_all = false;
        browser.submit_address();
        assert!(browser.status.contains("Blocked"));
    }
    #[test]
    fn image_and_flex_paint_pixels() {
        let mut browser = Browser::new("examples/images-flex.html");
        browser.perform_pending(900);
        let page = browser.page.as_ref().unwrap();
        assert!(page.images.loaded >= 4, "{}", page.images.summary());
        assert!(page.images.failed >= 1, "broken image recorded");
        let images = page.root.all_images();
        assert!(images.iter().filter(|i| i.loaded).count() >= 4);
        let frame = paint_browser(&browser, 900, 700);
        // Lime mark pixels from the PNG should be on screen.
        let lime = frame.px.iter().filter(|&&p| p == 0xc8f169).count();
        assert!(lime > 500, "image lime pixels {lime}");
    }
    #[test]
    fn chrome_paint_has_address_and_buttons() {
        let mut browser = Browser::new("examples/nav.html");
        browser.perform_pending(900);
        let frame = paint_browser(&browser, 900, 700);
        // Chrome bar is dark, page below is not all dark.
        assert_eq!(frame.px[5 * 900 + 5], 0x0a0a0b);
        let lime = frame.px.iter().filter(|&&p| p == 0xc8f169).count();
        assert!(lime > 20, "address text pixels {lime}");
    }
}
