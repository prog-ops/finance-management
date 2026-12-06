// Mine — Transaction filters and report period helpers

use chrono::{Datelike, Local, NaiveDate};

use crate::error::{AppError, AppResult};
use crate::models::{MonthSummary, TxKind};
use crate::validation::{validate_date_range, validate_iso_date, validate_year_month};

/// Optional filter applied when listing or exporting transactions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TxFilter {
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
    pub kind: Option<TxKind>,
    pub account_id: Option<i64>,
    pub category_id: Option<i64>,
    pub note_query: String,
    pub limit: i64,
}

impl TxFilter {
    pub fn new() -> Self {
        Self {
            limit: 500,
            ..Self::default()
        }
    }

    pub fn with_limit(mut self, limit: i64) -> Self {
        self.limit = limit.clamp(1, 100_000);
        self
    }

    pub fn clear_criteria(&mut self) {
        self.date_from = None;
        self.date_to = None;
        self.kind = None;
        self.account_id = None;
        self.category_id = None;
        self.note_query.clear();
    }

    pub fn is_active(&self) -> bool {
        self.date_from.is_some()
            || self.date_to.is_some()
            || self.kind.is_some()
            || self.account_id.is_some()
            || self.category_id.is_some()
            || !self.note_query.trim().is_empty()
    }

    /// Parse UI string fields into a filter. Empty strings mean "no constraint".
    pub fn from_ui(
        from_raw: &str,
        to_raw: &str,
        kind: Option<TxKind>,
        account_id: Option<i64>,
        category_id: Option<i64>,
        note_query: &str,
        limit: i64,
    ) -> AppResult<Self> {
        let date_from = parse_optional_date(from_raw)?;
        let date_to = parse_optional_date(to_raw)?;
        if let (Some(a), Some(b)) = (date_from, date_to) {
            validate_date_range(a, b)?;
        }
        Ok(Self {
            date_from,
            date_to,
            kind,
            account_id,
            category_id,
            note_query: note_query.trim().to_string(),
            limit: limit.clamp(1, 100_000),
        })
    }

    pub fn summary_label(&self) -> String {
        let mut parts = Vec::new();
        if let Some(d) = self.date_from {
            parts.push(format!("from {d}"));
        }
        if let Some(d) = self.date_to {
            parts.push(format!("to {d}"));
        }
        if let Some(k) = self.kind {
            parts.push(k.as_str().to_string());
        }
        if self.account_id.is_some() {
            parts.push("account".into());
        }
        if self.category_id.is_some() {
            parts.push("category".into());
        }
        if !self.note_query.is_empty() {
            parts.push(format!("note~{}", self.note_query));
        }
        if parts.is_empty() {
            "no filters".into()
        } else {
            parts.join(", ")
        }
    }
}

fn parse_optional_date(raw: &str) -> AppResult<Option<NaiveDate>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    validate_iso_date(t).map(Some)
}

/// Inclusive calendar period used by Reports and PDF export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportPeriod {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

impl ReportPeriod {
    pub fn current_month() -> Self {
        let today = Local::now().date_naive();
        let from = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
        let to = last_day_of_month(today.year(), today.month()).unwrap_or(today);
        Self { from, to }
    }

    pub fn from_year_month(ym: &str) -> AppResult<Self> {
        let ym = validate_year_month(ym)?;
        let year: i32 = ym[0..4].parse().map_err(|_| {
            AppError::parse("month", "invalid year")
        })?;
        let month: u32 = ym[5..7].parse().map_err(|_| {
            AppError::parse("month", "invalid month")
        })?;
        let from = NaiveDate::from_ymd_opt(year, month, 1)
            .ok_or_else(|| AppError::parse("month", "invalid calendar month"))?;
        let to = last_day_of_month(year, month)
            .ok_or_else(|| AppError::parse("month", "invalid calendar month"))?;
        Ok(Self { from, to })
    }

    pub fn from_raw(from_raw: &str, to_raw: &str) -> AppResult<Self> {
        let from = validate_iso_date(from_raw)?;
        let to = validate_iso_date(to_raw)?;
        validate_date_range(from, to)?;
        Ok(Self { from, to })
    }

    pub fn label(&self) -> String {
        if self.from == self.to {
            self.from.to_string()
        } else {
            format!("{} → {}", self.from, self.to)
        }
    }

    pub fn contains(&self, date: NaiveDate) -> bool {
        date >= self.from && date <= self.to
    }

    pub fn as_tx_filter(&self) -> TxFilter {
        TxFilter {
            date_from: Some(self.from),
            date_to: Some(self.to),
            limit: 100_000,
            ..TxFilter::default()
        }
    }

    pub fn month_keys(&self) -> Vec<String> {
        let mut y = self.from.year();
        let mut m = self.from.month();
        let end_y = self.to.year();
        let end_m = self.to.month();
        let mut keys = Vec::new();
        loop {
            keys.push(format!("{y:04}-{m:02}"));
            if y == end_y && m == end_m {
                break;
            }
            if m == 12 {
                m = 1;
                y += 1;
            } else {
                m += 1;
            }
            if keys.len() > 120 {
                break;
            }
        }
        keys
    }
}

pub fn last_day_of_month(year: i32, month: u32) -> Option<NaiveDate> {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let first_next = NaiveDate::from_ymd_opt(ny, nm, 1)?;
    Some(first_next.pred_opt().unwrap_or(first_next))
}

/// Combine income/expense into a net-focused status string.
pub fn period_status_line(period: &ReportPeriod, summary: &MonthSummary) -> String {
    format!(
        "Period {} — income {}, expense {}, net {}",
        period.label(),
        crate::util::format_idr(summary.income),
        crate::util::format_idr(summary.expense),
        crate::util::format_idr(summary.net()),
    )
}

/// Optional kind pick-list including an "All" sentinel for UI filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindFilter {
    All,
    Income,
    Expense,
    Transfer,
}

impl KindFilter {
    pub const ALL: [KindFilter; 4] = [
        Self::All,
        Self::Income,
        Self::Expense,
        Self::Transfer,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "All kinds",
            Self::Income => "Income",
            Self::Expense => "Expense",
            Self::Transfer => "Transfer",
        }
    }

    pub fn to_tx_kind(self) -> Option<TxKind> {
        match self {
            Self::All => None,
            Self::Income => Some(TxKind::Income),
            Self::Expense => Some(TxKind::Expense),
            Self::Transfer => Some(TxKind::Transfer),
        }
    }

    pub fn from_tx_kind(kind: Option<TxKind>) -> Self {
        match kind {
            None => Self::All,
            Some(TxKind::Income) => Self::Income,
            Some(TxKind::Expense) => Self::Expense,
            Some(TxKind::Transfer) => Self::Transfer,
        }
    }
}

impl std::fmt::Display for KindFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_from_ui_empty_is_inactive() {
        let f = TxFilter::from_ui("", "", None, None, None, "", 200).unwrap();
        assert!(!f.is_active());
        assert_eq!(f.summary_label(), "no filters");
    }

    #[test]
    fn filter_rejects_inverted_range() {
        let err = TxFilter::from_ui("2026-02-01", "2026-01-01", None, None, None, "", 100)
            .unwrap_err();
        assert!(err.to_string().contains("End date"));
    }

    #[test]
    fn report_period_from_month() {
        let p = ReportPeriod::from_year_month("2026-02").unwrap();
        assert_eq!(p.from, NaiveDate::from_ymd_opt(2026, 2, 1).unwrap());
        assert_eq!(p.to, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    }

    #[test]
    fn report_period_month_keys() {
        let p = ReportPeriod {
            from: NaiveDate::from_ymd_opt(2025, 11, 1).unwrap(),
            to: NaiveDate::from_ymd_opt(2026, 2, 15).unwrap(),
        };
        assert_eq!(
            p.month_keys(),
            vec![
                "2025-11".to_string(),
                "2025-12".to_string(),
                "2026-01".to_string(),
                "2026-02".to_string()
            ]
        );
    }

    #[test]
    fn kind_filter_roundtrip() {
        assert_eq!(KindFilter::Expense.to_tx_kind(), Some(TxKind::Expense));
        assert_eq!(KindFilter::from_tx_kind(None), KindFilter::All);
        assert_eq!(KindFilter::All.as_str(), "All kinds");
    }

    #[test]
    fn last_day_handles_leap() {
        assert_eq!(
            last_day_of_month(2024, 2),
            NaiveDate::from_ymd_opt(2024, 2, 29)
        );
        assert_eq!(
            last_day_of_month(2025, 2),
            NaiveDate::from_ymd_opt(2025, 2, 28)
        );
    }
}
