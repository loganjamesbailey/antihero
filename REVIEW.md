# Review

Review of the Rust KEEL server on `rust-port`. The bar was a storefront that
takes a bag cookie seriously: no reflected markup, no client-supplied price,
no forged cookie, no panic on a hostile request, and no secret in a log line.

## Critical

No open critical findings.

These would have been critical, and the current tree closes them:

- Reflected markup. `escape` in `src/html.rs:4` covers `& < > " '`. Slugs that
  enter a URL or an attribute also have to match `is_safe_slug`. A product
  whose name is `<script>` renders as `&lt;script&gt;` (`pages.rs` unit test
  `hostile_product_is_escaped`). `GET /product/%3Cscript%3E` returns 404 and
  the body does not contain `<script>`.
- Client-supplied price. `price` in `src/money.rs:25` loads the catalogue.
  `parse_form` in `src/http.rs:347` rejects any field other than `slug` and
  `qty`, including `price`. The sealed cookie payload is `slug=qty` only
  (`src/cookie.rs:27`).
- Forged or truncated cookies. `open` in `src/cookie.rs:40` checks the
  version, a 32-byte HMAC-SHA256, and then rejects the whole payload on an
  unknown slug, a duplicate, or a quantity outside 1..=10. A flipped cookie
  is treated as empty and cleared.
- Overflow. `line_cents` in `src/money.rs:20` is `checked_mul`. Quantity is
  capped at 10 in `src/bag.rs:8`, so a catalogue total cannot wrap a `u32`.
- Secret in `Debug`. `AppState`'s `Debug` prints `SecretKey([redacted])`
  (`src/http.rs` test `debug_output_does_not_contain_the_key`). Startup logs
  the bind address and whether the key was generated. They do not print the
  key. VERIFIED from the `cargo run` log.
- Non-loopback listen with a throwaway key or a non-Secure cookie.
  `check_startup` in `src/http.rs:110` refuses that combination.

## High

1. `src/main.rs:63` — `KEEL_BAG_SECRET` stays in the process environment.
   `load_key` copies the bytes and zeroizes that `String` (`src/main.rs:86`),
   which does not remove the variable from the environment block. Anything
   in-process that dumps the environment, or a later child process, receives
   the HMAC key. `remove_var` is the usual scrub and is `unsafe` on current
   Rust, and this crate forbids unsafe, so the variable is left in place.
   The server does not spawn processes and does not log the environment.
   Impact is disclosure of the bag-integrity key to anything that can read
   this process's environment, which is the same user who can already read
   the process memory. Still the wrong place to leave a long-lived key.

## Medium

1. `src/pages.rs:312` — `{main}` is inserted as raw markup. `title` and
   `description` are escaped; the body is not, on purpose, because the caller
   is supposed to have escaped already. There is no type that means "this
   string is already escaped." A later page that interpolates a form value
   or a slug into `main` without `escape` is cross-site scripting. Today's
   callers escape, and the hostile-product test covers the product page.
   The design still depends on every future caller remembering.

2. `src/bag.rs:56` — adding past ten pieces succeeds and silently clamps.
   `add` returns `Ok` with the quantity forced to 10. The HTTP layer turns
   that into `303 See Other`, which reads as "the quantity you posted was
   stored." A posted `qty=11` is a 400 (`src/bag.rs:73`), so the two paths
   disagree. The bag page says the limit. The status code does not.

3. `src/csrf.rs:16` — a write is allowed when the `Origin` host equals the
   `Host` header (or `Referer` if `Origin` is absent). That stops a normal
   cross-site form post, together with `SameSite=Lax`. It does not stop a
   client that already holds the cookie and can set both headers, and it
   does not stop a DNS-rebinding page whose browser sends a matching `Host`
   and `Origin` at this process. There is no synchronizer token. Impact is
   changing the bag. There is no account and no charge.

4. `src/main.rs:77` — any secret of 16 to 1024 bytes is accepted, including
   sixteen identical bytes. Length is checked. Entropy is not.

5. `src/main.rs:70` — with no `KEEL_BAG_SECRET`, loopback startup generates
   a process-local key. A second process, or a restart, will not honor
   cookies from the first. That is printed at startup and limited to
   loopback by `src/http.rs:118`. It is still the default of `cargo run`, so
   a bag that "disappears" is the normal loopback experience.

## Low

1. `src/calendar.rs:7` — the footer year is UTC. The Next.js footer used the
   server's local clock. They differ for a few hours at New Year. The civil
   conversion is covered by known timestamps, including a leap day; a wrong
   year would be a footer bug, not a charge.

2. `assets/site.css:8` — display and body fonts are local stacks, not the
   self-hosted Fraunces and Inter the Next.js app loaded. No third-party
   font request. The page does not look identical.

3. `src/http.rs:96` — `localhost` with an all-digit port of up to five
   characters is classified as loopback, including `localhost:99999`.
   `SocketAddr` ports are range-checked; this string path is not. Bind then
   fails, so it does not open a public socket. It is a sloppy classifier.

4. `src/main.rs:62` — `load_key` and `secure_flag` have no direct tests.
   `AppState::new` and `check_startup` are tested. A mistake that accepts a
   15-byte secret is caught by `AppState::new`. The `"true"` / `"false"`
   spellings of `KEEL_COOKIE_SECURE` are not.

5. No `/favicon.ico` route. `GET /favicon.ico` is 404 here and was 404 on
   the Next.js server. The browser console reports it. Same as before.

6. No CI workflow runs `cargo test`. The suite is local.

7. Test modules embed fixed HMAC keys so cookie tests are deterministic.
   They are fixtures in `src/cookie.rs` (tests), `src/http.rs` (tests), and
   `tests/routes.rs`. They are not read by `main`. Do not use them as
   `KEEL_BAG_SECRET`.

## Not treated as defects

Stockists and Contact are not links. That matches the Next.js footer.
Payment is absent on purpose; the bag page says it is not open. The cookie
is signed and not encrypted; it holds slugs and quantities the shopper
already sees.
