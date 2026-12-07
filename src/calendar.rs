//! UTC year for the footer copyright. Howard Hinnant's civil-from-days
//! algorithm, so the binary does not take a datetime crate dependency.
//! Arithmetic stays in i128 and falls back instead of panicking.

use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn current_year() -> i32 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
        .unwrap_or(0);
    year_from_unix_secs(secs).unwrap_or(1970)
}

pub(crate) fn year_from_unix_secs(secs: i64) -> Option<i32> {
    let days = secs.div_euclid(86_400);
    let z = days.checked_add(719_468)?;
    let era = if z >= 0 {
        z.checked_div(146_097)?
    } else {
        z.checked_sub(146_096)?.checked_div(146_097)?
    };
    let doe = i128::from(z.checked_sub(era.checked_mul(146_097)?)?);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe.checked_add(i128::from(era).checked_mul(400)?)?;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y.checked_add(1)? } else { y };
    i32::try_from(year).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_utc_dates() {
        let cases = [
            (0, 1970),
            (1_735_689_600, 2025),
            (1_767_225_600, 2026),
            (1_796_601_600, 2026),
            (1_709_164_800, 2024),
            (1_699_920_000, 2023),
            (-86_400, 1969),
            (1_907_712_000, 2030),
            (1_798_761_600, 2027),
        ];
        for (secs, year) in cases {
            assert_eq!(year_from_unix_secs(secs), Some(year), "secs {secs}");
        }
    }

    #[test]
    fn current_year_is_plausible() {
        let year = current_year();
        assert!((1970..=3000).contains(&year));
    }
}
