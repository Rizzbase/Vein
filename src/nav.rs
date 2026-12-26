//! Navigation decisions for proof 0.0.4: address parsing, href
//! resolution, blocked schemes and the history stack. Blood owns the
//! numeric decisions in blood/src/vein.blood (scheme class, history
//! bounds); strings still live in this Rust mirror, honestly.
//!
//! Scheme classes mirror Blood: 1 http, 2 https, 3 local file path,
//! 0 blocked. Only http and https web links open. A relative link on a
//! local file page resolves to a sibling local file so offline proofs
//! work; an explicit file: link is blocked like every other scheme.

use crate::net::Url;

#[allow(dead_code)]
pub const SCHEME_BLOCKED: u64 = 0;
pub const SCHEME_HTTP: u64 = 1;
pub const SCHEME_HTTPS: u64 = 2;
pub const SCHEME_LOCAL: u64 = 3;

pub fn scheme_class(scheme: &str) -> u64 {
    match scheme.to_ascii_lowercase().as_str() {
        "http" => SCHEME_HTTP,
        "https" => SCHEME_HTTPS,
        _ => SCHEME_BLOCKED,
    }
}

pub fn is_web_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

fn blocked(scheme: &str) -> String {
    format!("Blocked link scheme: {scheme}: Vein only opens http and https links.")
}

/// Split a leading scheme like `javascript:` or `mailto:` off a string.
/// Returns None for plain paths and host:port forms.
fn leading_scheme(s: &str) -> Option<String> {
    let colon = s.find(':')?;
    let head = &s[..colon];
    if head.is_empty()
        || !head.chars().next().unwrap().is_ascii_alphabetic()
        || !head.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    {
        return None;
    }
    // host:port or localhost:3000 is an address, not a scheme.
    let rest = &s[colon + 1..];
    if rest.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
        && !rest.starts_with("//")
    {
        return None;
    }
    Some(head.to_ascii_lowercase())
}

/// Parse what the user typed in the address bar into a navigable target.
/// Bare domains get https. Search text gets a plain message, never a
/// fake search. Local file paths ending .html/.htm stay local.
pub fn parse_address(input: &str) -> Result<String, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("Type an address first, like example.com".into());
    }
    if s.chars().any(|c| c.is_whitespace()) {
        return Err(
            "Vein has no search yet. Type a domain like example.com or a full https address."
                .into(),
        );
    }
    if is_web_url(s) {
        return Url::parse(s).map(|u| u.display());
    }
    if let Some(scheme) = leading_scheme(s) {
        return Err(blocked(&scheme));
    }
    if s.ends_with(".html") || s.ends_with(".htm") {
        return Ok(s.to_string());
    }
    let host_part = s.split('/').next().unwrap_or(s);
    let host = host_part.split(':').next().unwrap_or(host_part);
    if host == "localhost" || host == "127.0.0.1" {
        return Url::parse(&format!("http://{s}")).map(|u| u.display());
    }
    let looks_like_domain = host.contains('.')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host.rsplit('.').next().map(|t| t.len() >= 2).unwrap_or(false);
    if looks_like_domain {
        return Url::parse(&format!("https://{s}")).map(|u| u.display());
    }
    Err("Vein has no search yet. Type a domain like example.com or a full https address.".into())
}

/// Resolve an href against the current page address (web URL or local
/// file path). Returns the absolute target or a plain blocked message.
pub fn resolve_href(base: &str, href: &str) -> Result<String, String> {
    let href = href.trim();
    if href.is_empty() {
        return Err("Empty link. Nothing to open.".into());
    }
    if let Some(frag) = href.strip_prefix('#') {
        let base_no_frag = base.split('#').next().unwrap_or(base);
        return Ok(format!("{base_no_frag}#{frag}"));
    }
    if is_web_url(href) {
        return Url::parse(href).map(|u| u.display());
    }
    if let Some(scheme) = leading_scheme(href) {
        return Err(blocked(&scheme));
    }
    if is_web_url(base) {
        let base_url = Url::parse(base)?;
        if let Some(rest) = href.strip_prefix("//") {
            return Url::parse(&format!("{}://{}", base_url.scheme, rest)).map(|u| u.display());
        }
        if href.starts_with('/') {
            return Ok(Url { path: normalize_path(href), ..base_url }.display());
        }
        if let Some(query) = href.strip_prefix('?') {
            let path_only = base_url.path.split('?').next().unwrap_or("/");
            return Ok(Url { path: format!("{path_only}?{query}"), ..base_url }.display());
        }
        // Relative to the directory of the current path.
        let path_only = base_url.path.split(['?', '#']).next().unwrap_or("/");
        let dir = match path_only.rfind('/') {
            Some(i) => &path_only[..=i],
            None => "/",
        };
        return Ok(Url { path: normalize_path(&format!("{dir}{href}")), ..base_url }.display());
    }
    // Local file base: relative links stay local files.
    if href.starts_with("//") {
        return Url::parse(&format!("https:{href}")).map(|u| u.display());
    }
    if href.starts_with('/') {
        return Ok(normalize_path(href));
    }
    let base_no_frag = base.split('#').next().unwrap_or(base);
    let dir = match base_no_frag.rfind('/') {
        Some(i) => &base_no_frag[..=i],
        None => "",
    };
    Ok(normalize_path(&format!("{dir}{href}")))
}

/// Collapse `.` and `..` segments, keep query and fragment untouched.
pub fn normalize_path(path: &str) -> String {
    let (path_part, suffix) = match path.find(['?', '#']) {
        Some(i) => (&path[..i], &path[i..]),
        None => (path, ""),
    };
    let absolute = path_part.starts_with('/');
    let mut parts: Vec<&str> = vec![];
    for seg in path_part.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    let joined = parts.join("/");
    let mut out = if absolute { format!("/{joined}") } else { joined };
    if (path_part.ends_with('/') || path_part.ends_with("/..") || path_part.ends_with("/."))
        && !out.ends_with('/')
    {
        out.push('/');
    }
    if out.is_empty() {
        out = if absolute { "/".into() } else { ".".into() };
    }
    out.push_str(suffix);
    out
}

/// History stack. Bounds decisions mirror Blood history_can_back and
/// history_can_forward on plain numbers.
#[derive(Debug, Clone)]
pub struct History {
    pub entries: Vec<String>,
    pub index: usize,
}

impl History {
    pub fn new(first: &str) -> History {
        History { entries: vec![first.into()], index: 0 }
    }
    pub fn current(&self) -> &str {
        &self.entries[self.index]
    }
    pub fn can_back(&self) -> bool {
        self.index > 0
    }
    pub fn can_forward(&self) -> bool {
        self.index + 1 < self.entries.len()
    }
    /// New navigation truncates any forward entries.
    pub fn push(&mut self, url: &str) {
        if url == self.current() {
            return;
        }
        self.entries.truncate(self.index + 1);
        self.entries.push(url.into());
        self.index += 1;
    }
    pub fn back_target(&self) -> Option<String> {
        if self.can_back() {
            Some(self.entries[self.index - 1].clone())
        } else {
            None
        }
    }
    pub fn forward_target(&self) -> Option<String> {
        if self.can_forward() {
            Some(self.entries[self.index + 1].clone())
        } else {
            None
        }
    }
    pub fn move_back(&mut self) {
        if self.can_back() {
            self.index -= 1;
        }
    }
    pub fn move_forward(&mut self) {
        if self.can_forward() {
            self.index += 1;
        }
    }
    /// Replace current entry, used when a redirect lands elsewhere.
    pub fn replace_current(&mut self, url: &str) {
        self.entries[self.index] = url.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_parsing() {
        assert_eq!(parse_address("example.com").unwrap(), "https://example.com/");
        assert_eq!(
            parse_address("example.com/docs?page=1").unwrap(),
            "https://example.com/docs?page=1"
        );
        assert_eq!(parse_address("https://example.com").unwrap(), "https://example.com/");
        assert_eq!(parse_address("http://127.0.0.1:8080/a").unwrap(), "http://127.0.0.1:8080/a");
        assert_eq!(parse_address("localhost:3000").unwrap(), "http://localhost:3000/");
        assert_eq!(parse_address("examples/nav.html").unwrap(), "examples/nav.html");
        assert!(parse_address("how do browsers work").unwrap_err().contains("no search"));
        assert!(parse_address("justoneword").unwrap_err().contains("no search"));
        assert!(parse_address("").is_err());
    }

    #[test]
    fn blocked_schemes_plain() {
        for bad in [
            "javascript:alert(1)",
            "data:text/html,hi",
            "mailto:a@example.com",
            "tel:+123",
            "file:///etc/passwd",
            "ftp://example.com/x",
        ] {
            let e = resolve_href("https://example.com/", bad).unwrap_err();
            assert!(e.contains("Blocked link scheme"), "{bad}: {e}");
            assert!(parse_address(bad).is_err(), "{bad}");
        }
        assert_eq!(scheme_class("https"), SCHEME_HTTPS);
        assert_eq!(scheme_class("javascript"), SCHEME_BLOCKED);
    }

    #[test]
    fn href_resolution_web() {
        let base = "https://example.com/docs/guide/page.html?x=1";
        assert_eq!(resolve_href(base, "next.html").unwrap(), "https://example.com/docs/guide/next.html");
        assert_eq!(resolve_href(base, "../index.html").unwrap(), "https://example.com/docs/index.html");
        assert_eq!(resolve_href(base, "/root").unwrap(), "https://example.com/root");
        assert_eq!(resolve_href(base, "//other.com/a").unwrap(), "https://other.com/a");
        assert_eq!(resolve_href(base, "https://iana.org/").unwrap(), "https://iana.org/");
        assert_eq!(resolve_href(base, "?y=2").unwrap(), "https://example.com/docs/guide/page.html?y=2");
        assert_eq!(
            resolve_href(base, "#top").unwrap(),
            "https://example.com/docs/guide/page.html?x=1#top"
        );
        assert_eq!(resolve_href(base, "./a/../b").unwrap(), "https://example.com/docs/guide/b");
    }

    #[test]
    fn href_resolution_local() {
        assert_eq!(
            resolve_href("examples/nav.html", "nav-target.html").unwrap(),
            "examples/nav-target.html"
        );
        assert_eq!(resolve_href("examples/nav.html", "../README.md").unwrap(), "README.md");
        assert_eq!(
            resolve_href("examples/nav.html", "https://example.com/").unwrap(),
            "https://example.com/"
        );
    }

    #[test]
    fn history_stack_truncates_forward() {
        let mut h = History::new("https://a/");
        h.push("https://b/");
        h.push("https://c/");
        assert!(h.can_back() && !h.can_forward());
        h.move_back();
        assert_eq!(h.current(), "https://b/");
        assert_eq!(h.forward_target().as_deref(), Some("https://c/"));
        h.push("https://d/"); // back then new navigation drops c
        assert_eq!(h.entries, vec!["https://a/", "https://b/", "https://d/"]);
        assert!(!h.can_forward());
        h.move_back();
        h.move_back();
        assert!(!h.can_back());
        assert_eq!(h.back_target(), None);
        h.push("https://a/"); // same as current after moves? current is a, no dup
        assert_eq!(h.entries.len(), 3);
    }
}
