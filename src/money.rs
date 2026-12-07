use crate::bag::Bag;
use crate::catalog;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PricedLine {
    pub slug: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    pub qty: u32,
    pub unit_cents: u32,
    pub line_cents: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PricedBag {
    pub lines: Vec<PricedLine>,
    pub total_cents: u32,
}

pub(crate) fn line_cents(price_cents: u32, qty: u32) -> Option<u32> {
    price_cents.checked_mul(qty)
}

/// Prices come from the catalogue, never from the cookie or the form.
pub(crate) fn price(bag: &Bag) -> Option<PricedBag> {
    let mut lines = Vec::with_capacity(bag.lines().len());
    let mut total = 0u32;
    for line in bag.lines() {
        let product = catalog::get(line.slug)?;
        let line_total = line_cents(product.price_cents, line.qty)?;
        total = total.checked_add(line_total)?;
        lines.push(PricedLine {
            slug: product.slug,
            name: product.name,
            line: product.line,
            qty: line.qty,
            unit_cents: product.price_cents,
            line_cents: line_total,
        });
    }
    Some(PricedBag {
        lines,
        total_cents: total,
    })
}

/// Whole-dollar catalogue prices render as `$48`. A non-zero remainder
/// renders two digits so a future cent price cannot print as `$48.5`.
pub(crate) fn format_price(cents: u32) -> String {
    let dollars = cents / 100;
    let remainder = cents % 100;
    if remainder == 0 {
        format!("${dollars}")
    } else {
        format!("${dollars}.{remainder:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bag::Bag;

    #[test]
    fn whole_dollars_match_the_old_template() {
        assert_eq!(format_price(4_800), "$48");
        assert_eq!(format_price(16_800), "$168");
        assert_eq!(format_price(0), "$0");
    }

    #[test]
    fn fractional_cents_keep_two_digits() {
        assert_eq!(format_price(4_850), "$48.50");
        assert_eq!(format_price(4_805), "$48.05");
    }

    #[test]
    fn multiplication_does_not_wrap() {
        assert_eq!(line_cents(u32::MAX, 2), None);
        assert_eq!(line_cents(4_800, 10), Some(48_000));
    }

    #[test]
    fn bag_total_uses_catalogue_prices() {
        let bag = Bag::new()
            .add("waterline-tee", 1)
            .unwrap()
            .add("ballast-overshirt", 2)
            .unwrap();
        let priced = price(&bag).unwrap();
        assert_eq!(priced.lines.len(), 2);
        assert_eq!(priced.lines[0].line_cents, 4_800);
        assert_eq!(priced.lines[1].line_cents, 33_600);
        assert_eq!(priced.total_cents, 38_400);
        assert_eq!(format_price(priced.total_cents), "$384");
    }
}
