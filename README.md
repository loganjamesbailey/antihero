# KEEL

Steady, and pointed somewhere — same as the name.

KEEL is a clothing storefront. This branch is the Rust port of the
TypeScript / Next.js site: the same six pieces, the same pages, and a bag
that now actually keeps what you add.

## Run

```bash
cargo run
```

The server listens on `http://127.0.0.1:3000`. Pages:

- `/` home
- `/collection` the six pieces
- `/about` the story
- `/product/waterline-tee` (and the other five slugs)
- `/bag` what this browser is holding

`cargo test` runs the catalogue, cookie, and HTTP tests.

## Configuration

| Variable | Purpose |
| --- | --- |
| `KEEL_BIND` | Socket address. Default `127.0.0.1:3000`. |
| `KEEL_BAG_SECRET` | HMAC key for the bag cookie, 16 to 1024 bytes. Unset on loopback, the process generates a key and the bag resets on exit. Required when `KEEL_BIND` is not loopback. |
| `KEEL_COOKIE_SECURE` | `1` adds the `Secure` attribute. Required when `KEEL_BIND` is not loopback. |

The bag is the cookie. Nothing is charged. Payment is not open.

See `PORT.md` for what changed relative to the Next.js storefront, and
`REVIEW.md` for the code review.
