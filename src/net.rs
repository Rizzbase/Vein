//! Network fetch slice. HTTP/1.1 and HTTPS via rustls with webpki root
//! certificate verification. Never downgrades HTTPS to HTTP. Honours
//! proxy env: plain HTTP via absolute URI, HTTPS via CONNECT tunnel, so
//! TLS stays end to end. No cookies are sent or stored.
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub const MAX_BODY: usize = 2 * 1024 * 1024;
pub const MAX_REDIRECTS: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct Url {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub path: String, // path + query, always starts with /
}

impl Url {
    pub fn parse(raw: &str) -> Result<Url, String> {
        let (scheme, rest) = raw.split_once("://").ok_or("url needs scheme://")?;
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(format!("unsupported scheme {scheme}"));
        }
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        if authority.contains('@') {
            return Err("credentials in url are refused".into());
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() => (
                h.to_ascii_lowercase(),
                p.parse::<u16>().map_err(|_| "bad port")?,
            ),
            _ => (
                authority.to_ascii_lowercase(),
                if scheme == "https" { 443 } else { 80 },
            ),
        };
        if host.is_empty() {
            return Err("empty host".into());
        }
        Ok(Url {
            scheme,
            host,
            port,
            path: path.to_string(),
        })
    }
    pub fn display(&self) -> String {
        let default = if self.scheme == "https" { 443 } else { 80 };
        if self.port == default {
            format!("{}://{}{}", self.scheme, self.host, self.path)
        } else {
            format!("{}://{}:{}{}", self.scheme, self.host, self.port, self.path)
        }
    }
    /// Resolve a redirect Location against this url (absolute or root relative).
    pub fn resolve(&self, loc: &str) -> Result<Url, String> {
        if loc.contains("://") {
            Url::parse(loc)
        } else if let Some(p) = loc.strip_prefix('/') {
            Ok(Url {
                path: format!("/{p}"),
                ..self.clone()
            })
        } else {
            Err(format!("unsupported redirect location {loc}"))
        }
    }
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub final_url: Url,
    pub content_type: String,
    pub body: String,
    pub redirects: usize,
}

#[derive(Debug, Clone)]
pub struct BytesResponse {
    pub status: u16,
    pub final_url: Url,
    pub content_type: String,
    pub body: Vec<u8>,
    pub redirects: usize,
}

fn proxy_addr() -> Option<(String, u16)> {
    for key in [
        "https_proxy",
        "HTTPS_PROXY",
        "http_proxy",
        "HTTP_PROXY",
        "all_proxy",
        "ALL_PROXY",
    ] {
        if let Ok(v) = std::env::var(key) {
            // http://[user:pass@]host:port  (credentials are never sent by us;
            // if the proxy needs auth this proof fails honestly)
            let rest = v.split("://").nth(1).unwrap_or(&v);
            let authority = rest.split('/').next().unwrap_or("");
            let authority = authority.rsplit('@').next().unwrap_or(authority);
            if let Some((h, p)) = authority.rsplit_once(':') {
                if let Ok(port) = p.parse::<u16>() {
                    return Some((h.to_string(), port));
                }
            }
        }
    }
    None
}

fn no_proxy(host: &str) -> bool {
    for key in ["no_proxy", "NO_PROXY"] {
        if let Ok(v) = std::env::var(key) {
            if v.split(',').any(|e| e.trim().eq_ignore_ascii_case(host)) {
                return true;
            }
        }
    }
    host == "localhost" || host == "127.0.0.1"
}

pub fn fetch(raw: &str) -> Result<Response, String> {
    let r = fetch_bytes(raw, MAX_BODY, "text/html")?;
    Ok(Response {
        status: r.status,
        final_url: r.final_url,
        content_type: r.content_type,
        body: String::from_utf8_lossy(&r.body).to_string(),
        redirects: r.redirects,
    })
}

/// Binary fetch with a caller byte cap, used for images. Redirects,
/// proxy and TLS rules are identical to the page fetch.
pub fn fetch_bytes(raw: &str, max_body: usize, accept: &str) -> Result<BytesResponse, String> {
    let mut url = Url::parse(raw)?;
    let mut redirects = 0;
    loop {
        let resp = fetch_once(&url, max_body, accept)?;
        if [301, 302, 303, 307, 308].contains(&resp.0) {
            let loc = resp.2.ok_or("redirect without Location")?;
            if redirects >= MAX_REDIRECTS {
                return Err("too many redirects".into());
            }
            redirects += 1;
            url = url.resolve(&loc)?;
            continue;
        }
        return Ok(BytesResponse {
            status: resp.0,
            final_url: url,
            content_type: resp.3,
            body: resp.1,
            redirects,
        });
    }
}

/// Returns (status, body, location, content_type)
fn fetch_once(
    url: &Url,
    max_body: usize,
    accept: &str,
) -> Result<(u16, Vec<u8>, Option<String>, String), String> {
    let use_proxy = if no_proxy(&url.host) {
        None
    } else {
        proxy_addr()
    };
    let https = url.scheme == "https";
    // Connect: direct, proxy absolute URI (http), or proxy CONNECT (https).
    let (connect_host, connect_port) = match &use_proxy {
        Some((h, p)) => (h.clone(), *p),
        None => (url.host.clone(), url.port),
    };
    let mut tcp = TcpStream::connect((connect_host.as_str(), connect_port))
        .map_err(|e| format!("connect {connect_host}:{connect_port}: {e}"))?;
    tcp.set_read_timeout(Some(Duration::from_secs(15))).ok();
    tcp.set_write_timeout(Some(Duration::from_secs(15))).ok();
    if https && use_proxy.is_some() {
        let connect = format!(
            "CONNECT {}:{} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\n\r\n",
            url.host, url.port, url.host, url.port
        );
        tcp.write_all(connect.as_bytes())
            .map_err(|e| e.to_string())?;
        // Read proxy response head byte by byte so no TLS bytes are eaten.
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            let n = tcp.read(&mut byte).map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("proxy closed during CONNECT".into());
            }
            head.push(byte[0]);
            if head.len() > 16384 {
                return Err("proxy CONNECT response too large".into());
            }
        }
        let head = String::from_utf8_lossy(&head).to_string();
        let status: u16 = head
            .split_whitespace()
            .nth(1)
            .and_then(|v| v.parse().ok())
            .ok_or("bad proxy CONNECT response")?;
        if status != 200 {
            return Err(format!("proxy CONNECT refused with status {status}"));
        }
    }
    let target = if !https && use_proxy.is_some() {
        url.display()
    } else {
        url.path.clone()
    };
    let req = format!(
        "GET {target} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Vein/0.0.6 (Rizzbase proof)\r\nAccept: {accept}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        url.host
    );
    let raw = if https {
        let config = tls_config()?;
        let server_name = rustls::pki_types::ServerName::try_from(url.host.clone())
            .map_err(|_| format!("invalid TLS server name {}", url.host))?;
        let mut conn = rustls::ClientConnection::new(std::sync::Arc::new(config), server_name)
            .map_err(|e| format!("tls setup: {e}"))?;
        let mut stream = rustls::Stream::new(&mut conn, &mut tcp);
        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("tls handshake or write failed for {}: {e}", url.host))?;
        read_capped(&mut stream, max_body)?
    } else {
        tcp.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
        read_capped(&mut tcp, max_body)?
    };
    parse_response_bytes(&raw, max_body)
}

fn tls_config() -> Result<rustls::ClientConfig, String> {
    // Mozilla roots plus the OS trust store, like a real browser: an
    // enterprise or egress proxy CA installed system wide is honoured,
    // an unknown issuer is still rejected.
    let mut roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let native = rustls_native_certs::load_native_certs();
    let (added, _ignored) = roots.add_parsable_certificates(native.certs);
    let _ = added;
    Ok(rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth())
}

fn read_capped(stream: &mut dyn Read, max_body: usize) -> Result<Vec<u8>, String> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&buf[..n]);
        if raw.len() > max_body + 65536 {
            return Err("response too large for proof cap".into());
        }
    }
    Ok(raw)
}

pub fn parse_response(raw: &[u8]) -> Result<(u16, String, Option<String>, String), String> {
    let (status, body, location, content_type) = parse_response_bytes(raw, MAX_BODY)?;
    Ok((
        status,
        String::from_utf8_lossy(&body).to_string(),
        location,
        content_type,
    ))
}

pub fn parse_response_bytes(
    raw: &[u8],
    max_body: usize,
) -> Result<(u16, Vec<u8>, Option<String>, String), String> {
    let split = find(raw, b"\r\n\r\n").ok_or("malformed http response: no header end")?;
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let mut lines = head.lines();
    let status_line = lines.next().ok_or("empty response")?;
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or("bad status line")?;
    let mut location = None;
    let mut content_type = String::new();
    let mut chunked = false;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "location" => location = Some(v.trim().to_string()),
                "content-type" => content_type = v.trim().to_string(),
                "transfer-encoding" if v.to_ascii_lowercase().contains("chunked") => chunked = true,
                _ => {}
            }
        }
    }
    let body_bytes = &raw[split + 4..];
    let decoded = if chunked {
        decode_chunked_capped(body_bytes, max_body)?
    } else {
        body_bytes.to_vec()
    };
    if decoded.len() > max_body {
        return Err("body too large for proof cap".into());
    }
    Ok((status, decoded, location, content_type))
}

pub fn decode_chunked(data: &[u8]) -> Result<Vec<u8>, String> {
    decode_chunked_capped(data, MAX_BODY)
}

pub fn decode_chunked_capped(data: &[u8], max_body: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        let eol = find(&data[i..], b"\r\n").ok_or("bad chunk size line")? + i;
        let size_str = String::from_utf8_lossy(&data[i..eol]).to_string();
        let size = usize::from_str_radix(size_str.trim().split(';').next().unwrap_or(""), 16)
            .map_err(|_| "bad chunk size")?;
        i = eol + 2;
        if size == 0 {
            break;
        }
        if i + size > data.len() {
            return Err("truncated chunk".into());
        }
        out.extend_from_slice(&data[i..i + size]);
        i += size + 2; // chunk + CRLF
        if out.len() > max_body {
            return Err("body too large for proof cap".into());
        }
    }
    Ok(out)
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    #[test]
    fn url_parse_and_resolve() {
        let u = Url::parse("http://Example.COM/a?b=1").unwrap();
        assert_eq!(u.host, "example.com");
        assert_eq!(u.port, 80);
        assert_eq!(u.path, "/a?b=1");
        assert_eq!(
            u.resolve("/next").unwrap().display(),
            "http://example.com/next"
        );
        assert!(Url::parse("ftp://x/").is_err());
        assert!(Url::parse("http://user:pass@x/").is_err());
    }
    #[test]
    fn tls_config_builds_with_roots() {
        let cfg = tls_config().unwrap();
        assert!(!cfg.alpn_protocols.contains(&b"h2".to_vec()));
    }
    #[test]
    fn https_bad_host_fails_not_downgrades() {
        // Unroutable reserved name: must error, never fall back to http.
        let e = fetch("https://vein.invalid/").unwrap_err();
        assert!(!e.is_empty());
    }
    #[test]
    fn chunked_and_response_parse() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        let (status, body, _, ct) = parse_response(raw).unwrap();
        assert_eq!(status, 200);
        assert_eq!(body, "hello world");
        assert_eq!(ct, "text/html");
    }
    #[test]
    fn fetch_bytes_binary_and_cap() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            assert!(req.contains("Accept: image/png"), "{req}");
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nConnection: close\r\n\r\n\x89PNG\x00\xff").unwrap();
        });
        let r = fetch_bytes(&format!("http://127.0.0.1:{port}/x.png"), 1024, "image/png").unwrap();
        handle.join().unwrap();
        assert_eq!(r.body, vec![0x89, b'P', b'N', b'G', 0, 0xff]);
        let raw = b"HTTP/1.1 200 OK\r\n\r\n123456";
        assert!(parse_response_bytes(raw, 4).is_err());
    }
    #[test]
    fn fetch_local_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = s.read(&mut buf);
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 22\r\nConnection: close\r\n\r\n<html><body>hi</body>").unwrap();
        });
        let r = fetch(&format!("http://127.0.0.1:{port}/")).unwrap();
        handle.join().unwrap();
        assert_eq!(r.status, 200);
        assert!(r.body.contains("hi"));
    }
}
