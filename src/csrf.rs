//! State-changing requests must come from this host. Browsers set `Origin`
//! on form posts and will not let a page choose another site's origin.
//! `SameSite=Lax` already withholds the cookie on cross-site posts; this is
//! the second check.

use axum::http::{header, HeaderMap};

pub(crate) fn request_allowed(headers: &HeaderMap) -> bool {
    let Some(host) = header_str(headers, header::HOST) else {
        return false;
    };
    if !host_ok(host) {
        return false;
    }
    if let Some(origin) = header_str(headers, header::ORIGIN) {
        return origin_host(origin) == Some(host);
    }
    if let Some(referer) = header_str(headers, header::REFERER) {
        return referer_matches(referer, host);
    }
    false
}

fn header_str(headers: &HeaderMap, name: axum::http::HeaderName) -> Option<&str> {
    headers.get(name)?.to_str().ok()
}

fn host_ok(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 255
        && !host.bytes().any(|byte| {
            byte.is_ascii_whitespace() || matches!(byte, b'/' | b'\\' | b'@' | b'?' | b'#')
        })
}

fn origin_host(origin: &str) -> Option<&str> {
    let rest = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))?;
    if !host_ok(rest) {
        return None;
    }
    Some(rest)
}

fn referer_matches(referer: &str, host: &str) -> bool {
    let Some(rest) = referer
        .strip_prefix("https://")
        .or_else(|| referer.strip_prefix("http://"))
    else {
        return false;
    };
    if rest == host {
        return true;
    }
    rest.len() > host.len()
        && rest.as_bytes().get(host.len()) == Some(&b'/')
        && rest.starts_with(host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn map(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.insert(*name, HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    #[test]
    fn matching_origin_or_referer_is_allowed() {
        let host = "127.0.0.1:3000";
        assert!(request_allowed(&map(&[
            ("host", host),
            ("origin", "http://127.0.0.1:3000"),
        ])));
        assert!(request_allowed(&map(&[
            ("host", host),
            ("referer", "http://127.0.0.1:3000/product/waterline-tee"),
        ])));
        assert!(request_allowed(&map(&[
            ("host", "localhost:3000"),
            ("origin", "http://localhost:3000"),
        ])));
    }

    #[test]
    fn cross_site_and_missing_origin_are_refused() {
        let host = &[("host", "127.0.0.1:3000")];
        assert!(!request_allowed(&map(host)));
        assert!(!request_allowed(&map(&[
            ("host", "127.0.0.1:3000"),
            ("origin", "http://evil.example"),
        ])));
        assert!(!request_allowed(&map(&[
            ("host", "127.0.0.1:3000"),
            ("origin", "http://127.0.0.1:3000.evil"),
        ])));
        assert!(!request_allowed(&map(&[
            ("host", "127.0.0.1:3000"),
            ("origin", "http://127.0.0.1:3000/bag"),
        ])));
        assert!(!request_allowed(&map(&[
            ("host", "127.0.0.1:3000"),
            ("origin", "null"),
        ])));
        assert!(!request_allowed(&map(&[
            ("host", "127.0.0.1:3000"),
            ("referer", "http://127.0.0.1:3000.evil/phish"),
        ])));
        assert!(!request_allowed(&map(&[
            ("host", "localhost"),
            ("origin", "http://localhost.evil"),
        ])));
        assert!(!request_allowed(&map(&[(
            "origin",
            "http://127.0.0.1:3000"
        )])));
    }
}
