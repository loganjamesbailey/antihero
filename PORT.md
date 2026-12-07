# Port notes

The clothing storefront on this branch is a Rust server. The GitHub default
branch has no application language. The behavior ported here is the KEEL
Next.js site.

## Where the behavior came from

- GitHub `loganjamesbailey/antihero` `language` field: `null`.
  VERIFIED: `cursor-github get_repository` returned `"language": null` and
  `"license": null`. `fork` was `false`.
- Default branch `main` (`2b42188c09ae6f7965b7cae10c0b0338eb3956ea`) contains
  only `README.md`, `AGENTS.md`, and `.gitignore`. Linguist reports no
  language because those files are Markdown.
- The storefront is TypeScript (Next.js 15 App Router, React 19, Tailwind
  CSS v4) on Origin branch `cursor/keel-brand-site-a7bc`, commit
  `ef2faf4a606a1e782fe2d7d1ae4b001c8c03d818`, which is also GitHub draft pull
  request 1. That branch was not merged, and this port does not merge it.
  VERIFIED: `git show ef2faf4:package.json` names `next`, `react`, and
  `typescript`.

`main` on this Origin repo is untouched. This work is only on `rust-port`.

## What the Rust server keeps

| Surface | Before (Next.js) | After (this branch) |
| --- | --- | --- |
| `/` | Hero, manifesto, first three pieces | Same copy and the same three pieces |
| `/about` | Brand story | Same copy |
| `/collection` | All six pieces | Same six, same order |
| `/product/{slug}` | One piece, or 404 | Same, or 404 with no reflected slug |
| Catalogue | `src/lib/products.ts` | `src/catalog.rs`, prices in cents |
| Header / footer | KEEL, Collection, About, two product links, Stockists and Contact not linked | Same |
| Colours | `#10171d`, `#20303a`, `#5a6770`, `#cdc2ad`, `#f2eee4`, `#f7f4ec` | Same tokens in `assets/site.css` |

Pieces and dollar prices, in order: Waterline Tee $48, Ballast Overshirt $168,
Below Deck Crew $138, Leeward Trouser $128, Bearing Hood $158, Dead Reckoning
Cap $42.

## Behavior changes

### The bag does something

Before, "Add to bag" was `<button type="button">` with no handler, and the
header was the text `Bag (0)`, not a link.

VERIFIED against Next.js on `http://127.0.0.1:3456` (worktree of
`ef2faf4`, `npx next dev -p 3456`):

- `GET /product/ballast-overshirt` returned 200. The price markup was
  `$<!-- -->168` (React's split text node; the page shows $168). The control
  was `<button type="button" ...>Add to bag</button>`.
- Playwright clicked "Add to bag". The URL stayed
  `http://127.0.0.1:3456/product/waterline-tee`. The header stayed `Bag (0)`.
- `GET /`, `/about`, `/collection` returned 200. Home contained "Waterline
  Tee" and "$48" and did not contain "Leeward Trouser". Collection contained
  all six names. `GET /product/not-a-piece` and `GET /nope` returned 404.
  Home and product pages contained the literal `Bag (0)`.

After, the button is a form. `POST /bag/add` stores slug and quantity in an
HMAC-signed cookie and answers `303` to `/bag`. The header count is the
number of pieces. Prices are read from the catalogue at render time; the
cookie does not carry a price. Ten is the maximum of any one piece. Payment
is still not taken. The bag page says so.

VERIFIED against `cargo run` on `http://127.0.0.1:3000`:

- `GET /product/waterline-tee` returned 200, contained
  `action="/bag/add"` and `type="submit"`, and did not contain
  `type="button"`. Materials string present. `X-Content-Type-Options: nosniff`.
- Same-origin `POST /bag/add` with `slug=waterline-tee&qty=1` ended on
  `/bag` with "Bag (1)", "Waterline Tee", and `$48`. A second add of
  `ballast-overshirt` produced "Bag (2)" and `$216` (48 + 168).
- `POST` with `Origin: https://evil.example` returned 403 and set no cookie.
  The home page still showed "Bag (2)".
- `POST` with an extra `price=1` field returned 400.
- `GET /product/not-a-piece` returned 404, body did not contain `not-a-piece`.
- `GET /health` returned `ok\n`.
- Playwright clicked "Add to bag" on the Rust product page. The browser
  landed on `http://127.0.0.1:3000/bag` with "Bag (1)", "$48 each", and a
  total of $48. Reloading `/collection` still showed "Bag (1)".

### Other changes

- Prices are stored as integer cents (`4800` displays as `$48`). The
  TypeScript field was an integer dollar amount. Visible prices match.
  VERIFIED by the catalogue unit test and the HTTP totals above.
- Fonts. Next.js self-hosted Fraunces and Inter. This server does not call
  out for fonts. `assets/site.css` uses Iowan Old Style / Palatino / Georgia
  and `system-ui`. VERIFIED by reading `assets/site.css` lines 8–9 and by the
  page response, which contains no font stylesheet URL.
- No client JavaScript. The Next.js HTML loaded `/_next/static` scripts.
  The Rust pages ship none, and the content-security policy is
  `script-src 'none'` with no `unsafe-inline`. VERIFIED by
  `cargo test` (`security_headers_and_assets`) and by the home response
  containing no `<script`.
- Footer year uses UTC (`src/calendar.rs`). Next.js used the server's local
  `Date`. They can disagree for a few hours around New Year.
- New routes: `/bag`, `POST /bag/add`, `POST /bag/update`, `POST /bag/remove`,
  `/health`, `/assets/site.css`.
- Listening beyond loopback requires `KEEL_BAG_SECRET` (16 to 1024 bytes) and
  `KEEL_COOKIE_SECURE=1`. Loopback without a secret uses an ephemeral key and
  the bag resets when the process exits. The process log states that and does
  not print the key. VERIFIED: `cargo run` printed
  `KEEL_BAG_SECRET is unset; using an ephemeral bag key` and
  `keel listening on http://127.0.0.1:3000`.

## Tests

VERIFIED on rustc 1.100.1 (`rust-toolchain.toml`):

```
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo test` result: 27 library tests, 7 route tests, 0 failures.
Clippy with `-D warnings` exited 0.

`Cargo.toml` `rust-version` is `1.85` because tokio 1.54.1 and zeroize 1.9.2
declare that. Compiling on exactly 1.85 was not run. UNVERIFIED.

## License

The GitHub repository has no license, and this branch does not add one.
The crate is `publish = false`.
