//! Authenticated bag cookie. The payload is the catalogue slugs and
//! quantities; prices are not stored. HMAC-SHA256 is the integrity check.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::bag::Bag;

type HmacSha256 = Hmac<Sha256>;

pub(crate) const MAX_TOKEN_LEN: usize = 1024;
const COOKIE_NAME: &str = "keel_bag";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Presented {
    Absent,
    Invalid,
    Bag(Bag),
}

pub(crate) fn seal(key: &[u8], bag: &Bag) -> Option<String> {
    if key.len() < 16 {
        return None;
    }
    let payload = bag.encode();
    let sig = mac(key, payload.as_bytes())?;
    let token = format!(
        "v1.{}.{}",
        URL_SAFE_NO_PAD.encode(payload.as_bytes()),
        URL_SAFE_NO_PAD.encode(sig)
    );
    if token.len() > MAX_TOKEN_LEN || !token_charset_ok(&token) {
        return None;
    }
    Some(token)
}

pub(crate) fn open(key: &[u8], token: &str) -> Option<Bag> {
    if key.len() < 16 || token.len() > MAX_TOKEN_LEN || !token_charset_ok(token) {
        return None;
    }
    let mut parts = token.split('.');
    let version = parts.next()?;
    let payload_b64 = parts.next()?;
    let sig_b64 = parts.next()?;
    if parts.next().is_some() || version != "v1" {
        return None;
    }
    let payload = URL_SAFE_NO_PAD.decode(payload_b64).ok()?;
    let sig = URL_SAFE_NO_PAD.decode(sig_b64).ok()?;
    if sig.len() != 32 || payload.len() > 512 {
        return None;
    }
    verify(key, &payload, &sig)?;
    let text = std::str::from_utf8(&payload).ok()?;
    Bag::decode(text)
}

pub(crate) fn read_cookie(key: &[u8], header: Option<&str>) -> Presented {
    let Some(header) = header else {
        return Presented::Absent;
    };
    match extract_token(header) {
        TokenLookup::Absent => Presented::Absent,
        TokenLookup::Invalid => Presented::Invalid,
        TokenLookup::Token(token) => match open(key, token) {
            Some(bag) => Presented::Bag(bag),
            None => Presented::Invalid,
        },
    }
}

pub(crate) fn set_cookie(token: &str, secure: bool) -> Option<String> {
    if !token_charset_ok(token) {
        return None;
    }
    Some(format!(
        "{COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age=2592000{}",
        secure_attr(secure)
    ))
}

pub(crate) fn clear_cookie(secure: bool) -> String {
    format!(
        "{COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{}",
        secure_attr(secure)
    )
}

fn secure_attr(secure: bool) -> &'static str {
    if secure {
        "; Secure"
    } else {
        ""
    }
}

enum TokenLookup<'a> {
    Absent,
    Invalid,
    Token(&'a str),
}

/// A header with no `keel_bag` is absent. Duplicates, an empty value, or an
/// oversized value are invalid so the caller can drop the cookie.
fn extract_token(header: &str) -> TokenLookup<'_> {
    if header.len() > 4096 {
        return TokenLookup::Invalid;
    }
    let mut found: Option<&str> = None;
    for part in header.split(';') {
        let part = part.trim();
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        if name.trim() != COOKIE_NAME {
            continue;
        }
        if found.is_some() || value.is_empty() || value.len() > MAX_TOKEN_LEN {
            return TokenLookup::Invalid;
        }
        found = Some(value.trim());
    }
    match found {
        Some(token) => TokenLookup::Token(token),
        None => TokenLookup::Absent,
    }
}

fn token_charset_ok(token: &str) -> bool {
    !token.is_empty()
        && token.bytes().all(
            |byte| matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.'),
        )
}

fn mac(key: &[u8], payload: &[u8]) -> Option<[u8; 32]> {
    let mut mac = HmacSha256::new_from_slice(key).ok()?;
    mac.update(payload);
    let bytes = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Some(out)
}

fn verify(key: &[u8], payload: &[u8], sig: &[u8]) -> Option<()> {
    let mut mac = HmacSha256::new_from_slice(key).ok()?;
    mac.update(payload);
    mac.verify_slice(sig).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = b"test-bag-key-0001";

    #[test]
    fn round_trip_and_tamper() {
        let bag = Bag::new().add("waterline-tee", 2).unwrap();
        let token = seal(KEY, &bag).unwrap();
        assert_eq!(open(KEY, &token).unwrap().encode(), "waterline-tee=2");
        assert!(open(b"another-test-key!", &token).is_none());

        let mut chars = token.into_bytes();
        let last = chars.len() - 1;
        chars[last] ^= 0x1;
        let tampered = String::from_utf8(chars).unwrap();
        assert!(open(KEY, &tampered).is_none());

        assert!(open(KEY, "v1.YQ.YQ").is_none());
        assert!(open(KEY, "").is_none());
        assert!(seal(b"short", &bag).is_none());
    }

    #[test]
    fn cookie_header_parsing() {
        let bag = Bag::new().add("ballast-overshirt", 1).unwrap();
        let token = seal(KEY, &bag).unwrap();
        let header = format!("theme=light; keel_bag={token}; other=1");
        match read_cookie(KEY, Some(&header)) {
            Presented::Bag(read) => assert_eq!(read.encode(), "ballast-overshirt=1"),
            other => panic!("expected bag, got {other:?}"),
        }
        assert_eq!(read_cookie(KEY, None), Presented::Absent);
        assert_eq!(read_cookie(KEY, Some("theme=light")), Presented::Absent);
        assert_eq!(
            read_cookie(KEY, Some(&format!("keel_bag={token}; keel_bag={token}"))),
            Presented::Invalid
        );
        assert_eq!(read_cookie(KEY, Some("keel_bag=nope")), Presented::Invalid);
    }

    #[test]
    fn sealed_payload_has_no_price() {
        let bag = Bag::new().add("waterline-tee", 1).unwrap();
        let token = seal(KEY, &bag).unwrap();
        let payload_b64 = token.split('.').nth(1).unwrap();
        let payload = URL_SAFE_NO_PAD.decode(payload_b64).unwrap();
        let text = String::from_utf8(payload).unwrap();
        assert_eq!(text, "waterline-tee=1");
        assert!(!text.contains("48"));
        let header = set_cookie(&token, false).unwrap();
        assert!(header.contains("HttpOnly"));
        assert!(header.contains("SameSite=Lax"));
        assert!(!header.contains("Secure"));
        assert!(set_cookie(&token, true).unwrap().contains("Secure"));
        assert!(clear_cookie(false).contains("Max-Age=0"));
        assert!(set_cookie("bad token", false).is_none());
    }
}
