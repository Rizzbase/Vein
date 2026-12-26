use crate::css::px;
use crate::layout::BoxNode;
pub fn svg(root: &BoxNode) -> String {
    let mut s=format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"0 0 {:.0} {:.0}\">\n",root.w,root.h,root.w,root.h);
    paint(root, &mut s);
    s.push_str("</svg>\n");
    s
}
pub fn paint_fragment(root: &BoxNode) -> String {
    let mut s = String::new();
    paint(root, &mut s);
    s
}
fn paint(b: &BoxNode, out: &mut String) {
    if let Some(bg) = b
        .style
        .get("background")
        .or_else(|| b.style.get("background-color"))
    {
        let rx = crate::css::px(b.style.get("border-radius"), 0.0);
        out.push_str(&format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"{:.0}\" fill=\"{}\"/>\n",b.x,b.y,b.w,b.h,rx,esc(bg)));
    }
    if let Some(img) = &b.image {
        match &img.data {
            Some(data) => {
                out.push_str(&format!("<image x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" preserveAspectRatio=\"none\" href=\"data:{};base64,{}\"/>\n",b.x,b.y,b.w,b.h,data.mime,base64_encode(&data.encoded)));
            }
            None => {
                out.push_str(&format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#f0f0f0\" stroke=\"#999999\"/>\n",b.x,b.y,b.w,b.h));
                let label = if img.alt.is_empty() {
                    "[image]".to_string()
                } else {
                    img.alt.clone()
                };
                out.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"sans-serif\" font-size=\"13\" fill=\"#555555\">{}</text>\n",b.x+6.0,b.y+20.0,esc(&label)));
            }
        }
        return;
    }
    if !b.spans.is_empty() {
        for sp in &b.spans {
            let deco = if sp.href.is_some() {
                " text-decoration=\"underline\""
            } else {
                ""
            };
            out.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"sans-serif\" font-size=\"{:.0}\" fill=\"{}\"{}>{}</text>\n",sp.x,sp.y+sp.font,sp.font,esc(&sp.color),deco,esc(&sp.text)));
        }
    } else if let Some(text) = &b.text {
        let font = px(b.style.get("font-size"), 16.0);
        let color = b
            .style
            .get("color")
            .map(|s| s.as_str())
            .unwrap_or("#111111");
        for (i, line) in text.lines().enumerate() {
            out.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"sans-serif\" font-size=\"{:.0}\" fill=\"{}\">{}</text>\n",b.x,b.y+font+(i as f32*font*1.35),font,esc(color),esc(line)));
        }
    }
    for c in &b.children {
        paint(c, out);
    }
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\"', "&quot;")
}
pub fn dump(b: &BoxNode, depth: usize, out: &mut String) {
    out.push_str(&format!(
        "{}{} x={:.0} y={:.0} w={:.0} h={:.0}{}\n",
        "  ".repeat(depth),
        b.tag,
        b.x,
        b.y,
        b.w,
        b.h,
        b.text
            .as_ref()
            .map(|t| format!(" {:?}", t))
            .unwrap_or_default()
    ));
    for c in &b.children {
        dump(c, depth + 1, out);
    }
}

fn base64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | (b[2] as u32);
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}
