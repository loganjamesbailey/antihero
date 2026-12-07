use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use keel::{router, AppState};
use tower::ServiceExt;

fn app(secure: bool) -> axum::Router {
    let state = AppState::new(b"test-bag-key-0001".to_vec(), secure).unwrap();
    router(state)
}

async fn dispatch(
    app: axum::Router,
    request: Request<Body>,
) -> (StatusCode, String, Option<String>) {
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let set_cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    (status, text, set_cookie)
}

fn get(path: &str, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .uri(path)
        .header(header::HOST, "127.0.0.1:3000");
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    builder.body(Body::empty()).unwrap()
}

fn post(path: &str, origin: Option<&str>, cookie: Option<&str>, form: &str) -> Request<Body> {
    let mut builder = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::HOST, "127.0.0.1:3000")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(origin) = origin {
        builder = builder.header(header::ORIGIN, origin);
    }
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    builder.body(Body::from(form.to_string())).unwrap()
}

fn cookie_pair(set_cookie: &str) -> String {
    set_cookie.split(';').next().unwrap().trim().to_string()
}

#[tokio::test]
async fn pages_match_the_storefront() {
    let (status, home, _) = dispatch(app(false), get("/", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(home.contains("Steady, and pointed"));
    assert!(home.contains("Waterline Tee"));
    assert!(home.contains("Ballast Overshirt"));
    assert!(home.contains("Below Deck Crew"));
    assert!(!home.contains("Leeward Trouser"));
    assert!(home.contains("Bag (0)"));
    assert!(!home.contains("<script"));

    let (status, about, _) = dispatch(app(false), get("/about", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(about.contains("Below the waterline."));
    assert!(about.contains("Without it, you drift."));
    assert!(!about.contains("Waterline Tee"));

    let (status, collection, _) = dispatch(app(false), get("/collection", None)).await;
    assert_eq!(status, StatusCode::OK);
    for name in [
        "Waterline Tee",
        "Ballast Overshirt",
        "Below Deck Crew",
        "Leeward Trouser",
        "Bearing Hood",
        "Dead Reckoning Cap",
    ] {
        assert!(collection.contains(name), "{name}");
    }
    for price in ["$48", "$168", "$138", "$128", "$158", "$42"] {
        assert!(collection.contains(price), "{price}");
    }

    let (status, piece, _) = dispatch(app(false), get("/product/waterline-tee", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(piece.contains("Waterline Tee — KEEL") || piece.contains("Waterline Tee"));
    assert!(piece.contains("$48"));
    assert!(piece.contains("Heavyweight 240gsm organic cotton, garment-dyed."));
    assert!(piece.contains("Add to bag"));
    assert!(piece.contains("action=\"/bag/add\""));

    let (status, missing, _) = dispatch(app(false), get("/product/not-a-piece", None)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(missing.contains("isn’t in the collection"));
    assert!(!missing.contains("not-a-piece"));

    let (status, xss, _) = dispatch(app(false), get("/product/%3Cscript%3E", None)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(!xss.contains("<script>"));

    let (status, lost, _) = dispatch(app(false), get("/nope", None)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(lost.contains("isn’t here"));
}

#[tokio::test]
async fn security_headers_and_assets() {
    let response = app(false).oneshot(get("/", None)).await.unwrap();
    let headers = response.headers();
    let csp = headers
        .get(header::CONTENT_SECURITY_POLICY)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(csp.contains("script-src 'none'"));
    assert!(!csp.contains("unsafe-inline"));
    assert_eq!(headers.get(header::X_FRAME_OPTIONS).unwrap(), "DENY");
    assert_eq!(
        headers.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
        "nosniff"
    );
    assert!(headers
        .get(header::CACHE_CONTROL)
        .unwrap()
        .to_str()
        .unwrap()
        .contains("no-store"));

    let (status, css, _) = dispatch(app(false), get("/assets/site.css", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(css.contains("#10171d"));

    let (status, health, _) = dispatch(app(false), get("/health", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(health, "ok\n");
}

#[tokio::test]
async fn bag_round_trip_prices_from_the_catalogue() {
    let (status, _, set_cookie) = dispatch(
        app(false),
        post(
            "/bag/add",
            Some("http://127.0.0.1:3000"),
            None,
            "slug=waterline-tee&qty=1",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let set_cookie = set_cookie.expect("set-cookie");
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(!set_cookie.contains("Secure"));
    assert!(!set_cookie.contains("$48"));
    let pair = cookie_pair(&set_cookie);

    let (status, page, _) = dispatch(app(false), get("/bag", Some(&pair))).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Waterline Tee"));
    assert!(page.contains("Bag (1)"));
    assert!(page.contains(r#"class="total">$48"#));

    let (status, _, next_cookie) = dispatch(
        app(false),
        post(
            "/bag/add",
            Some("http://127.0.0.1:3000"),
            Some(&pair),
            "slug=ballast-overshirt&qty=1",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let pair = cookie_pair(&next_cookie.unwrap());
    let (status, page, _) = dispatch(app(false), get("/bag", Some(&pair))).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Bag (2)"));
    assert!(page.contains(r#"class="total">$216"#));

    let (status, _, updated) = dispatch(
        app(false),
        post(
            "/bag/update",
            Some("http://127.0.0.1:3000"),
            Some(&pair),
            "slug=waterline-tee&qty=3",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let pair = cookie_pair(&updated.unwrap());
    let (_, page, _) = dispatch(app(false), get("/", Some(&pair))).await;
    assert!(page.contains("Bag (4)"));

    let (status, _, removed) = dispatch(
        app(false),
        post(
            "/bag/remove",
            Some("http://127.0.0.1:3000"),
            Some(&pair),
            "slug=waterline-tee",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let pair = cookie_pair(&removed.unwrap());
    let (_, page, _) = dispatch(app(false), get("/bag", Some(&pair))).await;
    assert!(page.contains("Bag (1)"));
    assert!(!page.contains("Waterline Tee"));

    let (status, _, cleared) = dispatch(
        app(false),
        post(
            "/bag/remove",
            Some("http://127.0.0.1:3000"),
            Some(&pair),
            "slug=ballast-overshirt",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert!(cleared.unwrap().contains("Max-Age=0"));
}

#[tokio::test]
async fn writes_are_refused_without_trust() {
    let (status, _, cookie) = dispatch(
        app(false),
        post("/bag/add", None, None, "slug=waterline-tee&qty=1"),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(cookie.is_none());

    let (status, _, cookie) = dispatch(
        app(false),
        post(
            "/bag/add",
            Some("https://evil.example"),
            None,
            "slug=waterline-tee&qty=1",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(cookie.is_none());

    let (status, body, cookie) = dispatch(
        app(false),
        post(
            "/bag/add",
            Some("http://127.0.0.1:3000"),
            None,
            "slug=waterline-tee&qty=1&price=1",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(cookie.is_none());
    assert!(!body.contains("$1<"));

    let (status, _, cookie) = dispatch(
        app(false),
        post(
            "/bag/add",
            Some("http://127.0.0.1:3000"),
            None,
            "slug=not-a-piece&qty=1",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(cookie.is_none());

    let (status, _, cookie) = dispatch(
        app(false),
        post(
            "/bag/add",
            Some("http://127.0.0.1:3000"),
            None,
            "slug=waterline-tee&qty=11",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(cookie.is_none());

    let response = app(false).oneshot(get("/bag/add", None)).await.unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        response
            .headers()
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .unwrap(),
        "nosniff"
    );
    assert!(response
        .headers()
        .get(header::CONTENT_SECURITY_POLICY)
        .unwrap()
        .to_str()
        .unwrap()
        .contains("script-src 'none'"));
}

#[tokio::test]
async fn tampered_cookie_is_dropped() {
    let (status, _, set_cookie) = dispatch(
        app(false),
        post(
            "/bag/add",
            Some("http://127.0.0.1:3000"),
            None,
            "slug=waterline-tee&qty=1",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let mut pair = cookie_pair(&set_cookie.unwrap());
    let bytes = flip_last_byte(pair.as_bytes());
    pair = String::from_utf8(bytes).unwrap();
    let (status, page, cleared) = dispatch(app(false), get("/", Some(&pair))).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Bag (0)"));
    assert!(cleared.unwrap().contains("Max-Age=0"));
}

fn flip_last_byte(bytes: &[u8]) -> Vec<u8> {
    let mut chars = bytes.to_vec();
    let last = chars.len() - 1;
    chars[last] ^= 1;
    chars
}

#[tokio::test]
async fn secure_cookie_flag_and_clamp() {
    let (status, _, set_cookie) = dispatch(
        app(true),
        post(
            "/bag/add",
            Some("http://127.0.0.1:3000"),
            None,
            "slug=waterline-tee&qty=10",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let set_cookie = set_cookie.unwrap();
    assert!(set_cookie.contains("Secure"));
    let pair = cookie_pair(&set_cookie);
    let (status, _, again) = dispatch(
        app(true),
        post(
            "/bag/add",
            Some("http://127.0.0.1:3000"),
            Some(&pair),
            "slug=waterline-tee&qty=1",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let pair = cookie_pair(&again.unwrap());
    let (_, page, _) = dispatch(app(true), get("/bag", Some(&pair))).await;
    assert!(page.contains("Bag (10)"));
    assert!(page.contains(r#"class="total">$480"#));
}

#[tokio::test]
async fn oversized_form_is_not_a_success() {
    let body = format!("slug=waterline-tee&qty=1&pad={}", "a".repeat(20_000));
    let (status, page, cookie) = dispatch(
        app(false),
        post("/bag/add", Some("http://127.0.0.1:3000"), None, &body),
    )
    .await;
    assert!(matches!(
        status,
        StatusCode::PAYLOAD_TOO_LARGE | StatusCode::BAD_REQUEST
    ));
    assert!(cookie.is_none());
    assert!(!page.contains(&"a".repeat(200)));
}
