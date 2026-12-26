//! Window shell slice. State and chrome paint only: tabs, address bar,
//! history, viewport resize and scroll. No OS window yet; the chrome plus
//! page paints to SVG so the shell is testable headless. A winit style OS
//! window is the next shell slice and must not change this state model.
use crate::layout::BoxNode;
use crate::render;

pub const CHROME_H: f32 = 96.0;

#[derive(Debug, Clone)]
pub struct Tab {
    pub url: String,
    pub title: String,
    pub history: Vec<String>,
    pub history_index: usize,
    pub scroll_y: f32,
}

impl Tab {
    pub fn new(url: &str, title: &str) -> Tab {
        Tab { url: url.into(), title: title.into(), history: vec![url.into()], history_index: 0, scroll_y: 0.0 }
    }
    pub fn navigate(&mut self, url: &str) {
        self.history.truncate(self.history_index + 1);
        self.history.push(url.into());
        self.history_index += 1;
        self.url = url.into();
        self.scroll_y = 0.0;
    }
    pub fn back(&mut self) -> Option<&str> {
        if self.history_index == 0 {
            return None;
        }
        self.history_index -= 1;
        self.url = self.history[self.history_index].clone();
        self.scroll_y = 0.0;
        Some(&self.url)
    }
    pub fn forward(&mut self) -> Option<&str> {
        if self.history_index + 1 >= self.history.len() {
            return None;
        }
        self.history_index += 1;
        self.url = self.history[self.history_index].clone();
        self.scroll_y = 0.0;
        Some(&self.url)
    }
    pub fn can_back(&self) -> bool {
        self.history_index > 0
    }
    pub fn can_forward(&self) -> bool {
        self.history_index + 1 < self.history.len()
    }
}

#[derive(Debug, Clone)]
pub struct Window {
    pub width: f32,
    pub height: f32,
    pub tabs: Vec<Tab>,
    pub active: usize,
}

impl Window {
    pub fn new(width: f32, height: f32, first: Tab) -> Window {
        Window { width: width.max(320.0), height: height.max(240.0), tabs: vec![first], active: 0 }
    }
    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width.clamp(320.0, 7680.0);
        self.height = height.clamp(240.0, 4320.0);
    }
    pub fn viewport_height(&self) -> f32 {
        (self.height - CHROME_H).max(0.0)
    }
    pub fn scroll_by(&mut self, delta: f32, page_height: f32) {
        let max = (page_height - self.viewport_height()).max(0.0);
        let tab = &mut self.tabs[self.active];
        tab.scroll_y = (tab.scroll_y + delta).clamp(0.0, max);
    }
    pub fn open_tab(&mut self, tab: Tab) {
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
    }
    pub fn close_tab(&mut self, index: usize) -> bool {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return false;
        }
        self.tabs.remove(index);
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        true
    }
    /// Paint chrome (tab strip, nav buttons, address pill) plus the page
    /// box tree translated by scroll, clipped to the viewport.
    pub fn paint_svg(&self, page: &BoxNode) -> String {
        let tab = &self.tabs[self.active];
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"0 0 {:.0} {:.0}\">\n",
            self.width, self.height, self.width, self.height
        );
        s.push_str(&format!("<rect width=\"{:.0}\" height=\"{:.0}\" fill=\"#0a0a0b\"/>\n", self.width, self.height));
        // tab strip
        for (i, t) in self.tabs.iter().enumerate() {
            let x = 12.0 + i as f32 * 220.0;
            let fill = if i == self.active { "#1c1c1f" } else { "#121214" };
            s.push_str(&format!(
                "<rect x=\"{x:.0}\" y=\"10\" width=\"208\" height=\"34\" rx=\"10\" fill=\"{fill}\"/>\n<text x=\"{:.0}\" y=\"32\" font-family=\"sans-serif\" font-size=\"13\" fill=\"#f4f4f2\">{}</text>\n",
                x + 14.0,
                esc(&truncate(&t.title, 26))
            ));
        }
        // nav buttons + address pill
        let back_fill = if tab.can_back() { "#f4f4f2" } else { "#52525b" };
        let fwd_fill = if tab.can_forward() { "#f4f4f2" } else { "#52525b" };
        s.push_str(&format!(
            "<text x=\"18\" y=\"76\" font-family=\"sans-serif\" font-size=\"20\" fill=\"{back_fill}\">&#8592;</text>\n<text x=\"48\" y=\"76\" font-family=\"sans-serif\" font-size=\"20\" fill=\"{fwd_fill}\">&#8594;</text>\n<rect x=\"84\" y=\"54\" width=\"{:.0}\" height=\"34\" rx=\"17\" fill=\"#1c1c1f\"/>\n<text x=\"102\" y=\"76\" font-family=\"sans-serif\" font-size=\"13\" fill=\"#c8f169\">{}</text>\n",
            (self.width - 100.0).max(80.0),
            esc(&truncate(&tab.url, 90))
        ));
        // page viewport, clipped and scrolled
        s.push_str(&format!(
            "<defs><clipPath id=\"vp\"><rect x=\"0\" y=\"{CHROME_H:.0}\" width=\"{:.0}\" height=\"{:.0}\"/></clipPath></defs>\n<g clip-path=\"url(#vp)\" transform=\"translate(0 {:.1})\">\n",
            self.width,
            self.viewport_height(),
            CHROME_H - tab.scroll_y
        ));
        s.push_str(&render::paint_fragment(page));
        s.push_str("</g>\n</svg>\n");
        s
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
    }
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_back_forward() {
        let mut t = Tab::new("http://a/", "A");
        t.navigate("http://b/");
        t.navigate("http://c/");
        assert_eq!(t.back(), Some("http://b/"));
        assert_eq!(t.back(), Some("http://a/"));
        assert_eq!(t.back(), None);
        assert_eq!(t.forward(), Some("http://b/"));
        t.navigate("http://d/"); // truncates forward entry c
        assert!(!t.can_forward());
        assert_eq!(t.url, "http://d/");
    }
    #[test]
    fn resize_and_scroll_clamp() {
        let mut w = Window::new(800.0, 600.0, Tab::new("http://a/", "A"));
        w.resize(10.0, 10.0);
        assert_eq!((w.width, w.height), (320.0, 240.0));
        w.resize(800.0, 600.0);
        w.scroll_by(10000.0, 1000.0);
        assert_eq!(w.tabs[0].scroll_y, 1000.0 - w.viewport_height());
        w.scroll_by(-10000.0, 1000.0);
        assert_eq!(w.tabs[0].scroll_y, 0.0);
    }
    #[test]
    fn tabs_open_close() {
        let mut w = Window::new(800.0, 600.0, Tab::new("http://a/", "A"));
        assert!(!w.close_tab(0)); // last tab stays
        w.open_tab(Tab::new("http://b/", "B"));
        assert_eq!(w.active, 1);
        assert!(w.close_tab(1));
        assert_eq!(w.active, 0);
    }
}
