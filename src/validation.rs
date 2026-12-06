// Mine — Input validation for forms and persistence boundaries

use chrono::NaiveDate;

use crate::error::{AppError, AppResult};
use crate::models::{CategoryKind, Frequency, TxKind};
use crate::util::{parse_amount, parse_signed_amount};

/// Maximum length for free-text notes and names stored in SQLite.
pub const MAX_NAME_LEN: usize = 80;
pub const MAX_NOTE_LEN: usize = 280;
pub const MAX_ACCOUNT_NOTES_LEN: usize = 200;

/// Validated transaction payload ready for insert/update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidTransaction {
    pub account_id: i64,
    pub category_id: i64,
    pub amount: i64,
    pub kind: TxKind,
    pub to_account_id: Option<i64>,
    pub date: NaiveDate,
    pub note: String,
}

/// Validated account payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidAccount {
    pub name: String,
    pub opening_balance: i64,
    pub notes: String,
}

/// Validated category payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidCategory {
    pub name: String,
    pub kind: CategoryKind,
}

/// Validated budget payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidBudget {
    pub category_id: i64,
    pub year_month: String,
    pub limit_amount: i64,
}

/// Validated recurring rule payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidRecurring {
    pub account_id: i64,
    pub category_id: i64,
    pub amount: i64,
    pub kind: TxKind,
    pub frequency: Frequency,
    pub next_date: NaiveDate,
    pub note: String,
}

pub fn validate_positive_amount(raw: &str) -> AppResult<i64> {
    let amount = parse_amount(raw).ok_or_else(|| {
        AppError::validation("Enter a valid amount (digits only, e.g. 50000).")
    })?;
    if amount <= 0 {
        return Err(AppError::validation("Amount must be greater than zero."));
    }
    if amount > 9_999_999_999_999 {
        return Err(AppError::validation("Amount is unrealistically large."));
    }
    Ok(amount)
}

pub fn validate_non_negative_amount(raw: &str) -> AppResult<i64> {
    let amount = parse_amount(raw).unwrap_or(0);
    if amount < 0 {
        return Err(AppError::validation("Amount cannot be negative."));
    }
    if amount > 9_999_999_999_999 {
        return Err(AppError::validation("Amount is unrealistically large."));
    }
    Ok(amount)
}

pub fn validate_opening_balance(raw: &str) -> AppResult<i64> {
    // Opening balance may be typed with separators; allow zero.
    if raw.trim().is_empty() {
        return Ok(0);
    }
    // Prefer digit-only parse; also accept leading minus via signed helper.
    if let Some(v) = parse_signed_amount(raw) {
        if v.abs() > 9_999_999_999_999 {
            return Err(AppError::validation("Opening balance is too large."));
        }
        return Ok(v);
    }
    Err(AppError::validation(
        "Opening balance must be a whole IDR amount.",
    ))
}

pub fn validate_iso_date(raw: &str) -> AppResult<NaiveDate> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::parse("date", "date is required (YYYY-MM-DD)"));
    }
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").map_err(|_| {
        AppError::parse("date", format!("'{trimmed}' is not YYYY-MM-DD"))
    })
}

pub fn validate_year_month(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.len() != 7 {
        return Err(AppError::parse(
            "month",
            "use YYYY-MM (example: 2026-03)",
        ));
    }
    let (y, m) = trimmed.split_at(4);
    if !m.starts_with('-') {
        return Err(AppError::parse("month", "missing '-' separator"));
    }
    let month = &m[1..];
    let year: i32 = y
        .parse()
        .map_err(|_| AppError::parse("month", "invalid year"))?;
    let mon: u32 = month
        .parse()
        .map_err(|_| AppError::parse("month", "invalid month"))?;
    if !(1..=12).contains(&mon) {
        return Err(AppError::parse("month", "month must be 01-12"));
    }
    if !(1970..=2100).contains(&year) {
        return Err(AppError::parse("month", "year out of supported range"));
    }
    // Normalize zero-padded month
    Ok(format!("{year:04}-{mon:02}"))
}

pub fn validate_name(raw: &str, field: &str) -> AppResult<String> {
    let name = collapse_whitespace(raw);
    if name.is_empty() {
        return Err(AppError::validation(format!("{field} is required.")));
    }
    if name.len() > MAX_NAME_LEN {
        return Err(AppError::validation(format!(
            "{field} must be at most {MAX_NAME_LEN} characters."
        )));
    }
    if name.chars().any(|c| c == '\0' || c.is_control()) {
        return Err(AppError::validation(format!(
            "{field} contains invalid characters."
        )));
    }
    Ok(name)
}

pub fn validate_note(raw: &str) -> AppResult<String> {
    let note = raw.trim().to_string();
    if note.len() > MAX_NOTE_LEN {
        return Err(AppError::validation(format!(
            "Note must be at most {MAX_NOTE_LEN} characters."
        )));
    }
    if note.chars().any(|c| c == '\0') {
        return Err(AppError::validation("Note contains invalid characters."));
    }
    Ok(note)
}

pub fn validate_account_notes(raw: &str) -> AppResult<String> {
    let notes = raw.trim().to_string();
    if notes.len() > MAX_ACCOUNT_NOTES_LEN {
        return Err(AppError::validation(format!(
            "Account notes must be at most {MAX_ACCOUNT_NOTES_LEN} characters."
        )));
    }
    Ok(notes)
}

pub fn validate_date_range(from: NaiveDate, to: NaiveDate) -> AppResult<()> {
    if to < from {
        return Err(AppError::validation(
            "End date must be on or after the start date.",
        ));
    }
    let span = to.signed_duration_since(from).num_days();
    if span > 3660 {
        return Err(AppError::validation(
            "Date range cannot exceed roughly 10 years.",
        ));
    }
    Ok(())
}

pub fn validate_transfer_accounts(from_id: i64, to_id: Option<i64>) -> AppResult<i64> {
    let to = to_id.ok_or_else(|| {
        AppError::validation("Select a destination account for the transfer.")
    })?;
    if to == from_id {
        return Err(AppError::validation(
            "Destination account must differ from the source account.",
        ));
    }
    Ok(to)
}

pub fn validate_transaction(
    amount_raw: &str,
    date_raw: &str,
    note_raw: &str,
    kind: TxKind,
    account_id: Option<i64>,
    category_id: Option<i64>,
    to_account_id: Option<i64>,
    transfer_category_id: Option<i64>,
) -> AppResult<ValidTransaction> {
    let amount = validate_positive_amount(amount_raw)?;
    let date = validate_iso_date(date_raw)?;
    let note = validate_note(note_raw)?;
    let account_id =
        account_id.ok_or_else(|| AppError::validation("Select an account."))?;

    let (category_id, to_account_id) = match kind {
        TxKind::Transfer => {
            let to = validate_transfer_accounts(account_id, to_account_id)?;
            let cat = transfer_category_id
                .or(category_id)
                .ok_or_else(|| AppError::validation("Transfer category is missing."))?;
            (cat, Some(to))
        }
        TxKind::Income | TxKind::Expense => {
            let cat =
                category_id.ok_or_else(|| AppError::validation("Select a category."))?;
            (cat, None)
        }
    };

    Ok(ValidTransaction {
        account_id,
        category_id,
        amount,
        kind,
        to_account_id,
        date,
        note,
    })
}

pub fn validate_account(
    name_raw: &str,
    opening_raw: &str,
    notes_raw: &str,
) -> AppResult<ValidAccount> {
    Ok(ValidAccount {
        name: validate_name(name_raw, "Account name")?,
        opening_balance: validate_opening_balance(opening_raw)?,
        notes: validate_account_notes(notes_raw)?,
    })
}

pub fn validate_category(name_raw: &str, kind: CategoryKind) -> AppResult<ValidCategory> {
    Ok(ValidCategory {
        name: validate_name(name_raw, "Category name")?,
        kind,
    })
}

pub fn validate_budget(
    category_id: Option<i64>,
    year_month_raw: &str,
    amount_raw: &str,
) -> AppResult<ValidBudget> {
    let category_id =
        category_id.ok_or_else(|| AppError::validation("Select a budget category."))?;
    Ok(ValidBudget {
        category_id,
        year_month: validate_year_month(year_month_raw)?,
        limit_amount: validate_positive_amount(amount_raw)?,
    })
}

pub fn validate_recurring(
    amount_raw: &str,
    date_raw: &str,
    note_raw: &str,
    kind: TxKind,
    frequency: Frequency,
    account_id: Option<i64>,
    category_id: Option<i64>,
) -> AppResult<ValidRecurring> {
    if matches!(kind, TxKind::Transfer) {
        return Err(AppError::validation(
            "Recurring transfers are not supported.",
        ));
    }
    let account_id =
        account_id.ok_or_else(|| AppError::validation("Select an account."))?;
    let category_id =
        category_id.ok_or_else(|| AppError::validation("Select a category."))?;
    Ok(ValidRecurring {
        account_id,
        category_id,
        amount: validate_positive_amount(amount_raw)?,
        kind,
        frequency,
        next_date: validate_iso_date(date_raw)?,
        note: validate_note(note_raw)?,
    })
}

pub fn collapse_whitespace(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Returns true when `needle` appears in `haystack` (ASCII case-insensitive).
pub fn note_matches(haystack: &str, needle: &str) -> bool {
    let needle = needle.trim();
    if needle.is_empty() {
        return true;
    }
    haystack.to_ascii_lowercase().contains(&needle.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positive_amount_ok() {
        assert_eq!(validate_positive_amount("1.250.000").unwrap(), 1_250_000);
        assert_eq!(validate_positive_amount("50000").unwrap(), 50_000);
    }

    #[test]
    fn positive_amount_rejects_zero() {
        assert!(validate_positive_amount("0").is_err());
        assert!(validate_positive_amount("").is_err());
    }

    #[test]
    fn iso_date_ok_and_bad() {
        assert_eq!(
            validate_iso_date("2026-03-15").unwrap(),
            NaiveDate::from_ymd_opt(2026, 3, 15).unwrap()
        );
        assert!(validate_iso_date("15-03-2026").is_err());
        assert!(validate_iso_date("").is_err());
    }

    #[test]
    fn year_month_normalizes() {
        assert_eq!(validate_year_month("2026-3").unwrap_err().to_string().contains("YYYY-MM"), true);
        assert_eq!(validate_year_month("2026-03").unwrap(), "2026-03");
        assert!(validate_year_month("2026-13").is_err());
    }

    #[test]
    fn name_trims_and_collapses() {
        assert_eq!(validate_name("  Foo   Bar ", "Name").unwrap(), "Foo Bar");
        assert!(validate_name("   ", "Name").is_err());
    }

    #[test]
    fn note_length_limit() {
        let ok = "a".repeat(MAX_NOTE_LEN);
        assert!(validate_note(&ok).is_ok());
        let bad = "a".repeat(MAX_NOTE_LEN + 1);
        assert!(validate_note(&bad).is_err());
    }

    #[test]
    fn date_range_rules() {
        let a = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let b = NaiveDate::from_ymd_opt(2026, 2, 1).unwrap();
        assert!(validate_date_range(a, b).is_ok());
        assert!(validate_date_range(b, a).is_err());
    }

    #[test]
    fn transfer_accounts() {
        assert_eq!(validate_transfer_accounts(1, Some(2)).unwrap(), 2);
        assert!(validate_transfer_accounts(1, Some(1)).is_err());
        assert!(validate_transfer_accounts(1, None).is_err());
    }

    #[test]
    fn validate_transaction_expense() {
        let tx = validate_transaction(
            "10000",
            "2026-01-10",
            "lunch",
            TxKind::Expense,
            Some(1),
            Some(5),
            None,
            None,
        )
        .unwrap();
        assert_eq!(tx.amount, 10_000);
        assert_eq!(tx.to_account_id, None);
    }

    #[test]
    fn validate_transaction_transfer() {
        let tx = validate_transaction(
            "10000",
            "2026-01-10",
            "",
            TxKind::Transfer,
            Some(1),
            None,
            Some(2),
            Some(99),
        )
        .unwrap();
        assert_eq!(tx.to_account_id, Some(2));
        assert_eq!(tx.category_id, 99);
    }

    #[test]
    fn note_matches_case_insensitive() {
        assert!(note_matches("Grocery Store", "grocery"));
        assert!(!note_matches("Grocery Store", "fuel"));
        assert!(note_matches("anything", "  "));
    }

    #[test]
    fn recurring_rejects_transfer() {
        let err = validate_recurring(
            "1000",
            "2026-01-01",
            "",
            TxKind::Transfer,
            Frequency::Monthly,
            Some(1),
            Some(2),
        )
        .unwrap_err();
        assert!(err.to_string().contains("not supported"));
    }
}
