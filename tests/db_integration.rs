// Mine — Integration tests for SQLite finance workflows

use chrono::{Duration, Local, NaiveDate};
use finance_manager::db::Database;
use finance_manager::filter::{ReportPeriod, TxFilter};
use finance_manager::models::{AccountType, CategoryKind, Frequency, TxKind};
use finance_manager::validation::{
    validate_budget, validate_transaction, validate_year_month,
};

// Re-export modules through a thin test harness by compiling against the library.
// The binary crate is converted to expose a lib for these tests.

fn db() -> Database {
    Database::open_memory().expect("open memory db")
}

fn ids(db: &Database) -> (i64, i64, i64) {
    let cash = db
        .list_accounts()
        .unwrap()
        .into_iter()
        .find(|a| a.name == "Cash")
        .unwrap()
        .id;
    let food = db.find_category_by_name("Food").unwrap().unwrap().id;
    let salary = db.find_category_by_name("Salary").unwrap().unwrap().id;
    (cash, food, salary)
}

#[test]
fn end_to_end_month_cashflow() {
    let db = db();
    let (cash, food, salary) = ids(&db);

    db.add_transaction(
        cash,
        salary,
        5_000_000,
        TxKind::Income,
        None,
        NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
        "salary",
    )
    .unwrap();
    db.add_transaction(
        cash,
        food,
        150_000,
        TxKind::Expense,
        None,
        NaiveDate::from_ymd_opt(2026, 3, 2).unwrap(),
        "groceries",
    )
    .unwrap();

    let summary = db.month_summary("2026-03").unwrap();
    assert_eq!(summary.income, 5_000_000);
    assert_eq!(summary.expense, 150_000);
    assert_eq!(summary.net(), 4_850_000);
    assert_eq!(db.total_balance().unwrap(), 4_850_000);
}

#[test]
fn edit_transaction_recalculates_balance() {
    let db = db();
    let (cash, food, _) = ids(&db);
    let d = NaiveDate::from_ymd_opt(2026, 4, 10).unwrap();
    let id = db
        .add_transaction(cash, food, 20_000, TxKind::Expense, None, d, "a")
        .unwrap();
    db.update_transaction(id, cash, food, 5_000, TxKind::Expense, None, d, "b")
        .unwrap();
    assert_eq!(db.get_account(cash).unwrap().unwrap().balance, -5_000);
}

#[test]
fn filter_by_kind_and_note() {
    let db = db();
    let (cash, food, salary) = ids(&db);
    db.add_transaction(
        cash,
        salary,
        1000,
        TxKind::Income,
        None,
        NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
        "bonus pay",
    )
    .unwrap();
    db.add_transaction(
        cash,
        food,
        1000,
        TxKind::Expense,
        None,
        NaiveDate::from_ymd_opt(2026, 1, 2).unwrap(),
        "snack",
    )
    .unwrap();

    let income_only = db
        .list_transactions_filtered(&TxFilter {
            kind: Some(TxKind::Income),
            note_query: "bonus".into(),
            limit: 50,
            ..TxFilter::default()
        })
        .unwrap();
    assert_eq!(income_only.len(), 1);
    assert_eq!(income_only[0].kind, TxKind::Income);
}

#[test]
fn transfer_and_period_report() {
    let db = db();
    let (cash, _, _) = ids(&db);
    let bank = db.add_account("Bank", AccountType::Bank, 100_000, "").unwrap();
    let transfer = db.find_category_by_name("Transfer").unwrap().unwrap().id;
    db.add_transaction(
        cash,
        transfer,
        40_000,
        TxKind::Transfer,
        Some(bank),
        NaiveDate::from_ymd_opt(2026, 5, 5).unwrap(),
        "move",
    )
    .unwrap();

    let period = ReportPeriod::from_year_month("2026-05").unwrap();
    // Transfers are not income/expense
    let summary = db.period_summary(&period).unwrap();
    assert_eq!(summary.income, 0);
    assert_eq!(summary.expense, 0);
    assert_eq!(db.get_account(cash).unwrap().unwrap().balance, -40_000);
    assert_eq!(db.get_account(bank).unwrap().unwrap().balance, 140_000);
}

#[test]
fn budget_overspend_detection() {
    let db = db();
    let (cash, food, _) = ids(&db);
    db.upsert_budget(food, "2026-09", 50_000).unwrap();
    db.add_transaction(
        cash,
        food,
        60_000,
        TxKind::Expense,
        None,
        NaiveDate::from_ymd_opt(2026, 9, 8).unwrap(),
        "party",
    )
    .unwrap();
    let b = &db.list_budgets("2026-09").unwrap()[0];
    assert!(b.is_over());
    assert_eq!(b.remaining(), -10_000);
}

#[test]
fn recurring_daily_catches_up() {
    let db = db();
    let (cash, food, _) = ids(&db);
    let start = Local::now().date_naive() - Duration::days(2);
    db.add_recurring(
        cash,
        food,
        3_000,
        TxKind::Expense,
        Frequency::Daily,
        start,
        "milk",
    )
    .unwrap();
    let n = db.process_due_recurring().unwrap();
    assert!(n >= 2);
}

#[test]
fn validation_helpers_reject_bad_input() {
    assert!(validate_year_month("2026-13").is_err());
    assert!(validate_budget(None, "2026-01", "1000").is_err());
    assert!(validate_transaction(
        "0",
        "2026-01-01",
        "",
        TxKind::Expense,
        Some(1),
        Some(1),
        None,
        None
    )
    .is_err());
}

#[test]
fn category_crud_and_unique_name() {
    let db = db();
    let id = db
        .add_category("Gadgets", CategoryKind::Expense)
        .unwrap();
    db.update_category(id, "Tech Gadgets", CategoryKind::Expense)
        .unwrap();
    let found = db.find_category_by_name("Tech Gadgets").unwrap().unwrap();
    assert_eq!(found.id, id);
    assert!(db.add_category("Tech Gadgets", CategoryKind::Expense).is_err());
}

#[test]
fn csv_roundtrip_row_count() {
    let db = db();
    let (cash, food, _) = ids(&db);
    for i in 0..5 {
        db.add_transaction(
            cash,
            food,
            1000 + i,
            TxKind::Expense,
            None,
            NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
            &format!("n{i}"),
        )
        .unwrap();
    }
    let path = std::env::temp_dir().join(format!("fm-int-{}.csv", std::process::id()));
    let n = db.export_transactions_csv(&path).unwrap();
    assert_eq!(n, 5);
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(body.lines().count() >= 6); // header + 5
    let _ = std::fs::remove_file(path);
}

#[test]
fn schema_version_stable() {
    let db = db();
    assert!(db.schema_version().unwrap() >= 3);
    // Re-open path not available for memory; migrate idempotency covered in unit tests.
}
