use std::collections::BTreeSet;

use crate::catalog;
use crate::html::is_safe_slug;

/// Upper bound on one piece. The select on the bag page offers this range,
/// and a crafted request cannot go past it.
pub(crate) const MAX_QTY: u32 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BagLine {
    pub slug: &'static str,
    pub qty: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bag {
    lines: Vec<BagLine>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BagError {
    UnknownProduct,
    Quantity,
}

impl Default for Bag {
    fn default() -> Self {
        Self::new()
    }
}

impl Bag {
    pub(crate) fn new() -> Self {
        Self { lines: Vec::new() }
    }

    pub(crate) fn lines(&self) -> &[BagLine] {
        &self.lines
    }

    pub(crate) fn count(&self) -> u32 {
        self.lines
            .iter()
            .fold(0u32, |total, line| total.saturating_add(line.qty))
    }

    /// Adds `qty` of a catalogue piece. The line is clamped to [`MAX_QTY`].
    pub(crate) fn add(&self, slug: &str, qty: u32) -> Result<Self, BagError> {
        if qty == 0 || qty > MAX_QTY {
            return Err(BagError::Quantity);
        }
        let product = catalog::get(slug).ok_or(BagError::UnknownProduct)?;
        let mut lines = self.lines.clone();
        if let Some(line) = lines.iter_mut().find(|line| line.slug == product.slug) {
            line.qty = line.qty.saturating_add(qty).min(MAX_QTY);
        } else {
            lines.push(BagLine {
                slug: product.slug,
                qty,
            });
        }
        Ok(Self {
            lines: order_like_catalog(lines),
        })
    }

    /// Sets an exact quantity. Zero removes the line.
    pub(crate) fn set_qty(&self, slug: &str, qty: u32) -> Result<Self, BagError> {
        if qty == 0 {
            return self.remove(slug);
        }
        if qty > MAX_QTY {
            return Err(BagError::Quantity);
        }
        let product = catalog::get(slug).ok_or(BagError::UnknownProduct)?;
        let mut lines: Vec<_> = self
            .lines
            .iter()
            .filter(|line| line.slug != product.slug)
            .cloned()
            .collect();
        lines.push(BagLine {
            slug: product.slug,
            qty,
        });
        Ok(Self {
            lines: order_like_catalog(lines),
        })
    }

    pub(crate) fn remove(&self, slug: &str) -> Result<Self, BagError> {
        let product = catalog::get(slug).ok_or(BagError::UnknownProduct)?;
        let lines = self
            .lines
            .iter()
            .filter(|line| line.slug != product.slug)
            .cloned()
            .collect();
        Ok(Self { lines })
    }

    pub(crate) fn encode(&self) -> String {
        self.lines
            .iter()
            .map(|line| format!("{}={}", line.slug, line.qty))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Strict decoder. Any malformed, duplicate, unknown, or out-of-range
    /// line rejects the whole payload so a tampered cookie cannot keep the
    /// lines that still look valid.
    pub(crate) fn decode(text: &str) -> Option<Self> {
        if text.is_empty() {
            return Some(Self::new());
        }
        if text.len() > 512 {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut lines = Vec::new();
        for part in text.split(',') {
            let (slug, qty) = part.split_once('=')?;
            if !is_safe_slug(slug) || !seen.insert(slug) {
                return None;
            }
            if qty.is_empty() || qty.len() > 2 || !qty.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let qty: u32 = qty.parse().ok()?;
            if qty == 0 || qty > MAX_QTY {
                return None;
            }
            let product = catalog::get(slug)?;
            lines.push(BagLine {
                slug: product.slug,
                qty,
            });
        }
        Some(Self {
            lines: order_like_catalog(lines),
        })
    }
}

fn order_like_catalog(lines: Vec<BagLine>) -> Vec<BagLine> {
    let mut ordered = Vec::with_capacity(lines.len());
    for product in catalog::all() {
        if let Some(line) = lines.iter().find(|line| line.slug == product.slug) {
            ordered.push(line.clone());
        }
    }
    ordered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_clamps_and_orders_like_the_catalogue() {
        let bag = Bag::new()
            .add("dead-reckoning-cap", 1)
            .unwrap()
            .add("waterline-tee", 10)
            .unwrap()
            .add("waterline-tee", 1)
            .unwrap();
        assert_eq!(bag.encode(), "waterline-tee=10,dead-reckoning-cap=1");
        assert_eq!(bag.count(), 11);
    }

    #[test]
    fn rejects_unknown_and_bad_quantities() {
        assert_eq!(
            Bag::new().add("not-a-piece", 1),
            Err(BagError::UnknownProduct)
        );
        assert_eq!(Bag::new().add("waterline-tee", 0), Err(BagError::Quantity));
        assert_eq!(Bag::new().add("waterline-tee", 11), Err(BagError::Quantity));
        assert_eq!(
            Bag::new().set_qty("waterline-tee", 11),
            Err(BagError::Quantity)
        );
    }

    #[test]
    fn set_zero_and_remove_drop_the_line() {
        let bag = Bag::new().add("ballast-overshirt", 2).unwrap();
        assert!(bag
            .set_qty("ballast-overshirt", 0)
            .unwrap()
            .lines()
            .is_empty());
        assert!(bag.remove("ballast-overshirt").unwrap().lines().is_empty());
        assert_eq!(
            bag.remove("waterline-tee").unwrap().encode(),
            "ballast-overshirt=2"
        );
    }

    #[test]
    fn decode_rejects_tampered_payloads() {
        assert!(Bag::decode("").unwrap().lines().is_empty());
        assert!(Bag::decode("waterline-tee=2").is_some());
        assert!(Bag::decode("waterline-tee=0").is_none());
        assert!(Bag::decode("waterline-tee=11").is_none());
        assert!(Bag::decode("waterline-tee=1,waterline-tee=2").is_none());
        assert!(Bag::decode("not-a-piece=1").is_none());
        assert!(Bag::decode("waterline-tee=1,<script>=1").is_none());
        assert!(Bag::decode("waterline-tee=01").is_some());
        let long = "waterline-tee=1,".repeat(40);
        assert!(Bag::decode(&long).is_none());
    }
}
