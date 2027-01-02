//! Dates as day numbers, to tell how long ago a game was.

/// Days from 1970-01-01 to a `YYYY-MM-DD` date; `None` for any other text.
pub fn day(date: &str) -> Option<i32> {
    let mut parts = date.splitn(3, '-').map(str::parse::<i32>);
    let (y, m, d) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    if !(1970..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Count years from March, so that a leap day is a year's last.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1;
    Some(days - 719_468)
}

#[cfg(test)]
mod tests {
    use super::day;

    #[test]
    fn counts_days_over_months_and_leap_years() {
        assert_eq!(day("1970-01-01"), Some(0));
        assert_eq!(day("2000-02-29"), Some(11_016));
        assert_eq!(day("2000-03-01"), Some(11_017));
        assert_eq!(day("2026-10-12"), Some(20_738));
        assert_eq!(day("2026-01-01"), day("2025-12-31").map(|d| d + 1));
    }

    #[test]
    fn anything_else_is_no_date() {
        for text in [
            "",
            "2026",
            "2026-13-01",
            "2026-01-32",
            "last week",
            "-5-01-01",
        ] {
            assert_eq!(day(text), None, "{text}");
        }
    }
}
