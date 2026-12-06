// Mine — Formatting and calendar helpers (IDR)

use chrono::{Datelike, NaiveDate};

/// Format an integer IDR amount with thousand separators, e.g. Rp 1.250.000
pub fn format_idr(amount: i64) -> String {
    let neg = amount < 0;
    let n = amount.unsigned_abs();
    let raw = n.to_string();
    let mut out = String::new();
    for (i, ch) in raw.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let digits: String = out.chars().rev().collect();
    if neg {
        format!("-Rp {digits}")
    } else {
        format!("Rp {digits}")
    }
}

/// Compact IDR for tight UI rows (still with Rp prefix).
pub fn format_idr_compact(amount: i64) -> String {
    format_idr(amount)
}

pub fn parse_amount(input: &str) -> Option<i64> {
    let cleaned: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if cleaned.is_empty() {
        return None;
    }
    cleaned.parse().ok()
}

/// Parse amounts that may include a leading minus sign.
pub fn parse_signed_amount(input: &str) -> Option<i64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let neg = trimmed.starts_with('-') || trimmed.starts_with('(');
    let magnitude = parse_amount(trimmed)?;
    Some(if neg { -magnitude } else { magnitude })
}

pub fn current_year_month() -> String {
    let now = chrono::Local::now().date_naive();
    format!("{:04}-{:02}", now.year(), now.month())
}

pub fn today_iso() -> String {
    chrono::Local::now().date_naive().to_string()
}

pub fn year_month_of(date: NaiveDate) -> String {
    format!("{:04}-{:02}", date.year(), date.month())
}

pub fn parse_iso_date(raw: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").ok()
}

/// First day of the month for a YYYY-MM key.
pub fn month_start(year_month: &str) -> Option<NaiveDate> {
    if year_month.len() != 7 {
        return None;
    }
    let y: i32 = year_month[0..4].parse().ok()?;
    let m: u32 = year_month[5..7].parse().ok()?;
    NaiveDate::from_ymd_opt(y, m, 1)
}

/// Inclusive end date for a YYYY-MM key.
pub fn month_end(year_month: &str) -> Option<NaiveDate> {
    let start = month_start(year_month)?;
    crate::filter::last_day_of_month(start.year(), start.month())
}

/// Percentage of `spent` against `limit`, capped for display.
pub fn budget_percent(spent: i64, limit: i64) -> f64 {
    if limit <= 0 {
        return 0.0;
    }
    (spent as f64 / limit as f64 * 100.0).clamp(0.0, 999.0)
}

/// Human label for transfer rows.
pub fn transfer_label(from: &str, to: Option<&str>) -> String {
    match to {
        Some(t) => format!("{from} → {t}"),
        None => from.to_string(),
    }
}

/// Truncate with ellipsis for list rows.
pub fn truncate_chars(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        return s.to_string();
    }
    let take = max.saturating_sub(1);
    let mut out: String = s.chars().take(take).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_idr_groups_thousands() {
        assert_eq!(format_idr(0), "Rp 0");
        assert_eq!(format_idr(1_250_000), "Rp 1.250.000");
        assert_eq!(format_idr(-5000), "-Rp 5.000");
    }

    #[test]
    fn parse_amount_strips_noise() {
        assert_eq!(parse_amount("Rp 1.250.000"), Some(1_250_000));
        assert_eq!(parse_amount("abc"), None);
        assert_eq!(parse_amount(""), None);
    }

    #[test]
    fn parse_signed_amount_negative() {
        assert_eq!(parse_signed_amount("-12.000"), Some(-12_000));
        assert_eq!(parse_signed_amount("12000"), Some(12_000));
    }

    #[test]
    fn year_month_helpers() {
        let d = NaiveDate::from_ymd_opt(2026, 5, 9).unwrap();
        assert_eq!(year_month_of(d), "2026-05");
        assert_eq!(month_start("2026-05"), NaiveDate::from_ymd_opt(2026, 5, 1));
        assert_eq!(month_end("2026-05"), NaiveDate::from_ymd_opt(2026, 5, 31));
    }

    #[test]
    fn budget_percent_math() {
        assert!((budget_percent(250, 1000) - 25.0).abs() < f64::EPSILON);
        assert_eq!(budget_percent(10, 0), 0.0);
    }

    #[test]
    fn truncate_chars_ellipsis() {
        assert_eq!(truncate_chars("hello", 10), "hello");
        assert_eq!(truncate_chars("hello world", 8), "hello w…");
    }

    #[test]
    fn transfer_label_formats() {
        assert_eq!(transfer_label("Cash", Some("Bank")), "Cash → Bank");
        assert_eq!(transfer_label("Cash", None), "Cash");
    }
}
