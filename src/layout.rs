//! Layout proof 0.0.5: block boxes, inline text runs with link rects,
//! replaced image boxes, and a flex basics subset.
//!
//! Flex subset, honestly: row and column direction, wrap, gap,
//! justify-content start center end space-between space-around
//! space-evenly, align-items start center end stretch, flex-grow,
//! flex-shrink, flex-basis, flex shorthand, order, min and max width
//! clamps. No align-content, baseline, align-self, or intrinsic
//! sizing perfection: shrink to fit width is an estimate from
//! measured text and children. Blood owns the numeric distribution
//! decisions in vein.blood (grow share, shrink amount, justify and
//! align offsets, image fit); this Rust mirror runs the tree walk.

use crate::css::{length, parse as parse_css, px, sides, style_for_ancestors, Rule};
use crate::dom::{Element, Node};
use crate::image::{fit_size, resolve_src, ImageCache, SharedImage};
use std::collections::BTreeMap;
use std::sync::OnceLock;

fn measure_font() -> Option<&'static fontdue::Font> {
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    FONT.get_or_init(|| {
        for path in [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
        ] {
            if let Ok(bytes) = std::fs::read(path) {
                if let Ok(f) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) {
                    return Some(f);
                }
            }
        }
        None
    })
    .as_ref()
}

/// Real glyph advance width when a system font exists, Blood estimate
/// (0.55em per char) as the honest fallback.
pub fn measure_text(text: &str, font: f32) -> f32 {
    match measure_font() {
        Some(f) => text.chars().map(|c| f.metrics(c, font).advance_width).sum(),
        None => text.chars().count() as f32 * font * 0.55,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub href: String,
    pub text: String,
}
impl LinkRect {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Debug, Clone)]
pub struct TextSpan {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub text: String,
    pub color: String,
    pub font: f32,
    pub href: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ImageBox {
    pub src: String,
    pub alt: String,
    /// None means broken, blocked or not loaded: paint alt placeholder.
    pub data: Option<SharedImage>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub src: String,
    pub alt: String,
    pub loaded: bool,
}

#[derive(Debug, Clone)]
pub struct BoxNode {
    pub tag: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub style: BTreeMap<String, String>,
    pub text: Option<String>,
    pub spans: Vec<TextSpan>,
    pub links: Vec<LinkRect>,
    pub image: Option<ImageBox>,
    pub children: Vec<BoxNode>,
}
impl BoxNode {
    fn leaf(tag: &str, x: f32, y: f32, w: f32, h: f32, style: BTreeMap<String, String>) -> BoxNode {
        BoxNode {
            tag: tag.into(),
            x,
            y,
            w,
            h,
            style,
            text: None,
            spans: vec![],
            links: vec![],
            image: None,
            children: vec![],
        }
    }
    pub fn all_links(&self) -> Vec<LinkRect> {
        let mut out = self.links.clone();
        for c in &self.children {
            out.extend(c.all_links());
        }
        out
    }
    pub fn link_at(&self, px: f32, py: f32) -> Option<LinkRect> {
        self.all_links()
            .into_iter()
            .filter(|l| l.contains(px, py))
            .min_by(|a, b| (a.w * a.h).partial_cmp(&(b.w * b.h)).unwrap())
    }
    pub fn all_images(&self) -> Vec<ImageRect> {
        let mut out = vec![];
        if let Some(img) = &self.image {
            out.push(ImageRect {
                x: self.x,
                y: self.y,
                w: self.w,
                h: self.h,
                src: img.src.clone(),
                alt: img.alt.clone(),
                loaded: img.data.is_some(),
            });
        }
        for c in &self.children {
            out.extend(c.all_images());
        }
        out
    }
    fn shift(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
        for s in &mut self.spans {
            s.x += dx;
            s.y += dy;
        }
        for l in &mut self.links {
            l.x += dx;
            l.y += dy;
        }
        for c in &mut self.children {
            c.shift(dx, dy);
        }
    }
}

struct Ctx<'a> {
    rules: Vec<Rule>,
    base: &'a str,
    images: &'a ImageCache,
}

pub fn layout(doc: &Element, viewport: f32) -> BoxNode {
    layout_with_images(doc, viewport, "", &ImageCache::default())
}

pub fn layout_with_images(
    doc: &Element,
    viewport: f32,
    base: &str,
    images: &ImageCache,
) -> BoxNode {
    let css = doc.find("style").map(|s| s.text()).unwrap_or_default();
    let ua = "body{font-size:16px;color:#111111;background:#ffffff;margin:8px}\
              h1{font-size:32px;margin:16px 0}h2{font-size:24px;margin:12px 0}\
              h3{font-size:19px;margin:10px 0}p{margin:10px 0}a{color:#0645ad}\
              ul{margin:10px 0}ol{margin:10px 0}li{margin:4px 0}\
              img{display:inline-block}hr{margin:12px 0}";
    let ctx = Ctx {
        rules: parse_css(&format!("{ua}{css}")),
        base,
        images,
    };
    let body = doc.find("body").unwrap_or(doc);
    let mut root = layout_el(body, &ctx, &BTreeMap::new(), &[], 0.0, 0.0, viewport, None);
    if root.style.get("background").is_none() {
        root.style.insert("background".into(), "#ffffff".into());
    }
    root
}

const INLINE: &[&str] = &[
    "a", "span", "b", "i", "em", "strong", "code", "small", "sub", "sup", "u", "s", "abbr", "cite",
    "q", "label", "img", "br",
];
const HIDDEN: &[&str] = &[
    "head", "style", "script", "title", "meta", "link", "noscript", "svg", "input",
];

fn display_of(el: &Element, style: &BTreeMap<String, String>) -> String {
    if let Some(d) = style.get("display") {
        return d.trim().to_ascii_lowercase();
    }
    if INLINE.contains(&el.tag.as_str()) {
        "inline".into()
    } else {
        "block".into()
    }
}

fn is_hidden(el: &Element, style: &BTreeMap<String, String>) -> bool {
    HIDDEN.contains(&el.tag.as_str()) || display_of(el, style) == "none"
}

fn attr_num(el: &Element, name: &str) -> Option<f32> {
    el.attr(name)
        .and_then(|v| v.trim().trim_end_matches("px").parse::<f32>().ok())
}

/// Image display size for an img element in available width.
fn image_size(
    el: &Element,
    style: &BTreeMap<String, String>,
    ctx: &Ctx,
    avail: f32,
) -> (f32, f32, ImageBox) {
    let src = el.attr("src").unwrap_or("").to_string();
    let alt = el.attr("alt").unwrap_or("").to_string();
    let data = resolve_src(ctx.base, &src)
        .ok()
        .and_then(|key| ctx.images.get(&key).cloned())
        .flatten()
        .or_else(|| ctx.images.get(&src).cloned().flatten());
    let intrinsic = data.as_ref().map(|d| (d.width as f32, d.height as f32));
    let (w, h) = fit_size(
        intrinsic,
        attr_num(el, "width"),
        attr_num(el, "height"),
        length(style.get("width"), avail),
        length(style.get("height"), avail),
        length(style.get("max-width"), avail),
        length(style.get("max-height"), avail),
        avail,
    );
    (w, h, ImageBox { src, alt, data })
}

// ---------- Inline runs ----------

enum TokenKind {
    Word(String),
    Image {
        w: f32,
        h: f32,
        image: ImageBox,
        style: BTreeMap<String, String>,
    },
    Break,
}
struct Token {
    kind: TokenKind,
    href: Option<String>,
    color: String,
}

fn collect_tokens(
    node: &Node,
    ctx: &Ctx,
    parent_style: &BTreeMap<String, String>,
    ancestors: &[Element],
    href: &Option<String>,
    color: &str,
    avail: f32,
    out: &mut Vec<Token>,
) {
    match node {
        Node::Text(t) => {
            for word in t.split_whitespace() {
                if word.chars().all(|c| ",.;:!?)]".contains(c)) {
                    if let Some(Token {
                        kind: TokenKind::Word(last),
                        ..
                    }) = out.last_mut()
                    {
                        last.push_str(word);
                        continue;
                    }
                }
                out.push(Token {
                    kind: TokenKind::Word(word.into()),
                    href: href.clone(),
                    color: color.into(),
                });
            }
        }
        Node::Element(e) => {
            let style = style_for_ancestors(e, &ctx.rules, parent_style, ancestors);
            if is_hidden(e, &style) {
                return;
            }
            if e.tag == "br" {
                out.push(Token {
                    kind: TokenKind::Break,
                    href: None,
                    color: color.into(),
                });
                return;
            }
            if e.tag == "img" {
                let (w, h, image) = image_size(e, &style, ctx, avail);
                out.push(Token {
                    kind: TokenKind::Image { w, h, image, style },
                    href: href.clone(),
                    color: color.into(),
                });
                return;
            }
            let mut my_href = href.clone();
            let mut my_color = style.get("color").cloned().unwrap_or_else(|| color.into());
            if e.tag == "a" {
                if let Some(h) = e.attr("href") {
                    my_href = Some(h.to_string());
                    if e.attr("style").is_none() {
                        my_color = "#0645ad".into();
                    }
                }
            }
            let mut child_ancestors = ancestors.to_vec();
            child_ancestors.push(e.clone());
            for child in &e.children {
                collect_tokens(
                    child,
                    ctx,
                    &style,
                    &child_ancestors,
                    &my_href,
                    &my_color,
                    avail,
                    out,
                );
            }
        }
    }
}

fn layout_inline_run(
    tokens: Vec<Token>,
    x: f32,
    y: f32,
    inner: f32,
    font: f32,
    style: &BTreeMap<String, String>,
) -> BoxNode {
    let space_w = measure_text(" ", font).max(font * 0.25);
    let text_line_h = font * 1.35;
    struct Placed {
        kind: TokenKind,
        href: Option<String>,
        color: String,
        w: f32,
        h: f32,
    }
    let mut lines: Vec<Vec<Placed>> = vec![vec![]];
    let mut line_w = 0.0f32;
    for tok in tokens {
        if matches!(tok.kind, TokenKind::Break) {
            lines.push(vec![]);
            line_w = 0.0;
            continue;
        }
        let mut pieces: Vec<(TokenKind, f32, f32)> = vec![];
        match tok.kind {
            TokenKind::Word(word) => {
                let max_chars = ((inner / (font * 0.55)) as usize).max(8);
                let mut rest = word.as_str();
                while rest.chars().count() > max_chars {
                    let cut: String = rest.chars().take(max_chars).collect();
                    let w = measure_text(&cut, font);
                    pieces.push((TokenKind::Word(cut.clone()), w, text_line_h));
                    rest = &rest[cut.len()..];
                }
                let w = measure_text(rest, font);
                pieces.push((TokenKind::Word(rest.to_string()), w, text_line_h));
            }
            TokenKind::Image { w, h, image, style } => {
                pieces.push((TokenKind::Image { w, h, image, style }, w, h));
            }
            TokenKind::Break => unreachable!(),
        }
        for (kind, w, h) in pieces {
            let gap = if lines.last().unwrap().is_empty() {
                0.0
            } else {
                space_w
            };
            if line_w > 0.0 && line_w + gap + w > inner {
                lines.push(vec![]);
                line_w = 0.0;
            }
            let gap = if lines.last().unwrap().is_empty() {
                0.0
            } else {
                space_w
            };
            line_w += gap + w;
            lines.last_mut().unwrap().push(Placed {
                kind,
                href: tok.href.clone(),
                color: tok.color.clone(),
                w,
                h,
            });
        }
    }
    let mut spans: Vec<TextSpan> = vec![];
    let mut links: Vec<LinkRect> = vec![];
    let mut children: Vec<BoxNode> = vec![];
    let mut text_lines: Vec<String> = vec![];
    let mut cy = y;
    for line in lines {
        if line.is_empty() {
            cy += text_line_h;
            text_lines.push(String::new());
            continue;
        }
        let line_h = line.iter().map(|p| p.h).fold(text_line_h, f32::max);
        let mut cx = x;
        let mut line_text = String::new();
        for (i, p) in line.into_iter().enumerate() {
            if i > 0 {
                cx += space_w;
                if !line_text.is_empty() {
                    line_text.push(' ');
                }
            }
            let item_y = cy + (line_h - p.h);
            match p.kind {
                TokenKind::Word(word) => {
                    line_text.push_str(&word);
                    match spans.last_mut() {
                        Some(s)
                            if s.href == p.href
                                && s.color == p.color
                                && (s.y - item_y).abs() < 0.5
                                && cx <= s.x + s.w + space_w + 1.0 =>
                        {
                            s.text.push(' ');
                            s.text.push_str(&word);
                            s.w = cx + p.w - s.x;
                        }
                        _ => spans.push(TextSpan {
                            x: cx,
                            y: item_y,
                            w: p.w,
                            text: word.clone(),
                            color: p.color.clone(),
                            font,
                            href: p.href.clone(),
                        }),
                    }
                    if let Some(href) = &p.href {
                        match links.last_mut() {
                            Some(l)
                                if l.href == *href
                                    && (l.y - item_y).abs() < 0.5
                                    && cx <= l.x + l.w + space_w + 1.0 =>
                            {
                                l.w = cx + p.w - l.x;
                                l.text.push(' ');
                                l.text.push_str(&word);
                            }
                            _ => links.push(LinkRect {
                                x: cx,
                                y: item_y,
                                w: p.w,
                                h: p.h,
                                href: href.clone(),
                                text: word.clone(),
                            }),
                        }
                    }
                }
                TokenKind::Image {
                    image,
                    style: img_style,
                    ..
                } => {
                    let label = if image.alt.is_empty() {
                        "[image]".to_string()
                    } else {
                        format!("[image: {}]", image.alt)
                    };
                    line_text.push_str(&label);
                    if let Some(href) = &p.href {
                        links.push(LinkRect {
                            x: cx,
                            y: item_y,
                            w: p.w,
                            h: p.h,
                            href: href.clone(),
                            text: label,
                        });
                    }
                    let mut node = BoxNode::leaf("img", cx, item_y, p.w, p.h, img_style);
                    node.image = Some(image);
                    children.push(node);
                }
                TokenKind::Break => {}
            }
            cx += p.w;
        }
        text_lines.push(line_text);
        cy += line_h;
    }
    let h = (cy - y).max(text_line_h);
    let mut node = BoxNode::leaf("#text", x, y, inner, h, style.clone());
    node.text = Some(text_lines.join("\n"));
    node.spans = spans;
    node.links = links;
    node.children = children;
    node
}

// ---------- Block and flex layout ----------

fn clamp_w(w: f32, style: &BTreeMap<String, String>, avail: f32) -> f32 {
    let mut w = w.max(0.0);
    if let Some(mn) = length(style.get("min-width"), avail) {
        w = w.max(mn);
    }
    if let Some(mx) = length(style.get("max-width"), avail) {
        w = w.min(mx);
    }
    w
}

/// Shrink to fit width estimate for a flex item, border box width.
/// Measured text, image fit size, widest child for block containers,
/// sum of items for a nested row flex. Capped by available width.
fn estimate_width(
    el: &Element,
    ctx: &Ctx,
    parent: &BTreeMap<String, String>,
    ancestors: &[Element],
    avail: f32,
) -> f32 {
    let style = style_for_ancestors(el, &ctx.rules, parent, ancestors);
    let mut child_ancestors = ancestors.to_vec();
    child_ancestors.push(el.clone());
    let (_, pr, _, pl) = sides(style.get("padding"), avail);
    if let Some(w) = length(style.get("width"), avail) {
        return clamp_w(w, &style, avail);
    }
    if el.tag == "img" {
        let (w, _, _) = image_size(el, &style, ctx, avail);
        return w + pl + pr;
    }
    let font = px(style.get("font-size"), 16.0);
    let display = display_of(el, &style);
    let inner_avail = (avail - pl - pr).max(10.0);
    let content = if display == "flex" || display == "inline-flex" {
        let items = flex_items(el, ctx, &style, ancestors, inner_avail);
        let gap = gap_of(&style, inner_avail).1;
        if direction_of(&style) == "column" {
            items
                .iter()
                .map(|i| i.base + i.ml + i.mr)
                .fold(0.0f32, f32::max)
        } else {
            items.iter().map(|i| i.base + i.ml + i.mr).sum::<f32>()
                + gap * items.len().saturating_sub(1) as f32
        }
    } else {
        let mut widest = 0.0f32;
        let mut idx = 0;
        while idx < el.children.len() {
            if is_inline_node(&el.children[idx], ctx, &style, &child_ancestors) {
                let mut tokens = vec![];
                while idx < el.children.len()
                    && is_inline_node(&el.children[idx], ctx, &style, &child_ancestors)
                {
                    collect_tokens(
                        &el.children[idx],
                        ctx,
                        &style,
                        &child_ancestors,
                        &None,
                        "#111111",
                        inner_avail,
                        &mut tokens,
                    );
                    idx += 1;
                }
                let space = measure_text(" ", font).max(font * 0.25);
                let mut total = 0.0f32;
                for (i, t) in tokens.iter().enumerate() {
                    if i > 0 {
                        total += space;
                    }
                    total += match &t.kind {
                        TokenKind::Word(w) => measure_text(w, font),
                        TokenKind::Image { w, .. } => *w,
                        TokenKind::Break => 0.0,
                    };
                }
                widest = widest.max(total);
                continue;
            }
            if let Node::Element(e) = &el.children[idx] {
                let child_style = style_for_ancestors(e, &ctx.rules, &style, &child_ancestors);
                if !is_hidden(e, &child_style) {
                    let (_, mr, _, ml) = sides(child_style.get("margin"), inner_avail);
                    widest = widest.max(
                        estimate_width(e, ctx, &style, &child_ancestors, inner_avail) + ml + mr,
                    );
                }
            }
            idx += 1;
        }
        widest
    };
    clamp_w((content + pl + pr).min(avail.max(10.0)), &style, avail)
}

fn is_inline_node(
    node: &Node,
    ctx: &Ctx,
    parent: &BTreeMap<String, String>,
    ancestors: &[Element],
) -> bool {
    match node {
        Node::Text(_) => true,
        Node::Element(e) => {
            let style = style_for_ancestors(e, &ctx.rules, parent, ancestors);
            if is_hidden(e, &style) {
                return true; // consumed and dropped by collect_tokens
            }
            let d = display_of(e, &style);
            d == "inline" || d == "inline-block"
        }
    }
}

fn direction_of(style: &BTreeMap<String, String>) -> &'static str {
    let d = style
        .get("flex-direction")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let flow = style
        .get("flex-flow")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if d.starts_with("column") || flow.contains("column") {
        "column"
    } else {
        "row"
    }
}

fn wrap_of(style: &BTreeMap<String, String>) -> bool {
    let w = style
        .get("flex-wrap")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let flow = style
        .get("flex-flow")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    w == "wrap" || w == "wrap-reverse" || flow.contains("wrap")
}

/// (row gap, column gap)
fn gap_of(style: &BTreeMap<String, String>, avail: f32) -> (f32, f32) {
    let mut row = length(style.get("row-gap"), avail);
    let mut col = length(style.get("column-gap"), avail);
    if let Some(g) = style.get("gap") {
        let parts: Vec<&str> = g.split_whitespace().collect();
        if !parts.is_empty() {
            row = row.or_else(|| length(Some(&parts[0].to_string()), avail));
            col =
                col.or_else(|| length(Some(&parts.get(1).unwrap_or(&parts[0]).to_string()), avail));
        }
    }
    (row.unwrap_or(0.0), col.unwrap_or(0.0))
}

struct FlexItem {
    el: Element,
    style: BTreeMap<String, String>,
    order: i32,
    grow: f32,
    shrink: f32,
    base: f32, // border box main size before grow and shrink, row sense
    mt: f32,
    mr: f32,
    mb: f32,
    ml: f32,
    index: usize,
}

fn flex_factors(style: &BTreeMap<String, String>, avail: f32) -> (f32, f32, Option<f32>) {
    let mut grow = 0.0f32;
    let mut shrink = 1.0f32;
    let mut basis: Option<f32> = None;
    if let Some(f) = style.get("flex") {
        let f = f.trim().to_ascii_lowercase();
        match f.as_str() {
            "none" => {
                grow = 0.0;
                shrink = 0.0;
            }
            "auto" => {
                grow = 1.0;
                shrink = 1.0;
            }
            "initial" => {}
            _ => {
                let parts: Vec<&str> = f.split_whitespace().collect();
                let mut nums: Vec<f32> = vec![];
                for p in &parts {
                    if let Ok(n) = p.parse::<f32>() {
                        nums.push(n);
                    } else if *p != "auto" && *p != "content" {
                        basis = length(Some(&p.to_string()), avail);
                    }
                }
                if !nums.is_empty() {
                    grow = nums[0];
                    shrink = if nums.len() > 1 { nums[1] } else { 1.0 };
                    if parts.len() == 1 {
                        basis = Some(0.0);
                    }
                }
            }
        }
    }
    if let Some(g) = style
        .get("flex-grow")
        .and_then(|v| v.trim().parse::<f32>().ok())
    {
        grow = g;
    }
    if let Some(s) = style
        .get("flex-shrink")
        .and_then(|v| v.trim().parse::<f32>().ok())
    {
        shrink = s;
    }
    if let Some(b) = style.get("flex-basis") {
        let b = b.trim().to_ascii_lowercase();
        if b != "auto" && b != "content" {
            basis = length(Some(&b), avail);
        }
    }
    (grow.max(0.0), shrink.max(0.0), basis)
}

fn flex_items(
    el: &Element,
    ctx: &Ctx,
    style: &BTreeMap<String, String>,
    ancestors: &[Element],
    inner: f32,
) -> Vec<FlexItem> {
    let mut item_ancestors = ancestors.to_vec();
    item_ancestors.push(el.clone());
    let mut items: Vec<FlexItem> = vec![];
    let mut idx = 0;
    let mut index = 0;
    while idx < el.children.len() {
        // Group contiguous text into one anonymous item. Every element
        // child is its own flex item, inline or not.
        if matches!(&el.children[idx], Node::Text(_)) {
            let mut group = Element {
                tag: "span".into(),
                attrs: BTreeMap::new(),
                children: vec![],
            };
            let mut has_content = false;
            while idx < el.children.len() && matches!(&el.children[idx], Node::Text(_)) {
                if let Node::Text(t) = &el.children[idx] {
                    if !t.trim().is_empty() {
                        has_content = true;
                    }
                }
                group.children.push(el.children[idx].clone());
                idx += 1;
            }
            if has_content {
                items.push(make_item(group, ctx, style, &item_ancestors, inner, index));
                index += 1;
            }
            continue;
        }
        if let Node::Element(e) = &el.children[idx] {
            let child_style = style_for_ancestors(e, &ctx.rules, style, &item_ancestors);
            if !is_hidden(e, &child_style) {
                items.push(make_item(
                    e.clone(),
                    ctx,
                    style,
                    &item_ancestors,
                    inner,
                    index,
                ));
                index += 1;
            }
        }
        idx += 1;
    }
    items.sort_by_key(|i| (i.order, i.index));
    items
}

fn make_item(
    el: Element,
    ctx: &Ctx,
    parent: &BTreeMap<String, String>,
    ancestors: &[Element],
    inner: f32,
    index: usize,
) -> FlexItem {
    let style = style_for_ancestors(&el, &ctx.rules, parent, ancestors);
    let (mt, mr, mb, ml) = sides(style.get("margin"), inner);
    let (grow, shrink, basis) = flex_factors(&style, inner);
    let base = match basis {
        Some(b) => clamp_w(b, &style, inner),
        None => estimate_width(&el, ctx, parent, ancestors, inner),
    };
    let order = style
        .get("order")
        .and_then(|v| v.trim().parse::<i32>().ok())
        .unwrap_or(0);
    FlexItem {
        el,
        style,
        order,
        grow,
        shrink,
        base,
        mt,
        mr,
        mb,
        ml,
        index,
    }
}

/// Justify distribution: (start offset, extra gap between items).
/// Mirrors Blood justify_offset and justify_extra_gap on numbers.
fn justify(mode: &str, free: f32, count: usize) -> (f32, f32) {
    let free = free.max(0.0);
    match mode {
        "center" => (free / 2.0, 0.0),
        "flex-end" | "end" => (free, 0.0),
        "space-between" => {
            if count > 1 {
                (0.0, free / (count - 1) as f32)
            } else {
                (0.0, 0.0)
            }
        }
        "space-around" => {
            if count > 0 {
                let extra = free / count as f32;
                (extra / 2.0, extra)
            } else {
                (0.0, 0.0)
            }
        }
        "space-evenly" => {
            let extra = free / (count + 1) as f32;
            (extra, extra)
        }
        _ => (0.0, 0.0),
    }
}

fn align_offset(mode: &str, line_cross: f32, item_cross: f32) -> f32 {
    match mode {
        "center" => ((line_cross - item_cross) / 2.0).max(0.0),
        "flex-end" | "end" => (line_cross - item_cross).max(0.0),
        _ => 0.0,
    }
}

fn layout_flex(
    el: &Element,
    ctx: &Ctx,
    style: &BTreeMap<String, String>,
    ancestors: &[Element],
    inner_x: f32,
    inner_y: f32,
    inner: f32,
    css_h: Option<f32>,
) -> (Vec<BoxNode>, f32) {
    let direction = direction_of(style);
    let wrap = wrap_of(style);
    let (row_gap, col_gap) = gap_of(style, inner);
    let justify_mode = style
        .get("justify-content")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "flex-start".into());
    let align_mode = style
        .get("align-items")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "stretch".into());
    let items = flex_items(el, ctx, style, ancestors, inner);
    let mut item_ancestors = ancestors.to_vec();
    item_ancestors.push(el.clone());
    if items.is_empty() {
        return (vec![], 0.0);
    }
    if direction == "row" {
        // Split into lines.
        let mut lines: Vec<Vec<usize>> = vec![vec![]];
        let mut line_used = 0.0f32;
        for (i, item) in items.iter().enumerate() {
            let outer = item.base + item.ml + item.mr;
            let gap = if lines.last().unwrap().is_empty() {
                0.0
            } else {
                col_gap
            };
            if wrap && line_used > 0.0 && line_used + gap + outer > inner {
                lines.push(vec![]);
                line_used = 0.0;
            }
            let gap = if lines.last().unwrap().is_empty() {
                0.0
            } else {
                col_gap
            };
            line_used += gap + outer;
            lines.last_mut().unwrap().push(i);
        }
        let mut children = vec![];
        let mut cy = inner_y;
        for (line_no, line) in lines.iter().enumerate() {
            if line_no > 0 {
                cy += row_gap;
            }
            // Grow and shrink distribution for this line.
            let gaps = col_gap * line.len().saturating_sub(1) as f32;
            let used: f32 = line
                .iter()
                .map(|&i| items[i].base + items[i].ml + items[i].mr)
                .sum::<f32>()
                + gaps;
            let free = inner - used;
            let mut widths: Vec<f32> = line.iter().map(|&i| items[i].base).collect();
            if free > 0.0 {
                let total_grow: f32 = line.iter().map(|&i| items[i].grow).sum();
                if total_grow > 0.0 {
                    for (k, &i) in line.iter().enumerate() {
                        widths[k] = clamp_w(
                            widths[k] + free * items[i].grow / total_grow,
                            &items[i].style,
                            inner,
                        );
                    }
                }
            } else if free < 0.0 {
                let overflow = -free;
                let total_weight: f32 = line.iter().map(|&i| items[i].shrink * items[i].base).sum();
                if total_weight > 0.0 {
                    for (k, &i) in line.iter().enumerate() {
                        let cut = overflow * items[i].shrink * items[i].base / total_weight;
                        widths[k] = clamp_w((widths[k] - cut).max(24.0), &items[i].style, inner);
                    }
                }
            }
            // Lay items out provisionally to learn cross sizes.
            let mut laid: Vec<BoxNode> = vec![];
            for (k, &i) in line.iter().enumerate() {
                let item = &items[i];
                let node = layout_el(
                    &item.el,
                    ctx,
                    style,
                    &item_ancestors,
                    0.0,
                    0.0,
                    inner,
                    Some(widths[k]),
                );
                laid.push(node);
            }
            let line_cross = line
                .iter()
                .zip(laid.iter())
                .map(|(&i, n)| n.h + items[i].mt + items[i].mb)
                .fold(0.0f32, f32::max);
            let final_used: f32 = line
                .iter()
                .zip(widths.iter())
                .map(|(&i, w)| w + items[i].ml + items[i].mr)
                .sum::<f32>()
                + gaps;
            let (start, extra) = justify(&justify_mode, inner - final_used, line.len());
            let mut cx = inner_x + start;
            for (k, &i) in line.iter().enumerate() {
                let item = &items[i];
                let mut node = laid[k].clone();
                let outer_cross = node.h + item.mt + item.mb;
                if align_mode == "stretch"
                    && length(item.style.get("height"), inner).is_none()
                    && item.el.tag != "img"
                {
                    node.h = (line_cross - item.mt - item.mb).max(0.0);
                }
                let dy = align_offset(&align_mode, line_cross, outer_cross);
                node.shift(cx, cy + dy);
                cx += widths[k] + item.ml + item.mr + col_gap + extra;
                children.push(node);
            }
            cy += line_cross;
        }
        let content_h = cy - inner_y;
        (children, content_h)
    } else {
        // Column: main axis vertical. Item width by align stretch or
        // estimate. Wrap into columns only when height is set.
        let mut laid: Vec<(usize, BoxNode)> = vec![];
        for (i, item) in items.iter().enumerate() {
            let w = if align_mode == "stretch"
                && length(item.style.get("width"), inner).is_none()
                && item.el.tag != "img"
            {
                (inner - item.ml - item.mr).max(10.0)
            } else {
                item.base.min((inner - item.ml - item.mr).max(10.0))
            };
            let node = layout_el(
                &item.el,
                ctx,
                style,
                &item_ancestors,
                0.0,
                0.0,
                inner,
                Some(w),
            );
            laid.push((i, node));
        }
        // Grow and shrink heights when container height is set.
        if let Some(container_h) = css_h {
            let gaps = row_gap * laid.len().saturating_sub(1) as f32;
            let used: f32 = laid
                .iter()
                .map(|(i, n)| n.h + items[*i].mt + items[*i].mb)
                .sum::<f32>()
                + gaps;
            let free = container_h - used;
            if free > 0.0 {
                let total_grow: f32 = items.iter().map(|i| i.grow).sum();
                if total_grow > 0.0 {
                    for (i, node) in laid.iter_mut() {
                        node.h += free * items[*i].grow / total_grow;
                    }
                }
            } else if free < 0.0 {
                let total_weight: f32 = laid.iter().map(|(i, n)| items[*i].shrink * n.h).sum();
                if total_weight > 0.0 {
                    for (i, node) in laid.iter_mut() {
                        let cut = -free * items[*i].shrink * node.h / total_weight;
                        node.h = (node.h - cut).max(10.0);
                    }
                }
            }
        }
        // Columns when wrapping with a set height, else one column.
        let mut columns: Vec<Vec<usize>> = vec![vec![]];
        let mut col_used = 0.0f32;
        for (k, (i, node)) in laid.iter().enumerate() {
            let outer = node.h + items[*i].mt + items[*i].mb;
            let gap = if columns.last().unwrap().is_empty() {
                0.0
            } else {
                row_gap
            };
            if wrap {
                if let Some(container_h) = css_h {
                    if col_used > 0.0 && col_used + gap + outer > container_h {
                        columns.push(vec![]);
                        col_used = 0.0;
                    }
                }
            }
            let gap = if columns.last().unwrap().is_empty() {
                0.0
            } else {
                row_gap
            };
            col_used += gap + outer;
            columns.last_mut().unwrap().push(k);
        }
        let mut children = vec![];
        let mut cx = inner_x;
        let mut max_col_h = 0.0f32;
        for column in &columns {
            let col_w = column
                .iter()
                .map(|&k| laid[k].1.w + items[laid[k].0].ml + items[laid[k].0].mr)
                .fold(0.0f32, f32::max);
            let col_h: f32 = column
                .iter()
                .map(|&k| laid[k].1.h + items[laid[k].0].mt + items[laid[k].0].mb)
                .sum::<f32>()
                + row_gap * column.len().saturating_sub(1) as f32;
            max_col_h = max_col_h.max(col_h);
            let (start, extra) = match css_h {
                Some(h) => justify(&justify_mode, h - col_h, column.len()),
                None => (0.0, 0.0),
            };
            let mut cy = inner_y + start;
            for &k in column {
                let (i, node) = &laid[k];
                let item = &items[*i];
                let mut node = node.clone();
                let outer_w = node.w + item.ml + item.mr;
                let dx = align_offset(&align_mode, inner.min(col_w.max(outer_w)), outer_w);
                let dx = if columns.len() == 1 {
                    align_offset(&align_mode, inner, outer_w)
                } else {
                    dx
                };
                node.shift(cx + dx, cy);
                cy += node.h + item.mt + item.mb + row_gap + extra;
                children.push(node);
            }
            cx += col_w + col_gap;
        }
        (children, css_h.unwrap_or(max_col_h))
    }
}

fn layout_el(
    el: &Element,
    ctx: &Ctx,
    parent: &BTreeMap<String, String>,
    ancestors: &[Element],
    x: f32,
    y: f32,
    avail: f32,
    forced_w: Option<f32>,
) -> BoxNode {
    let style = style_for_ancestors(el, &ctx.rules, parent, ancestors);
    if is_hidden(el, &style) {
        return BoxNode::leaf(&el.tag, x, y, 0.0, 0.0, style);
    }
    let mut child_ancestors = ancestors.to_vec();
    child_ancestors.push(el.clone());
    let (mt, mr, mb, ml) = sides(style.get("margin"), avail);
    let (pt, pr, pb, pl) = sides(style.get("padding"), avail);
    let font = px(style.get("font-size"), 16.0);
    let display = display_of(el, &style);

    // Replaced image element.
    if el.tag == "img" {
        let avail_w = forced_w.unwrap_or((avail - ml - mr).max(10.0));
        let (w, h, image) = image_size(el, &style, ctx, avail_w);
        let mut node = BoxNode::leaf("img", x + ml, y + mt, w, h, style);
        node.image = Some(image);
        return node;
    }
    if el.tag == "hr" {
        let w = forced_w
            .or_else(|| length(style.get("width"), avail))
            .unwrap_or((avail - ml - mr).max(0.0));
        let mut st = style.clone();
        st.entry("background".into())
            .or_insert_with(|| "#cccccc".into());
        return BoxNode::leaf("hr", x + ml, y + mt, w, 2.0, st);
    }

    let w = match forced_w {
        Some(w) => clamp_w(w, &style, avail),
        None => {
            let css_w = length(style.get("width"), avail);
            let w = css_w.unwrap_or((avail - ml - mr).max(0.0));
            clamp_w(w.min((avail - ml - mr).max(0.0)), &style, avail)
        }
    };
    let inner = (w - pl - pr).max(10.0);
    let inner_x = x + ml + pl;
    let inner_y = y + mt + pt;
    let css_h = length(style.get("height"), avail);
    let base_color = style
        .get("color")
        .cloned()
        .unwrap_or_else(|| "#111111".into());

    let (children, content_h) = if display == "flex" || display == "inline-flex" {
        layout_flex(
            el,
            ctx,
            &style,
            ancestors,
            inner_x,
            inner_y,
            inner,
            css_h.map(|h| (h - pt - pb).max(0.0)),
        )
    } else if el.tag == "a" && el.attr("href").is_some() {
        let mut tokens = vec![];
        collect_tokens(
            &Node::Element(el.clone()),
            ctx,
            parent,
            ancestors,
            &None,
            &base_color,
            inner,
            &mut tokens,
        );
        if tokens.is_empty() {
            (vec![], font * 1.35)
        } else {
            let run = layout_inline_run(tokens, inner_x, inner_y, inner, font, &style);
            let h = run.h;
            (vec![run], h)
        }
    } else {
        let mut children = vec![];
        let mut cy = inner_y;
        let mut idx = 0;
        while idx < el.children.len() {
            if is_inline_node(&el.children[idx], ctx, &style, &child_ancestors) {
                let mut tokens = vec![];
                while idx < el.children.len()
                    && is_inline_node(&el.children[idx], ctx, &style, &child_ancestors)
                {
                    collect_tokens(
                        &el.children[idx],
                        ctx,
                        &style,
                        &child_ancestors,
                        &None,
                        &base_color,
                        inner,
                        &mut tokens,
                    );
                    idx += 1;
                }
                if !tokens.is_empty() {
                    let run = layout_inline_run(tokens, inner_x, cy, inner, font, &style);
                    cy += run.h;
                    children.push(run);
                }
                continue;
            }
            if let Node::Element(e) = &el.children[idx] {
                let child_style = style_for_ancestors(e, &ctx.rules, &style, &child_ancestors);
                if !is_hidden(e, &child_style) {
                    let (cmt, _, cmb, _) = sides(child_style.get("margin"), inner);
                    let b = layout_el(e, ctx, &style, &child_ancestors, inner_x, cy, inner, None);
                    cy += cmt + b.h + cmb;
                    children.push(b);
                }
            }
            idx += 1;
        }
        let content_h = (cy - inner_y).max(if children.is_empty() {
            0.0
        } else {
            font * 1.35
        });
        (children, content_h)
    };

    let mut h = css_h.unwrap_or(content_h + pt + pb);
    if let Some(mn) = length(style.get("min-height"), avail) {
        h = h.max(mn);
    }
    if let Some(mx) = length(style.get("max-height"), avail) {
        h = h.min(mx);
    }
    let _ = mb;
    let mut node = BoxNode::leaf(&el.tag, x + ml, y + mt, w, h, style);
    node.children = children;
    node
}

pub fn wrap(text: &str, width: f32, font: f32) -> Vec<String> {
    let max = ((width / (font * 0.55)) as usize).max(8);
    let mut lines = vec![];
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if !cur.is_empty() && cur.len() + 1 + word.len() > max {
            lines.push(cur);
            cur = word.into();
        } else {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(word);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find_all<'a>(node: &'a BoxNode, tag: &str, out: &mut Vec<&'a BoxNode>) {
        if node.tag == tag {
            out.push(node);
        }
        for c in &node.children {
            find_all(c, tag, out);
        }
    }
    fn by_class<'a>(node: &'a BoxNode, class: &str) -> Vec<&'a BoxNode> {
        let mut all = vec![];
        find_all(node, "div", &mut all);
        find_all(node, "span", &mut all);
        all.into_iter()
            .filter(|n| {
                n.style
                    .get("background")
                    .map(|b| b.contains(class))
                    .unwrap_or(false)
            })
            .collect()
    }

    #[test]
    fn link_rects_and_hit_test() {
        let doc = crate::html::parse(
            "<body><p>Read <a href=\"/docs\">the docs page</a> now please.</p></body>",
        );
        let root = layout(&doc, 800.0);
        let links = root.all_links();
        assert_eq!(links.len(), 1, "one merged link rect: {links:?}");
        assert_eq!(links[0].href, "/docs");
        assert_eq!(links[0].text, "the docs page");
        let hit = root.link_at(links[0].x + 2.0, links[0].y + 2.0).unwrap();
        assert_eq!(hit.href, "/docs");
    }

    #[test]
    fn wrapped_link_gets_rect_per_line() {
        let doc = crate::html::parse(
            "<body><p><a href=\"https://example.com/\">alpha beta gamma delta epsilon zeta eta theta</a></p></body>",
        );
        let root = layout(&doc, 220.0);
        let links = root.all_links();
        assert!(links.len() >= 2, "wrapped link rects: {links:?}");
        assert!(links.iter().all(|l| l.href == "https://example.com/"));
    }

    #[test]
    fn plain_text_has_no_links() {
        let doc = crate::html::parse("<body><h1>Vein</h1><p>No links here.</p></body>");
        assert!(layout(&doc, 800.0).all_links().is_empty());
    }

    #[test]
    fn image_box_alt_and_link() {
        let doc = crate::html::parse(
            "<body><p>Before <a href=\"next.html\"><img src=\"assets/vein-mark.png\" alt=\"Vein mark\" width=\"120\"></a> after</p>\
             <p><img src=\"missing.png\" alt=\"Gone image\"></p></body>",
        );
        let cache = crate::image::load_images(&doc, "examples/images-flex.html");
        let root = layout_with_images(&doc, 800.0, "examples/images-flex.html", &cache);
        let images = root.all_images();
        assert_eq!(images.len(), 2, "{images:?}");
        assert!(images[0].loaded);
        assert_eq!((images[0].w, images[0].h), (120.0, 80.0));
        assert!(!images[1].loaded);
        assert_eq!(images[1].alt, "Gone image");
        // Linked image is clickable over its whole rect.
        let hit = root.link_at(images[0].x + 5.0, images[0].y + 5.0).unwrap();
        assert_eq!(hit.href, "next.html");
    }

    #[test]
    fn image_css_max_width() {
        let doc = crate::html::parse(
            "<body><style>.hero{max-width:50%}</style>\
             <img class=\"hero\" src=\"assets/hills.jpg\" alt=\"Hills\"></body>",
        );
        let cache = crate::image::load_images(&doc, "examples/images-flex.html");
        let root = layout_with_images(&doc, 500.0, "examples/images-flex.html", &cache);
        let images = root.all_images();
        assert_eq!(images.len(), 1);
        assert!(images[0].loaded);
        // Intrinsic 320x200, body inner 484, max-width 50 percent caps
        // to 242 wide and ratio keeps height at 151.25. Max width caps,
        // it never upscales.
        assert!((images[0].w - 242.0).abs() < 1.0, "w {}", images[0].w);
        assert!((images[0].h - 151.25).abs() < 1.0, "h {}", images[0].h);
    }

    #[test]
    fn flex_row_gap_justify_align() {
        let doc = crate::html::parse(
            "<body><style>\
             .row{display:flex;gap:20px;justify-content:space-between;align-items:center;width:600px;background:#eeeeee}\
             .card{width:100px;height:60px;background:#111111}\
             .tall{width:100px;height:100px;background:#222222}\
             </style><div class=\"row\"><div class=\"card\"></div><div class=\"tall\"></div><div class=\"card\"></div></div></body>",
        );
        let root = layout(&doc, 800.0);
        let cards = by_class(&root, "#111111");
        let tall = by_class(&root, "#222222");
        assert_eq!(cards.len(), 2);
        assert_eq!(tall.len(), 1);
        // Space between: first at row left edge, last at right edge.
        assert!((cards[0].x - 8.0).abs() < 1.0, "first x {}", cards[0].x);
        assert!(
            (cards[1].x + cards[1].w - 608.0).abs() < 1.0,
            "last right {}",
            cards[1].x + cards[1].w
        );
        // Align center: short card centred against tall card.
        assert!(
            (cards[0].y - (tall[0].y + 20.0)).abs() < 1.0,
            "card y {} tall y {}",
            cards[0].y,
            tall[0].y
        );
    }

    #[test]
    fn flex_grow_shrink_wrap_order() {
        let doc = crate::html::parse(
            "<body><style>\
             .row{display:flex;gap:10px;width:400px}\
             .a{flex:1;background:#aaaaaa;height:40px}\
             .b{flex:2;background:#bbbbbb;height:40px}\
             .wrap{display:flex;flex-wrap:wrap;gap:10px;width:250px}\
             .cell{width:120px;height:50px;background:#cccccc}\
             .ord{display:flex;width:300px}\
             .second{order:2;width:100px;height:30px;background:#dddddd}\
             .first{order:1;width:100px;height:30px;background:#eeeeee}\
             </style>\
             <div class=\"row\"><div class=\"a\"></div><div class=\"b\"></div></div>\
             <div class=\"wrap\"><div class=\"cell\"></div><div class=\"cell\"></div><div class=\"cell\"></div></div>\
             <div class=\"ord\"><div class=\"second\"></div><div class=\"first\"></div></div>\
             </body>",
        );
        let root = layout(&doc, 800.0);
        let a = by_class(&root, "#aaaaaa")[0];
        let b = by_class(&root, "#bbbbbb")[0];
        // Free 390 split 1 to 2.
        assert!((a.w - 130.0).abs() < 1.0, "a w {}", a.w);
        assert!((b.w - 260.0).abs() < 1.0, "b w {}", b.w);
        let cells = by_class(&root, "#cccccc");
        assert_eq!(cells.len(), 3);
        assert!(
            cells[2].y > cells[0].y + 40.0,
            "third cell wrapped: {:?}",
            cells.iter().map(|c| (c.x, c.y)).collect::<Vec<_>>()
        );
        let first = by_class(&root, "#eeeeee")[0];
        let second = by_class(&root, "#dddddd")[0];
        assert!(first.x < second.x, "order respected");
    }

    #[test]
    fn flex_column_and_shrink() {
        let doc = crate::html::parse(
            "<body><style>\
             .col{display:flex;flex-direction:column;gap:12px;width:300px;align-items:center}\
             .item{width:120px;height:40px;background:#123456}\
             .tight{display:flex;width:300px}\
             .wide{flex:0 1 200px;height:30px;background:#654321}\
             </style>\
             <div class=\"col\"><div class=\"item\"></div><div class=\"item\"></div></div>\
             <div class=\"tight\"><div class=\"wide\"></div><div class=\"wide\"></div></div>\
             </body>",
        );
        let root = layout(&doc, 800.0);
        let items = by_class(&root, "#123456");
        assert_eq!(items.len(), 2);
        assert!((items[1].y - items[0].y - 52.0).abs() < 1.0, "column gap");
        // Centred in 300 wide column starting at body margin 8.
        assert!(
            (items[0].x - (8.0 + 90.0)).abs() < 1.0,
            "centred x {}",
            items[0].x
        );
        let wide = by_class(&root, "#654321");
        assert_eq!(wide.len(), 2);
        // Two 200 basis in 300 shrink to 150 each.
        assert!((wide[0].w - 150.0).abs() < 1.0, "shrunk w {}", wide[0].w);
        assert!((wide[1].x + wide[1].w - 308.0).abs() < 1.0);
    }

    #[test]
    fn flex_stretch_and_justify_center() {
        let doc = crate::html::parse(
            "<body><style>\
             .row{display:flex;justify-content:center;width:500px;align-items:stretch}\
             .short{width:100px;background:#101010}\
             .tall{width:100px;height:90px;background:#202020}\
             </style><div class=\"row\"><div class=\"short\">Hi</div><div class=\"tall\"></div></div></body>",
        );
        let root = layout(&doc, 800.0);
        let short = by_class(&root, "#101010")[0];
        let tall = by_class(&root, "#202020")[0];
        assert!((short.h - 90.0).abs() < 1.0, "stretch h {}", short.h);
        // Centred group: 200 of items in 500 leaves 150 each side.
        assert!(
            (short.x - (8.0 + 150.0)).abs() < 1.0,
            "centred x {}",
            short.x
        );
        assert!((tall.x - short.x - 100.0).abs() < 1.0);
    }
}
