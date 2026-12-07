//! HTTP router. Prices are read from the catalogue at render time. The cookie
//! only carries slugs and quantities, and only after HMAC verification.

use std::fmt;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{from_fn, Next};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use zeroize::Zeroize;

use crate::bag::{Bag, BagError};
use crate::cookie::{self, Presented};
use crate::csrf;
use crate::money;
use crate::pages;

const CSS: &str = include_str!("../assets/site.css");
const CSP: &str = concat!(
    "default-src 'none'; ",
    "style-src 'self'; ",
    "img-src 'self'; ",
    "font-src 'self'; ",
    "form-action 'self'; ",
    "base-uri 'none'; ",
    "frame-ancestors 'none'; ",
    "object-src 'none'; ",
    "script-src 'none'"
);

struct SecretKey(Vec<u8>);

impl Drop for SecretKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretKey([redacted])")
    }
}

#[derive(Clone)]
pub struct AppState {
    key: Arc<SecretKey>,
    secure_cookie: bool,
}

impl fmt::Debug for AppState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppState")
            .field("key", &self.key)
            .field("secure_cookie", &self.secure_cookie)
            .finish()
    }
}

impl AppState {
    pub fn new(key: Vec<u8>, secure_cookie: bool) -> Result<Self, &'static str> {
        if !(16..=1024).contains(&key.len()) {
            return Err("bag key must be 16 to 1024 bytes");
        }
        Ok(Self {
            key: Arc::new(SecretKey(key)),
            secure_cookie,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindClass {
    Loopback,
    Wider,
    Invalid,
}

pub fn classify_bind(bind: &str) -> BindClass {
    if bind.is_empty() || bind.trim() != bind {
        return BindClass::Invalid;
    }
    if let Ok(addr) = bind.parse::<SocketAddr>() {
        return if addr.ip().is_loopback() {
            BindClass::Loopback
        } else {
            BindClass::Wider
        };
    }
    if let Some((host, port)) = bind.rsplit_once(':') {
        if host.eq_ignore_ascii_case("localhost")
            && !port.is_empty()
            && port.bytes().all(|byte| byte.is_ascii_digit())
            && port.len() <= 5
        {
            return BindClass::Loopback;
        }
    }
    BindClass::Invalid
}

/// Loopback may use an ephemeral key and an HTTP cookie so `cargo run` works
/// on this machine. Any other bind address has to bring its own secret and
/// mark the cookie Secure.
pub fn check_startup(
    bind: &str,
    secret_from_env: bool,
    secure_cookie: bool,
) -> Result<(), &'static str> {
    match classify_bind(bind) {
        BindClass::Invalid => Err("KEEL_BIND is not a valid socket address"),
        BindClass::Loopback => Ok(()),
        BindClass::Wider => {
            if !secret_from_env {
                return Err("KEEL_BAG_SECRET is required when KEEL_BIND is not loopback");
            }
            if !secure_cookie {
                return Err("KEEL_COOKIE_SECURE=1 is required when KEEL_BIND is not loopback");
            }
            Ok(())
        }
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(home))
        .route("/about", get(about))
        .route("/collection", get(collection))
        .route("/product/{slug}", get(product_page))
        .route("/bag", get(bag_page))
        .route("/bag/add", post(bag_add))
        .route("/bag/update", post(bag_update))
        .route("/bag/remove", post(bag_remove))
        .route("/health", get(health))
        .route("/assets/site.css", get(css))
        .fallback(not_found)
        .layer(DefaultBodyLimit::max(8 * 1024))
        .layer(from_fn(add_security_headers))
        .with_state(state)
}

async fn add_security_headers(request: axum::extract::Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    apply_security(response.headers_mut());
    response
}

async fn home(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (bag, clear) = view(&state, &headers);
    html(StatusCode::OK, pages::home(bag.count()), clear)
}

async fn about(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (bag, clear) = view(&state, &headers);
    html(StatusCode::OK, pages::about(bag.count()), clear)
}

async fn collection(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (bag, clear) = view(&state, &headers);
    html(StatusCode::OK, pages::collection(bag.count()), clear)
}

async fn product_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let (bag, clear) = view(&state, &headers);
    match crate::catalog::get(&slug) {
        Some(product) => html(StatusCode::OK, pages::product(product, bag.count()), clear),
        None => html(
            StatusCode::NOT_FOUND,
            pages::message(
                "Not found — KEEL",
                "That piece isn’t in the collection.",
                "The collection is still where you left it.",
                bag.count(),
            ),
            clear,
        ),
    }
}

async fn bag_page(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (bag, clear) = view(&state, &headers);
    let Some(priced) = money::price(&bag) else {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The total could not be calculated.",
            "Nothing was charged, and nothing is for sale yet.",
            0,
        );
    };
    html(StatusCode::OK, pages::bag(&priced, bag.count()), clear)
}

async fn bag_add(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    mutate(&state, &headers, &body, Op::Add)
}

async fn bag_update(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    mutate(&state, &headers, &body, Op::Update)
}

async fn bag_remove(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    mutate(&state, &headers, &body, Op::Remove)
}

async fn health() -> Response {
    let mut response = Response::new(Body::from("ok\n"));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    apply_common(response.headers_mut(), "no-store");
    response
}

async fn css() -> Response {
    let mut response = Response::new(Body::from(CSS));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/css; charset=utf-8"),
    );
    apply_common(response.headers_mut(), "public, max-age=3600");
    response
}

async fn not_found(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let (bag, clear) = view(&state, &headers);
    html(
        StatusCode::NOT_FOUND,
        pages::message(
            "Not found — KEEL",
            "That page isn’t here.",
            "The collection is still where you left it.",
            bag.count(),
        ),
        clear,
    )
}

#[derive(Clone, Copy)]
enum Op {
    Add,
    Update,
    Remove,
}

fn view(state: &AppState, headers: &HeaderMap) -> (Bag, Option<String>) {
    let presented = presented(state, headers);
    let clear = if matches!(presented, Presented::Invalid) {
        Some(cookie::clear_cookie(state.secure_cookie))
    } else {
        None
    };
    let bag = match presented {
        Presented::Bag(bag) => bag,
        Presented::Absent | Presented::Invalid => Bag::new(),
    };
    (bag, clear)
}

fn presented(state: &AppState, headers: &HeaderMap) -> Presented {
    let header = headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok());
    cookie::read_cookie(&state.key.0, header)
}

fn mutate(state: &AppState, headers: &HeaderMap, body: &[u8], op: Op) -> Response {
    let current = match presented(state, headers) {
        Presented::Bag(bag) => bag,
        Presented::Absent | Presented::Invalid => Bag::new(),
    };
    let count = current.count();
    if !csrf::request_allowed(headers) {
        return fail(
            StatusCode::FORBIDDEN,
            "That request was refused.",
            "The bag was left as it was.",
            count,
        );
    }
    let form = match parse_form(body) {
        Ok(form) => form,
        Err(()) => {
            return fail(
                StatusCode::BAD_REQUEST,
                "The bag could not be updated.",
                "Check the piece and try again.",
                count,
            );
        }
    };
    if matches!(op, Op::Remove) && form.qty.is_some() {
        return fail(
            StatusCode::BAD_REQUEST,
            "The bag could not be updated.",
            "Check the piece and try again.",
            count,
        );
    }
    let result = match op {
        Op::Add => current.add(&form.slug, form.qty.unwrap_or(1)),
        Op::Update => {
            let Some(qty) = form.qty else {
                return fail(
                    StatusCode::BAD_REQUEST,
                    "Choose between 1 and 10.",
                    "That’s the limit for one piece.",
                    count,
                );
            };
            current.set_qty(&form.slug, qty)
        }
        Op::Remove => current.remove(&form.slug),
    };
    match result {
        Ok(bag) => redirect_bag(state, &bag),
        Err(BagError::UnknownProduct) => fail(
            StatusCode::BAD_REQUEST,
            "That piece isn’t in the collection.",
            "The collection is still where you left it.",
            count,
        ),
        Err(BagError::Quantity) => fail(
            StatusCode::BAD_REQUEST,
            "Choose between 1 and 10.",
            "That’s the limit for one piece.",
            count,
        ),
    }
}

struct Form {
    slug: String,
    qty: Option<u32>,
}

fn parse_form(bytes: &[u8]) -> Result<Form, ()> {
    if bytes.is_empty() || bytes.len() > 1024 {
        return Err(());
    }
    let pairs: Vec<(String, String)> = serde_urlencoded::from_bytes(bytes).map_err(|_| ())?;
    let mut slug = None;
    let mut qty = None;
    for (key, value) in pairs {
        match key.as_str() {
            "slug" => {
                if slug.is_some() || value.len() > 64 {
                    return Err(());
                }
                slug = Some(value);
            }
            "qty" => {
                if qty.is_some()
                    || value.is_empty()
                    || value.len() > 2
                    || !value.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return Err(());
                }
                qty = Some(value.parse().map_err(|_| ())?);
            }
            _ => return Err(()),
        }
    }
    Ok(Form {
        slug: slug.ok_or(())?,
        qty,
    })
}

fn redirect_bag(state: &AppState, bag: &Bag) -> Response {
    let cookie = if bag.lines().is_empty() {
        cookie::clear_cookie(state.secure_cookie)
    } else {
        let Some(token) = cookie::seal(&state.key.0, bag) else {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "The bag could not be saved.",
                "Nothing was changed.",
                bag.count(),
            );
        };
        let Some(header) = cookie::set_cookie(&token, state.secure_cookie) else {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "The bag could not be saved.",
                "Nothing was changed.",
                bag.count(),
            );
        };
        header
    };
    see_other(&cookie)
}

fn see_other(cookie: &str) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = StatusCode::SEE_OTHER;
    let headers = response.headers_mut();
    headers.insert(header::LOCATION, HeaderValue::from_static("/bag"));
    apply_common(headers, "private, no-store");
    headers.insert(header::VARY, HeaderValue::from_static("Cookie"));
    match HeaderValue::from_str(cookie) {
        Ok(value) => {
            headers.insert(header::SET_COOKIE, value);
            response
        }
        Err(_) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The bag could not be saved.",
            "Nothing was changed.",
            0,
        ),
    }
}

fn html(status: StatusCode, body: String, set_cookie: Option<String>) -> Response {
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    apply_common(headers, "private, no-store");
    headers.insert(header::VARY, HeaderValue::from_static("Cookie"));
    if let Some(cookie) = set_cookie {
        match HeaderValue::from_str(&cookie) {
            Ok(value) => {
                headers.insert(header::SET_COOKIE, value);
            }
            Err(_) => {
                *response.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
                *response.body_mut() = Body::from(pages::message(
                    "KEEL",
                    "The bag could not be saved.",
                    "Nothing was changed.",
                    0,
                ));
            }
        }
    }
    response
}

fn fail(status: StatusCode, heading: &str, text: &str, bag_count: u32) -> Response {
    html(
        status,
        pages::message("KEEL", heading, text, bag_count),
        None,
    )
}

fn apply_security(headers: &mut HeaderMap) {
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    headers.insert(
        axum::http::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert(
        axum::http::HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        axum::http::HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
}

fn apply_common(headers: &mut HeaderMap, cache: &'static str) {
    apply_security(headers);
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_does_not_contain_the_key() {
        let secret = b"super-secret-key!".to_vec();
        let state = AppState::new(secret.clone(), false).unwrap();
        let rendered = format!("{state:?}");
        assert!(rendered.contains("redacted"));
        assert!(!rendered.contains("super-secret-key"));
        let leaked = secret
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        assert!(!rendered.contains(&leaked));
    }

    #[test]
    fn bind_policy() {
        assert_eq!(classify_bind("127.0.0.1:3000"), BindClass::Loopback);
        assert_eq!(classify_bind("[::1]:3000"), BindClass::Loopback);
        assert_eq!(classify_bind("localhost:3000"), BindClass::Loopback);
        assert_eq!(classify_bind("0.0.0.0:3000"), BindClass::Wider);
        assert_eq!(classify_bind("[::]:3000"), BindClass::Wider);
        assert_eq!(classify_bind("127.0.0.1"), BindClass::Invalid);
        assert_eq!(classify_bind(" 127.0.0.1:3000"), BindClass::Invalid);
        assert!(check_startup("127.0.0.1:3000", false, false).is_ok());
        assert!(check_startup("0.0.0.0:3000", false, true).is_err());
        assert!(check_startup("0.0.0.0:3000", true, false).is_err());
        assert!(check_startup("0.0.0.0:3000", true, true).is_ok());
    }

    #[test]
    fn stylesheet_keeps_the_brand_ink() {
        assert!(CSS.contains("#10171d"));
        assert!(CSS.contains("#f7f4ec"));
        assert!(!CSP.contains("unsafe-inline"));
    }
}
