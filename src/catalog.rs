//! The KEEL catalogue. Prices are integer cents so a later fractional price
//! cannot be represented by accident as a float. Every current piece is a
//! whole dollar amount, matching the TypeScript catalogue's integer dollars.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    Ink,
    Tide,
    Slate,
    Sand,
    Bone,
}

impl Tone {
    pub(crate) fn class(self) -> &'static str {
        match self {
            Tone::Ink => "tone-ink",
            Tone::Tide => "tone-tide",
            Tone::Slate => "tone-slate",
            Tone::Sand => "tone-sand",
            Tone::Bone => "tone-bone",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Product {
    pub slug: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub line: &'static str,
    pub price_cents: u32,
    pub tone: Tone,
    pub materials: &'static str,
    pub details: &'static [&'static str],
}

const PRODUCTS: &[Product] = &[
    Product {
        slug: "waterline-tee",
        name: "Waterline Tee",
        category: "Tops",
        line: "The line you hold, worn close.",
        price_cents: 4_800,
        tone: Tone::Bone,
        materials: "Heavyweight 240gsm organic cotton, garment-dyed.",
        details: &[
            "A plain tee with one quiet mark at the hem — the waterline, where seen meets unseen.",
            "Boxy through the body, slightly dropped shoulder. Made to soften, not to fade.",
        ],
    },
    Product {
        slug: "ballast-overshirt",
        name: "Ballast Overshirt",
        category: "Outerwear",
        line: "Weight that keeps you upright.",
        price_cents: 16_800,
        tone: Tone::Tide,
        materials: "12oz Japanese cotton canvas, unlined.",
        details: &[
            "A shirt with the heft of a jacket. Cut to layer, built to outlast the season it was bought in.",
            "Two chest pockets, corozo buttons, no branding on the outside. The name is stitched where only you will find it.",
        ],
    },
    Product {
        slug: "below-deck-crew",
        name: "Below Deck Crew",
        category: "Knitwear",
        line: "Quiet, on purpose.",
        price_cents: 13_800,
        tone: Tone::Ink,
        materials: "Lambswool, mid-gauge, fully fashioned.",
        details: &[
            "A crew neck with nothing to prove. One idea: warmth that holds its shape.",
            "Ribbed collar, cuffs and hem. Knit to be worn in, not shown off.",
        ],
    },
    Product {
        slug: "leeward-trouser",
        name: "Leeward Trouser",
        category: "Bottoms",
        line: "Pointed somewhere, steady.",
        price_cents: 12_800,
        tone: Tone::Slate,
        materials: "Cotton-twill with 2% stretch, mid-rise.",
        details: &[
            "A straight trouser that reads dressed without trying. Sits at the waist, falls clean to the shoe.",
            "Hidden hook closure, slant pockets, no logo. Earned, not polished.",
        ],
    },
    Product {
        slug: "bearing-hood",
        name: "Bearing Hood",
        category: "Knitwear",
        line: "Know which way you're headed.",
        price_cents: 15_800,
        tone: Tone::Ink,
        materials: "500gsm brushed-back loopwheel cotton.",
        details: &[
            "A hood with structure — the kind that stands on its own. Heavy, honest, made to keep.",
            "Tonal drawcord, kangaroo pocket, ribbed trims. Worn for yourself, not for the room.",
        ],
    },
    Product {
        slug: "dead-reckoning-cap",
        name: "Dead Reckoning Cap",
        category: "Accessories",
        line: "Plot the course without the map.",
        price_cents: 4_200,
        tone: Tone::Sand,
        materials: "Washed cotton twill, six-panel, unstructured.",
        details: &[
            "A low cap that disappears into a fit. One small embroidered keel at the back — said once.",
            "Adjustable webbing strap, metal tri-glide. Nothing shouting for attention.",
        ],
    },
];

pub(crate) fn all() -> &'static [Product] {
    PRODUCTS
}

/// The first three pieces, in catalogue order. The TypeScript home page
/// featured `products.slice(0, 3)`.
pub(crate) fn featured() -> &'static [Product] {
    let n = PRODUCTS.len().min(3);
    &PRODUCTS[..n]
}

pub(crate) fn get(slug: &str) -> Option<&'static Product> {
    PRODUCTS.iter().find(|product| product.slug == slug)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_matches_the_typescript_storefront() {
        let expected = [
            ("waterline-tee", "Waterline Tee", "Tops", 48, Tone::Bone),
            (
                "ballast-overshirt",
                "Ballast Overshirt",
                "Outerwear",
                168,
                Tone::Tide,
            ),
            (
                "below-deck-crew",
                "Below Deck Crew",
                "Knitwear",
                138,
                Tone::Ink,
            ),
            (
                "leeward-trouser",
                "Leeward Trouser",
                "Bottoms",
                128,
                Tone::Slate,
            ),
            ("bearing-hood", "Bearing Hood", "Knitwear", 158, Tone::Ink),
            (
                "dead-reckoning-cap",
                "Dead Reckoning Cap",
                "Accessories",
                42,
                Tone::Sand,
            ),
        ];
        assert_eq!(all().len(), expected.len());
        for (product, expected) in all().iter().zip(expected) {
            assert_eq!(product.slug, expected.0);
            assert_eq!(product.name, expected.1);
            assert_eq!(product.category, expected.2);
            assert_eq!(product.price_cents, expected.3 * 100);
            assert_eq!(product.tone, expected.4);
            assert!(!product.line.is_empty());
            assert!(!product.materials.is_empty());
            assert_eq!(product.details.len(), 2);
            assert!(crate::html::is_safe_slug(product.slug));
        }
    }

    #[test]
    fn slugs_are_unique() {
        let mut slugs: Vec<_> = all().iter().map(|product| product.slug).collect();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), all().len());
    }

    #[test]
    fn featured_is_the_first_three() {
        let slugs: Vec<_> = featured().iter().map(|product| product.slug).collect();
        assert_eq!(
            slugs,
            vec!["waterline-tee", "ballast-overshirt", "below-deck-crew"]
        );
    }

    #[test]
    fn unknown_slug_is_absent() {
        assert!(get("not-a-piece").is_none());
        assert!(get("").is_none());
        assert!(get("Waterline-Tee").is_none());
    }
}
