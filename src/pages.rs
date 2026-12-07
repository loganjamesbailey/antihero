//! HTML pages. `document` inserts `main` as markup, so every value that
//! originated outside this function is passed through [`escape`] first.
//! Catalogue slugs are also checked with [`is_safe_slug`] before they are
//! placed in a path or an attribute.

use crate::bag::MAX_QTY;
use crate::calendar;
use crate::catalog::{self, Product};
use crate::html::{escape, is_safe_slug};
use crate::money::{self, PricedBag};

pub(crate) struct Meta {
    pub title: &'static str,
    pub description: &'static str,
}

pub(crate) fn home(bag_count: u32) -> String {
    let cards = catalog::featured()
        .iter()
        .map(product_card)
        .collect::<String>();
    let main = format!(
        r#"<section class="hero">
  <div class="wrap">
    <p class="eyebrow">Below the waterline</p>
    <h1 class="display">Steady, and pointed <em>somewhere.</em></h1>
    <p class="lede">A keel is the part of a boat you never see — the spine below the waterline that keeps the whole thing upright and headed where it’s going. We made clothes for the same idea.</p>
    <div class="actions">
      <a class="link-arrow" href="/collection">See the collection <span aria-hidden="true">→</span></a>
      <a class="link-quiet" href="/about">The story</a>
    </div>
  </div>
  <div class="wrap"><div class="hairline"></div></div>
</section>
<section class="section">
  <div class="wrap manifesto">
    <p class="eyebrow">The line we hold</p>
    <div class="manifesto-copy">
      <p>Clothes for the person who already knows which way they’re headed, and doesn’t need a crowd to confirm it.</p>
      <p>The designs are quiet on purpose. No loud logos, nothing shouting for attention. Most pieces carry one idea, said once.</p>
      <p>A piece should mean something to the person wearing it before it means anything to anyone looking. Earned, not polished. Worn in, not shown off.</p>
    </div>
  </div>
</section>
<section class="band">
  <div class="wrap section">
    <div class="section-head">
      <h2 class="display">First pieces</h2>
      <a class="link-quiet" href="/collection">View all</a>
    </div>
    <div class="grid">{cards}</div>
  </div>
</section>
<section class="section closing">
  <div class="wrap">
    <p class="eyebrow">Same as the name</p>
    <p class="display statement">Worn for yourself, <em>not for the room.</em></p>
  </div>
</section>"#
    );
    document(
        Meta {
            title: "KEEL — Steady, and pointed somewhere",
            description: "Clothes for the person who already knows which way they're headed. Quiet on purpose. Worn for yourself, not for the room.",
        },
        bag_count,
        &main,
    )
}

pub(crate) fn about(bag_count: u32) -> String {
    let main = r#"<article class="wrap narrow section">
  <p class="eyebrow">The story</p>
  <h1 class="display">Below the waterline.</h1>
  <div class="prose">
    <p>A keel is the part of a boat you never see — the spine that runs below the waterline. It does one quiet job: <span class="ink">keep the whole thing upright and pointed where it’s going.</span> Without it, you drift. Or you go over.</p>
    <p>We took the name because that’s the whole idea. Clothes for the person who already knows which way they’re headed, and doesn’t need a crowd to confirm it. Worn for yourself, not for the room.</p>
    <p>The designs are quiet on purpose. No loud logos, nothing shouting for attention. Most pieces carry one idea, said once — nothing busy, nothing trying too hard. A piece should mean something to the person wearing it before it means anything to anyone looking. Earned, not polished. Worn in, not shown off.</p>
    <p class="pull">That’s the line we hold. Steady, and pointed somewhere — same as the name.</p>
  </div>
</article>"#;
    document(
        Meta {
            title: "About — KEEL",
            description:
                "A keel is the part of a boat you never see — the spine below the waterline.",
        },
        bag_count,
        main,
    )
}

pub(crate) fn collection(bag_count: u32) -> String {
    let cards = catalog::all().iter().map(product_card).collect::<String>();
    let main = format!(
        r#"<section class="wrap section">
  <p class="eyebrow">The collection</p>
  <h1 class="display">Nothing busy. Nothing trying too hard.</h1>
  <p class="lede">Each piece carries one idea, said once. Built to be worn in, not shown off.</p>
  <div class="grid">{cards}</div>
</section>"#
    );
    document(
        Meta {
            title: "Collection — KEEL",
            description: "Quiet pieces, each carrying one idea, said once.",
        },
        bag_count,
        &main,
    )
}

pub(crate) fn product(product: &Product, bag_count: u32) -> String {
    let slug = if is_safe_slug(product.slug) {
        product.slug
    } else {
        ""
    };
    let details = product
        .details
        .iter()
        .map(|detail| format!("<p>{}</p>", escape(detail)))
        .collect::<String>();
    let form = if slug.is_empty() {
        String::new()
    } else {
        format!(
            r#"<form method="post" action="/bag/add">
  <input type="hidden" name="slug" value="{slug}">
  <input type="hidden" name="qty" value="1">
  <button class="btn" type="submit">Add to bag</button>
</form>"#,
            slug = escape(slug),
        )
    };
    let main = format!(
        r#"<section class="wrap product-page">
  <a class="link-quiet" href="/collection">← Collection</a>
  <div class="product">
    {visual}
    <div class="product-copy">
      <p class="eyebrow">{category}</p>
      <h1 class="display">{name}</h1>
      <p class="product-line">{line}</p>
      <p class="product-price">{price}</p>
      {form}
      <div class="details">{details}</div>
      <div class="materials">
        <p class="eyebrow">Materials</p>
        <p>{materials}</p>
      </div>
    </div>
  </div>
</section>"#,
        visual = garment(product),
        category = escape(product.category),
        name = escape(product.name),
        line = escape(product.line),
        price = money::format_price(product.price_cents),
        materials = escape(product.materials),
    );
    let title = format!("{} — KEEL", product.name);
    // Title is escaped again inside `document`.
    document_owned(&title, product.line, bag_count, &main)
}

pub(crate) fn bag(priced: &PricedBag, bag_count: u32) -> String {
    let body = if priced.lines.is_empty() {
        r#"<article class="wrap narrow section">
  <p class="eyebrow">The bag</p>
  <h1 class="display">Nothing in the bag yet.</h1>
  <p class="lede">Payment isn’t open. A piece you add stays in this browser.</p>
  <p><a class="link-arrow" href="/collection">See the collection</a></p>
</article>"#
            .to_string()
    } else {
        let lines = priced.lines.iter().map(bag_line).collect::<String>();
        format!(
            r#"<section class="wrap narrow section">
  <p class="eyebrow">The bag</p>
  <h1 class="display">Held here.</h1>
  <p class="note">Payment isn’t open. This bag stays in this browser. Up to ten of any one piece.</p>
  <div class="bag-lines">{lines}</div>
  <p class="total">{total}</p>
</section>"#,
            total = money::format_price(priced.total_cents),
        )
    };
    document(
        Meta {
            title: "Bag — KEEL",
            description: "Pieces held in this browser. Payment isn't open.",
        },
        bag_count,
        &body,
    )
}

pub(crate) fn message(title: &str, heading: &str, text: &str, bag_count: u32) -> String {
    let main = format!(
        r#"<article class="wrap narrow section">
  <h1 class="display">{heading}</h1>
  <p class="lede">{text}</p>
  <p><a class="link-arrow" href="/collection">Back to the collection</a></p>
</article>"#,
        heading = escape(heading),
        text = escape(text),
    );
    document_owned(title, text, bag_count, &main)
}

fn bag_line(line: &crate::money::PricedLine) -> String {
    if !is_safe_slug(line.slug) {
        return String::new();
    }
    let slug = line.slug;
    let options = (1..=MAX_QTY)
        .map(|qty| {
            let selected = if qty == line.qty { " selected" } else { "" };
            format!(r#"<option value="{qty}"{selected}>{qty}</option>"#)
        })
        .collect::<String>();
    format!(
        r#"<article class="bag-line">
  <div>
    <h2><a href="/product/{slug}">{name}</a></h2>
    <p class="product-line">{blurb}</p>
    <p>{each} each</p>
  </div>
  <p class="line-total">{total}</p>
  <form method="post" action="/bag/update">
    <input type="hidden" name="slug" value="{slug}">
    <label class="sr-only" for="qty-{slug}">Quantity for {name}</label>
    <select id="qty-{slug}" name="qty">{options}</select>
    <button class="btn quiet" type="submit">Update</button>
  </form>
  <form method="post" action="/bag/remove">
    <input type="hidden" name="slug" value="{slug}">
    <button class="btn quiet" type="submit">Remove {name}</button>
  </form>
</article>"#,
        slug = escape(slug),
        name = escape(line.name),
        blurb = escape(line.line),
        each = money::format_price(line.unit_cents),
        total = money::format_price(line.line_cents),
    )
}

fn product_card(product: &Product) -> String {
    if !is_safe_slug(product.slug) {
        return String::new();
    }
    format!(
        r#"<a class="card" href="/product/{slug}">
  {visual}
  <span class="card-row"><span class="card-name">{name}</span><span class="card-price">{price}</span></span>
  <span class="card-line">{line}</span>
</a>"#,
        slug = escape(product.slug),
        visual = garment(product),
        name = escape(product.name),
        price = money::format_price(product.price_cents),
        line = escape(product.line),
    )
}

fn garment(product: &Product) -> String {
    let label = escape(&format!("{} — {}", product.name, product.category));
    format!(
        r#"<span class="garment {tone}" role="img" aria-label="{label}">
  <span class="waterline"></span>
  <svg class="mark" viewBox="0 0 64 64" aria-hidden="true" focusable="false">
    <path d="M32 6 C 30 26, 24 42, 32 58 C 40 42, 34 26, 32 6 Z" fill="none" stroke="currentColor" stroke-width="1"></path>
  </svg>
  <span class="garment-meta"><span>{category}</span><span>KEEL</span></span>
</span>"#,
        tone = product.tone.class(),
        category = escape(product.category),
    )
}

fn document(meta: Meta, bag_count: u32, main: &str) -> String {
    document_owned(meta.title, meta.description, bag_count, main)
}

fn document_owned(title: &str, description: &str, bag_count: u32, main: &str) -> String {
    let year = calendar::current_year();
    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{description}">
<link rel="stylesheet" href="/assets/site.css">
</head>
<body>
<a class="skip" href="#content">Skip to content</a>
<header class="site-header">
  <div class="wrap bar">
    <a class="wordmark" href="/" aria-label="KEEL — home">KEEL</a>
    <nav aria-label="Primary">
      <a href="/collection">Collection</a>
      <a href="/about">About</a>
      <a class="bag" href="/bag">Bag ({bag_count})</a>
    </nav>
  </div>
</header>
<main id="content">
{main}
</main>
<footer class="site-footer">
  <div class="wrap footer-grid">
    <div>
      <p class="wordmark on-dark">KEEL</p>
      <p class="footer-blurb">Steady, and pointed somewhere — same as the name. Worn for yourself, not for the room.</p>
    </div>
    <div>
      <p class="eyebrow on-dark">Shop</p>
      <ul>
        <li><a href="/collection">The Collection</a></li>
        <li><a href="/product/ballast-overshirt">Ballast Overshirt</a></li>
        <li><a href="/product/below-deck-crew">Below Deck Crew</a></li>
      </ul>
    </div>
    <div>
      <p class="eyebrow on-dark">House</p>
      <ul>
        <li><a href="/about">The Story</a></li>
        <li><span class="quiet-text">Stockists</span></li>
        <li><span class="quiet-text">Contact</span></li>
      </ul>
    </div>
  </div>
  <div class="wrap footer-end">
    <p>© {year} KEEL. Below the waterline.</p>
    <p class="eyebrow on-dark">One idea, said once.</p>
  </div>
</footer>
</body>
</html>
"##,
        title = escape(title),
        description = escape(description),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Tone;

    #[test]
    fn hostile_product_is_escaped() {
        let piece = Product {
            slug: "safe-slug",
            name: "<script>",
            category: "\" onclick=\"alert(1)",
            line: "it's <bad>",
            price_cents: 4_800,
            tone: Tone::Ink,
            materials: "cotton & wool",
            details: &["<img src=x onerror=alert(1)>"],
        };
        let html = product(&piece, 0);
        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img"));
        assert!(!html.contains("onclick=\""));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
        assert!(html.contains("cotton &amp; wool"));
        assert!(html.contains("$48"));
    }

    #[test]
    fn unsafe_slug_is_not_written_into_the_form() {
        let piece = Product {
            slug: "../admin",
            name: "Nope",
            category: "Tops",
            line: "No.",
            price_cents: 100,
            tone: Tone::Bone,
            materials: "cloth",
            details: &["One."],
        };
        let html = product(&piece, 0);
        assert!(!html.contains("../admin"));
        assert!(!html.contains("action=\"/bag/add\""));
    }

    #[test]
    fn home_features_three_and_footer_is_not_a_shop_for_placeholders() {
        let html = home(0);
        assert!(html.contains("Waterline Tee"));
        assert!(html.contains("Ballast Overshirt"));
        assert!(html.contains("Below Deck Crew"));
        assert!(!html.contains("Leeward Trouser"));
        assert!(!html.contains("Bearing Hood"));
        assert!(!html.contains("Dead Reckoning Cap"));
        assert!(html.contains("Bag (0)"));
        assert!(html.contains("Stockists"));
        assert!(!html.contains("href=\"/stockists\""));
        assert!(!html.contains("href=\"/contact\""));
        assert!(html.contains("KEEL. Below the waterline."));
    }
}
