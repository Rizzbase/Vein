use crate::css::{parse as parse_css, px, style_for, Rule};
use crate::dom::{Element, Node};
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
    pub y: f32, // top of line
    pub w: f32,
    pub text: String,
    pub color: String,
    pub font: f32,
    pub href: Option<String>,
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
    pub children: Vec<BoxNode>,
}
impl BoxNode {
    fn leaf(tag: &str, x: f32, y: f32, w: f32, h: f32, style: BTreeMap<String, String>) -> BoxNode {
        BoxNode { tag: tag.into(), x, y, w, h, style, text: None, spans: vec![], links: vec![], children: vec![] }
    }
    /// All link rects in this subtree, page coordinates.
    pub fn all_links(&self) -> Vec<LinkRect> {
        let mut out = self.links.clone();
        for c in &self.children {
            out.extend(c.all_links());
        }
        out
    }
    /// Smallest link rect under a page point, if any.
    pub fn link_at(&self, px: f32, py: f32) -> Option<LinkRect> {
        self.all_links()
            .into_iter()
            .filter(|l| l.contains(px, py))
            .min_by(|a, b| (a.w * a.h).partial_cmp(&(b.w * b.h)).unwrap())
    }
}

pub fn layout(doc: &Element, viewport: f32) -> BoxNode {
    let css = doc.find("style").map(|s| s.text()).unwrap_or_default();
    let ua = "body{font-size:16px;color:#111111;background:#ffffff;margin:8px}h1{font-size:32px;margin:16px}h2{font-size:24px;margin:12px}h3{font-size:19px;margin:10px}p{margin:10px}a{color:#0645ad}";
    let rules = parse_css(&format!("{ua}{css}"));
    let body = doc.find("body").unwrap_or(doc);
    let mut root = layout_el(body, &rules, &BTreeMap::new(), 0.0, 0.0, viewport);
    if root.style.get("background").is_none() {
        root.style.insert("background".into(), "#ffffff".into());
    }
    root
}

const INLINE: &[&str] = &[
    "a", "span", "b", "i", "em", "strong", "code", "small", "sub", "sup", "u", "s", "abbr",
    "cite", "q", "label",
];
const HIDDEN: &[&str] = &[
    "head", "style", "script", "title", "meta", "link", "noscript", "svg", "br", "hr", "img",
    "input",
];

struct Token {
    word: String,
    href: Option<String>,
    color: String,
}

fn collect_tokens(
    node: &Node,
    rules: &[Rule],
    parent_style: &BTreeMap<String, String>,
    href: &Option<String>,
    color: &str,
    out: &mut Vec<Token>,
) {
    match node {
        Node::Text(t) => {
            for word in t.split_whitespace() {
                if word.chars().all(|c| ",.;:!?)]".contains(c)) {
                    if let Some(last) = out.last_mut() {
                        last.word.push_str(word);
                        continue;
                    }
                }
                out.push(Token { word: word.into(), href: href.clone(), color: color.into() });
            }
        }
        Node::Element(e) => {
            let style = style_for(e, rules, parent_style);
            let mut my_href = href.clone();
            let mut my_color = style.get("color").cloned().unwrap_or_else(|| color.into());
            if e.tag == "a" {
                if let Some(h) = e.attr("href") {
                    my_href = Some(h.to_string());
                    // UA link colour unless author set one on the anchor.
                    if style.get("color").map(|c| c.as_str()) == Some("#0645ad")
                        || e.attr("style").is_none()
                    {
                        my_color = "#0645ad".into();
                    }
                }
            }
            for child in &e.children {
                collect_tokens(child, rules, &style, &my_href, &my_color, out);
            }
        }
    }
}

/// Lay one inline run out word by word so link words carry rects.
/// Char width estimate mirrors Blood estimate_text_width: 0.55em.
fn layout_inline_run(
    tokens: Vec<Token>,
    x: f32,
    y: f32,
    inner: f32,
    font: f32,
    style: &BTreeMap<String, String>,
) -> BoxNode {
    let char_w = font * 0.55;
    let space_w = measure_text(" ", font).max(font * 0.25);
    let line_h = font * 1.35;
    let mut spans: Vec<TextSpan> = vec![];
    let mut links: Vec<LinkRect> = vec![];
    let mut lines: Vec<String> = vec![];
    let mut cx = x;
    let mut cy = y;
    let mut line_text = String::new();
    // Merge consecutive words with same href and colour into one span,
    // and same href on one line into one link rect.
    let mut cur_span: Option<TextSpan> = None;
    let flush_span = |spans: &mut Vec<TextSpan>, cur: &mut Option<TextSpan>| {
        if let Some(s) = cur.take() {
            spans.push(s);
        }
    };
    for tok in tokens {
        // Break words wider than the line into chunks.
        let max_chars = ((inner / char_w) as usize).max(8);
        let mut chunks: Vec<String> = vec![];
        let mut rest = tok.word.as_str();
        while rest.chars().count() > max_chars {
            let cut: String = rest.chars().take(max_chars).collect();
            chunks.push(cut.clone());
            rest = &rest[cut.len()..];
        }
        chunks.push(rest.to_string());
        for chunk in chunks {
            let w = measure_text(&chunk, font);
            if cx > x && cx + w > x + inner {
                flush_span(&mut spans, &mut cur_span);
                lines.push(line_text.trim_end().to_string());
                line_text = String::new();
                cx = x;
                cy += line_h;
            }
            let need_space = cx > x;
            let start_x = if need_space { cx + space_w } else { cx };
            if need_space && start_x + w > x + inner && cx > x {
                flush_span(&mut spans, &mut cur_span);
                lines.push(line_text.trim_end().to_string());
                line_text = String::new();
                cx = x;
                cy += line_h;
            }
            let start_x = if cx > x { cx + space_w } else { cx };
            if !line_text.is_empty() {
                line_text.push(' ');
            }
            line_text.push_str(&chunk);
            match &mut cur_span {
                Some(s)
                    if s.href == tok.href
                        && s.color == tok.color
                        && (s.y - cy).abs() < 0.5 =>
                {
                    s.text.push(' ');
                    s.text.push_str(&chunk);
                    s.w = start_x + w - s.x;
                }
                _ => {
                    flush_span(&mut spans, &mut cur_span);
                    cur_span = Some(TextSpan {
                        x: start_x,
                        y: cy,
                        w,
                        text: chunk.clone(),
                        color: tok.color.clone(),
                        font,
                        href: tok.href.clone(),
                    });
                }
            }
            if let Some(href) = &tok.href {
                match links.last_mut() {
                    Some(l)
                        if l.href == *href
                            && (l.y - cy).abs() < 0.5
                            && start_x <= l.x + l.w + space_w + 1.0 =>
                    {
                        l.w = start_x + w - l.x;
                        l.text.push(' ');
                        l.text.push_str(&chunk);
                    }
                    _ => links.push(LinkRect {
                        x: start_x,
                        y: cy,
                        w,
                        h: line_h,
                        href: href.clone(),
                        text: chunk.clone(),
                    }),
                }
            }
            cx = start_x + w;
        }
    }
    flush_span(&mut spans, &mut cur_span);
    if !line_text.is_empty() {
        lines.push(line_text);
    }
    let h = lines.len().max(1) as f32 * line_h;
    let mut node = BoxNode::leaf("#text", x, y, inner, h, style.clone());
    node.text = Some(lines.join("\n"));
    node.spans = spans;
    node.links = links;
    node
}

fn layout_el(
    el: &Element,
    rules: &[Rule],
    parent: &BTreeMap<String, String>,
    x: f32,
    y: f32,
    avail: f32,
) -> BoxNode {
    let style = style_for(el, rules, parent);
    let pad = px(style.get("padding"), 0.0);
    let margin = px(style.get("margin"), 0.0);
    let font = px(style.get("font-size"), 16.0);
    let w = px(style.get("width"), avail - margin * 2.0).min(avail - margin * 2.0).max(0.0);
    let inner = (w - pad * 2.0).max(10.0);
    let mut cy = y + margin + pad;
    let mut children = vec![];
    let base_color = style.get("color").cloned().unwrap_or_else(|| "#111111".into());
    // An anchor laid out as a block child still needs its link rect:
    // route it through the inline run path with its href.
    if el.tag == "a" && el.attr("href").is_some() {
        let mut tokens = vec![];
        collect_tokens(&Node::Element(el.clone()), rules, parent, &None, &base_color, &mut tokens);
        if !tokens.is_empty() {
            let run = layout_inline_run(tokens, x + margin + pad, cy, inner, font, &style);
            cy += run.h;
            children.push(run);
        }
        let content_h = (cy - (y + margin + pad)).max(font * 1.35);
        let h = px(style.get("height"), content_h + pad * 2.0);
        let mut node = BoxNode::leaf(&el.tag, x + margin, y + margin, w, h, style);
        node.children = children;
        return node;
    }
    let mut idx = 0;
    while idx < el.children.len() {
        let is_inline = |n: &Node| match n {
            Node::Text(_) => true,
            Node::Element(e) => INLINE.contains(&e.tag.as_str()),
        };
        if is_inline(&el.children[idx]) {
            let mut tokens = vec![];
            while idx < el.children.len() && is_inline(&el.children[idx]) {
                collect_tokens(&el.children[idx], rules, &style, &None, &base_color, &mut tokens);
                idx += 1;
            }
            if !tokens.is_empty() {
                let run = layout_inline_run(tokens, x + margin + pad, cy, inner, font, &style);
                cy += run.h;
                children.push(run);
            }
            continue;
        }
        if let Node::Element(e) = &el.children[idx] {
            if !HIDDEN.contains(&e.tag.as_str()) {
                let b = layout_el(e, rules, &style, x + margin + pad, cy, inner);
                cy += b.h + px(b.style.get("margin"), 0.0) * 2.0;
                children.push(b);
            }
        }
        idx += 1;
    }
    let content_h = (cy - (y + margin + pad)).max(font * 1.35);
    let h = px(style.get("height"), content_h + pad * 2.0);
    let mut node = BoxNode::leaf(&el.tag, x + margin, y + margin, w, h, style);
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
        assert!(root.link_at(2.0, 2.0).is_none() || root.link_at(790.0, 300.0).is_none());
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
}
