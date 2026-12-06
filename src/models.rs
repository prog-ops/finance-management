// Mine — Domain models for personal finance

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountType {
    Cash,
    Bank,
    EWallet,
    Investment,
    Other,
}

impl AccountType {
    pub const ALL: [AccountType; 5] = [
        Self::Cash,
        Self::Bank,
        Self::EWallet,
        Self::Investment,
        Self::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cash => "Cash",
            Self::Bank => "Bank",
            Self::EWallet => "E-Wallet",
            Self::Investment => "Investment",
            Self::Other => "Other",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "Bank" => Self::Bank,
            "E-Wallet" => Self::EWallet,
            "Investment" => Self::Investment,
            "Other" => Self::Other,
            _ => Self::Cash,
        }
    }
}

impl std::fmt::Display for AccountType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CategoryKind {
    Income,
    Expense,
}

impl CategoryKind {
    pub const ALL: [CategoryKind; 2] = [Self::Income, Self::Expense];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "Income",
            Self::Expense => "Expense",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "Income" => Self::Income,
            _ => Self::Expense,
        }
    }
}

impl std::fmt::Display for CategoryKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TxKind {
    Income,
    Expense,
    Transfer,
}

impl TxKind {
    pub const ALL: [TxKind; 3] = [Self::Income, Self::Expense, Self::Transfer];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "Income",
            Self::Expense => "Expense",
            Self::Transfer => "Transfer",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "Income" => Self::Income,
            "Transfer" => Self::Transfer,
            _ => Self::Expense,
        }
    }

    pub fn matches_category_kind(self, kind: CategoryKind) -> bool {
        match self {
            Self::Income => kind == CategoryKind::Income,
            Self::Expense => kind == CategoryKind::Expense,
            Self::Transfer => true,
        }
    }
}

impl std::fmt::Display for TxKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Frequency {
    pub const ALL: [Frequency; 4] = [Self::Daily, Self::Weekly, Self::Monthly, Self::Yearly];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
            Self::Yearly => "Yearly",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "Daily" => Self::Daily,
            "Weekly" => Self::Weekly,
            "Yearly" => Self::Yearly,
            _ => Self::Monthly,
        }
    }

    pub fn advance(self, date: NaiveDate) -> NaiveDate {
        match self {
            Self::Daily => date + chrono::Duration::days(1),
            Self::Weekly => date + chrono::Duration::weeks(1),
            Self::Monthly => {
                let (y, m, d) = (date.year(), date.month(), date.day());
                let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
                NaiveDate::from_ymd_opt(ny, nm, d.min(28))
                    .or_else(|| NaiveDate::from_ymd_opt(ny, nm, 1))
                    .unwrap_or(date)
            }
            Self::Yearly => {
                let y = date.year() + 1;
                NaiveDate::from_ymd_opt(y, date.month(), date.day())
                    .or_else(|| NaiveDate::from_ymd_opt(y, date.month(), 28))
                    .unwrap_or(date)
            }
        }
    }
}

impl std::fmt::Display for Frequency {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub account_type: AccountType,
    pub opening_balance: i64,
    pub notes: String,
    pub balance: i64,
}

impl PartialEq for Account {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Account {}

impl std::fmt::Display for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.name, format_balance_short(self.balance))
    }
}

fn format_balance_short(amount: i64) -> String {
    crate::util::format_idr(amount)
}

/// Sentinel used in filter pick-lists for "any account".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountFilterOption {
    pub id: Option<i64>,
    pub label: String,
}

impl std::fmt::Display for AccountFilterOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

#[derive(Debug, Clone)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub kind: CategoryKind,
}

impl PartialEq for Category {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Category {}

impl std::fmt::Display for Category {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} [{}]", self.name, self.kind)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryFilterOption {
    pub id: Option<i64>,
    pub label: String,
}

impl std::fmt::Display for CategoryFilterOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Transaction {
    pub id: i64,
    pub account_id: i64,
    pub category_id: i64,
    pub amount: i64,
    pub kind: TxKind,
    pub to_account_id: Option<i64>,
    pub date: NaiveDate,
    pub note: String,
    pub account_name: String,
    pub category_name: String,
    pub to_account_name: Option<String>,
}

impl Transaction {
    pub fn list_label(&self) -> String {
        let dest = if self.kind == TxKind::Transfer {
            self.to_account_name
                .as_deref()
                .map(|n| format!(" → {n}"))
                .unwrap_or_default()
        } else {
            format!(" / {}", self.category_name)
        };
        let note = if self.note.is_empty() {
            String::new()
        } else {
            format!(" ({})", crate::util::truncate_chars(&self.note, 40))
        };
        format!(
            "{}  {}  {}{}  {}{}",
            self.date,
            self.kind,
            self.account_name,
            dest,
            crate::util::format_idr(self.amount),
            note
        )
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Budget {
    pub id: i64,
    pub category_id: i64,
    pub year_month: String,
    pub limit_amount: i64,
    pub category_name: String,
    pub spent: i64,
}

impl Budget {
    pub fn remaining(&self) -> i64 {
        self.limit_amount - self.spent
    }

    pub fn is_over(&self) -> bool {
        self.spent > self.limit_amount
    }
}

#[derive(Debug, Clone)]
pub struct Recurring {
    pub id: i64,
    pub account_id: i64,
    pub category_id: i64,
    pub amount: i64,
    pub kind: TxKind,
    pub frequency: Frequency,
    pub next_date: NaiveDate,
    pub note: String,
    pub active: bool,
    pub account_name: String,
    pub category_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MonthSummary {
    pub income: i64,
    pub expense: i64,
}

impl MonthSummary {
    pub fn net(&self) -> i64 {
        self.income - self.expense
    }

    pub fn add_income(&mut self, amount: i64) {
        self.income = self.income.saturating_add(amount);
    }

    pub fn add_expense(&mut self, amount: i64) {
        self.expense = self.expense.saturating_add(amount);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategorySpend {
    pub name: String,
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub id: i64,
    pub at: String,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<i64>,
    pub detail: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequency_monthly_advances() {
        let d = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        let n = Frequency::Monthly.advance(d);
        assert_eq!(n, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    }

    #[test]
    fn tx_kind_category_match() {
        assert!(TxKind::Income.matches_category_kind(CategoryKind::Income));
        assert!(!TxKind::Income.matches_category_kind(CategoryKind::Expense));
        assert!(TxKind::Transfer.matches_category_kind(CategoryKind::Expense));
    }

    #[test]
    fn budget_over_flag() {
        let b = Budget {
            id: 1,
            category_id: 1,
            year_month: "2026-01".into(),
            limit_amount: 100,
            category_name: "Food".into(),
            spent: 150,
        };
        assert!(b.is_over());
        assert_eq!(b.remaining(), -50);
    }

    #[test]
    fn month_summary_net() {
        let mut s = MonthSummary {
            income: 100,
            expense: 40,
        };
        assert_eq!(s.net(), 60);
        s.add_expense(10);
        assert_eq!(s.expense, 50);
    }
}
