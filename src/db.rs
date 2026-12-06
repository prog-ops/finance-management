// Mine — SQLite persistence layer with filters, edits, audit, backup

use anyhow::{Context, Result};
use chrono::{Datelike, Local, NaiveDate};
use directories::ProjectDirs;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

use crate::filter::{ReportPeriod, TxFilter};
use crate::migrate;
use crate::models::*;
use crate::validation::note_matches;

pub struct Database {
    conn: Connection,
    path: Option<PathBuf>,
}

impl Database {
    pub fn open_default() -> Result<Self> {
        let path = db_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)
            .with_context(|| format!("Failed to open database at {}", path.display()))?;
        let db = Self {
            conn,
            path: Some(path),
        };
        db.migrate()?;
        db.seed_if_empty()?;
        Ok(db)
    }

    /// In-memory database for unit/integration tests.
    pub fn open_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn, path: None };
        db.migrate()?;
        db.seed_if_empty()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        migrate::run(&self.conn)
    }

    pub fn schema_version(&self) -> Result<i32> {
        migrate::schema_version(&self.conn)
    }

    fn seed_if_empty(&self) -> Result<()> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(());
        }

        let now = Local::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO accounts (name, account_type, opening_balance, notes, created_at)
             VALUES (?1, ?2, 0, '', ?3)",
            params!["Cash", "Cash", now],
        )?;

        let defaults = [
            ("Salary", "Income"),
            ("Freelance", "Income"),
            ("Gift", "Income"),
            ("Other Income", "Income"),
            ("Food", "Expense"),
            ("Transport", "Expense"),
            ("Housing", "Expense"),
            ("Utilities", "Expense"),
            ("Shopping", "Expense"),
            ("Health", "Expense"),
            ("Entertainment", "Expense"),
            ("Education", "Expense"),
            ("Transfer", "Expense"),
            ("Other Expense", "Expense"),
        ];

        for (name, kind) in defaults {
            self.conn.execute(
                "INSERT INTO categories (name, kind, created_at) VALUES (?1, ?2, ?3)",
                params![name, kind, now],
            )?;
        }
        Ok(())
    }

    fn audit(&self, action: &str, entity: &str, entity_id: Option<i64>, detail: &str) {
        let now = Local::now().to_rfc3339();
        let _ = self.conn.execute(
            "INSERT INTO audit_log (at, action, entity, entity_id, detail)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![now, action, entity, entity_id, detail],
        );
    }

    pub fn list_audit(&self, limit: i64) -> Result<Vec<AuditEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, at, action, entity, entity_id, detail
             FROM audit_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(AuditEntry {
                id: row.get(0)?,
                at: row.get(1)?,
                action: row.get(2)?,
                entity: row.get(3)?,
                entity_id: row.get(4)?,
                detail: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    // —— Accounts ——

    pub fn list_accounts(&self) -> Result<Vec<Account>> {
        let mut stmt = self.conn.prepare(
            "SELECT a.id, a.name, a.account_type, a.opening_balance, a.notes,
                a.opening_balance
                  + COALESCE((
                      SELECT SUM(CASE
                        WHEN t.kind = 'Income' THEN t.amount
                        WHEN t.kind = 'Expense' THEN -t.amount
                        WHEN t.kind = 'Transfer' THEN -t.amount
                        ELSE 0 END)
                      FROM transactions t WHERE t.account_id = a.id
                  ), 0)
                  + COALESCE((
                      SELECT SUM(t.amount) FROM transactions t
                      WHERE t.kind = 'Transfer' AND t.to_account_id = a.id
                  ), 0) AS balance
             FROM accounts a
             ORDER BY a.name",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Account {
                id: row.get(0)?,
                name: row.get(1)?,
                account_type: AccountType::parse(&row.get::<_, String>(2)?),
                opening_balance: row.get(3)?,
                notes: row.get(4)?,
                balance: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_account(&self, id: i64) -> Result<Option<Account>> {
        Ok(self.list_accounts()?.into_iter().find(|a| a.id == id))
    }

    pub fn add_account(
        &self,
        name: &str,
        account_type: AccountType,
        opening_balance: i64,
        notes: &str,
    ) -> Result<i64> {
        let now = Local::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO accounts (name, account_type, opening_balance, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![name, account_type.as_str(), opening_balance, notes, now],
        )?;
        let id = self.conn.last_insert_rowid();
        self.audit("create", "account", Some(id), name);
        Ok(id)
    }

    pub fn update_account(
        &self,
        id: i64,
        name: &str,
        account_type: AccountType,
        opening_balance: i64,
        notes: &str,
    ) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE accounts SET name=?1, account_type=?2, opening_balance=?3, notes=?4 WHERE id=?5",
            params![name, account_type.as_str(), opening_balance, notes, id],
        )?;
        if n == 0 {
            anyhow::bail!("Account {id} not found");
        }
        self.audit("update", "account", Some(id), name);
        Ok(())
    }

    pub fn delete_account(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM accounts WHERE id=?1", params![id])?;
        self.audit("delete", "account", Some(id), "");
        Ok(())
    }

    // —— Categories ——

    pub fn list_categories(&self) -> Result<Vec<Category>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, kind FROM categories ORDER BY kind, name",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                kind: CategoryKind::parse(&row.get::<_, String>(2)?),
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn find_category_by_name(&self, name: &str) -> Result<Option<Category>> {
        Ok(self
            .list_categories()?
            .into_iter()
            .find(|c| c.name.eq_ignore_ascii_case(name)))
    }

    pub fn add_category(&self, name: &str, kind: CategoryKind) -> Result<i64> {
        let now = Local::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO categories (name, kind, created_at) VALUES (?1, ?2, ?3)",
            params![name, kind.as_str(), now],
        )?;
        let id = self.conn.last_insert_rowid();
        self.audit("create", "category", Some(id), name);
        Ok(id)
    }

    pub fn update_category(&self, id: i64, name: &str, kind: CategoryKind) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE categories SET name=?1, kind=?2 WHERE id=?3",
            params![name, kind.as_str(), id],
        )?;
        if n == 0 {
            anyhow::bail!("Category {id} not found");
        }
        self.audit("update", "category", Some(id), name);
        Ok(())
    }

    pub fn delete_category(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM categories WHERE id=?1", params![id])?;
        self.audit("delete", "category", Some(id), "");
        Ok(())
    }

    // —— Transactions ——

    pub fn list_transactions(&self, limit: i64) -> Result<Vec<Transaction>> {
        self.list_transactions_filtered(&TxFilter {
            limit,
            ..TxFilter::default()
        })
    }

    pub fn list_transactions_filtered(&self, filter: &TxFilter) -> Result<Vec<Transaction>> {
        let mut sql = String::from(
            "SELECT t.id, t.account_id, t.category_id, t.amount, t.kind, t.to_account_id,
                    t.date, t.note, a.name, c.name,
                    (SELECT name FROM accounts WHERE id = t.to_account_id)
             FROM transactions t
             JOIN accounts a ON a.id = t.account_id
             JOIN categories c ON c.id = t.category_id
             WHERE 1=1",
        );

        let mut binds: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

        if let Some(from) = filter.date_from {
            sql.push_str(" AND t.date >= ?");
            binds.push(Box::new(from.to_string()));
        }
        if let Some(to) = filter.date_to {
            sql.push_str(" AND t.date <= ?");
            binds.push(Box::new(to.to_string()));
        }
        if let Some(kind) = filter.kind {
            sql.push_str(" AND t.kind = ?");
            binds.push(Box::new(kind.as_str().to_string()));
        }
        if let Some(account_id) = filter.account_id {
            sql.push_str(" AND (t.account_id = ? OR t.to_account_id = ?)");
            binds.push(Box::new(account_id));
            binds.push(Box::new(account_id));
        }
        if let Some(category_id) = filter.category_id {
            sql.push_str(" AND t.category_id = ?");
            binds.push(Box::new(category_id));
        }

        sql.push_str(" ORDER BY t.date DESC, t.id DESC LIMIT ?");
        binds.push(Box::new(filter.limit));

        let mut stmt = self.conn.prepare(&sql)?;
        let params_ref: Vec<&dyn rusqlite::types::ToSql> =
            binds.iter().map(|b| b.as_ref()).collect();
        let rows = stmt.query_map(params_ref.as_slice(), map_transaction)?;
        let mut out = rows.collect::<Result<Vec<_>, _>>()?;

        let q = filter.note_query.trim();
        if !q.is_empty() {
            out.retain(|t| note_matches(&t.note, q) || note_matches(&t.category_name, q));
        }
        Ok(out)
    }

    pub fn get_transaction(&self, id: i64) -> Result<Option<Transaction>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.account_id, t.category_id, t.amount, t.kind, t.to_account_id,
                    t.date, t.note, a.name, c.name,
                    (SELECT name FROM accounts WHERE id = t.to_account_id)
             FROM transactions t
             JOIN accounts a ON a.id = t.account_id
             JOIN categories c ON c.id = t.category_id
             WHERE t.id = ?1",
        )?;
        let mut rows = stmt.query_map(params![id], map_transaction)?;
        Ok(rows.next().transpose()?)
    }

    pub fn add_transaction(
        &self,
        account_id: i64,
        category_id: i64,
        amount: i64,
        kind: TxKind,
        to_account_id: Option<i64>,
        date: NaiveDate,
        note: &str,
    ) -> Result<i64> {
        let now = Local::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO transactions
             (account_id, category_id, amount, kind, to_account_id, date, note, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![
                account_id,
                category_id,
                amount,
                kind.as_str(),
                to_account_id,
                date.to_string(),
                note,
                now
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        self.audit(
            "create",
            "transaction",
            Some(id),
            &format!("{kind} {amount} on {date}"),
        );
        Ok(id)
    }

    pub fn update_transaction(
        &self,
        id: i64,
        account_id: i64,
        category_id: i64,
        amount: i64,
        kind: TxKind,
        to_account_id: Option<i64>,
        date: NaiveDate,
        note: &str,
    ) -> Result<()> {
        let now = Local::now().to_rfc3339();
        let n = self.conn.execute(
            "UPDATE transactions
             SET account_id=?1, category_id=?2, amount=?3, kind=?4, to_account_id=?5,
                 date=?6, note=?7, updated_at=?8
             WHERE id=?9",
            params![
                account_id,
                category_id,
                amount,
                kind.as_str(),
                to_account_id,
                date.to_string(),
                note,
                now,
                id
            ],
        )?;
        if n == 0 {
            anyhow::bail!("Transaction {id} not found");
        }
        self.audit(
            "update",
            "transaction",
            Some(id),
            &format!("{kind} {amount} on {date}"),
        );
        Ok(())
    }

    pub fn delete_transaction(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM transactions WHERE id=?1", params![id])?;
        self.audit("delete", "transaction", Some(id), "");
        Ok(())
    }

    // —— Budgets ——

    pub fn list_budgets(&self, year_month: &str) -> Result<Vec<Budget>> {
        let mut stmt = self.conn.prepare(
            "SELECT b.id, b.category_id, b.year_month, b.limit_amount, c.name,
                COALESCE((
                  SELECT SUM(t.amount) FROM transactions t
                  WHERE t.category_id = b.category_id
                    AND t.kind = 'Expense'
                    AND substr(t.date, 1, 7) = b.year_month
                ), 0) AS spent
             FROM budgets b
             JOIN categories c ON c.id = b.category_id
             WHERE b.year_month = ?1
             ORDER BY c.name",
        )?;
        let rows = stmt.query_map(params![year_month], |row| {
            Ok(Budget {
                id: row.get(0)?,
                category_id: row.get(1)?,
                year_month: row.get(2)?,
                limit_amount: row.get(3)?,
                category_name: row.get(4)?,
                spent: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn upsert_budget(&self, category_id: i64, year_month: &str, limit_amount: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO budgets (category_id, year_month, limit_amount)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(category_id, year_month)
             DO UPDATE SET limit_amount = excluded.limit_amount",
            params![category_id, year_month, limit_amount],
        )?;
        self.audit(
            "upsert",
            "budget",
            Some(category_id),
            &format!("{year_month}={limit_amount}"),
        );
        Ok(())
    }

    pub fn delete_budget(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM budgets WHERE id=?1", params![id])?;
        self.audit("delete", "budget", Some(id), "");
        Ok(())
    }

    // —— Recurring ——

    pub fn list_recurring(&self) -> Result<Vec<Recurring>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.account_id, r.category_id, r.amount, r.kind, r.frequency,
                    r.next_date, r.note, r.active, a.name, c.name
             FROM recurring r
             JOIN accounts a ON a.id = r.account_id
             JOIN categories c ON c.id = r.category_id
             ORDER BY r.active DESC, r.next_date",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Recurring {
                id: row.get(0)?,
                account_id: row.get(1)?,
                category_id: row.get(2)?,
                amount: row.get(3)?,
                kind: TxKind::parse(&row.get::<_, String>(4)?),
                frequency: Frequency::parse(&row.get::<_, String>(5)?),
                next_date: NaiveDate::parse_from_str(&row.get::<_, String>(6)?, "%Y-%m-%d")
                    .unwrap_or_else(|_| Local::now().date_naive()),
                note: row.get(7)?,
                active: row.get::<_, i64>(8)? != 0,
                account_name: row.get(9)?,
                category_name: row.get(10)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn add_recurring(
        &self,
        account_id: i64,
        category_id: i64,
        amount: i64,
        kind: TxKind,
        frequency: Frequency,
        next_date: NaiveDate,
        note: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO recurring
             (account_id, category_id, amount, kind, frequency, next_date, note, active)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)",
            params![
                account_id,
                category_id,
                amount,
                kind.as_str(),
                frequency.as_str(),
                next_date.to_string(),
                note
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        self.audit("create", "recurring", Some(id), note);
        Ok(id)
    }

    pub fn set_recurring_active(&self, id: i64, active: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE recurring SET active=?1 WHERE id=?2",
            params![if active { 1 } else { 0 }, id],
        )?;
        Ok(())
    }

    pub fn delete_recurring(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM recurring WHERE id=?1", params![id])?;
        self.audit("delete", "recurring", Some(id), "");
        Ok(())
    }

    /// Apply due recurring rules into real transactions.
    pub fn process_due_recurring(&self) -> Result<usize> {
        let today = Local::now().date_naive();
        let items = self.list_recurring()?;
        let mut count = 0usize;

        for item in items {
            if !item.active {
                continue;
            }
            let mut next = item.next_date;
            while next <= today {
                self.add_transaction(
                    item.account_id,
                    item.category_id,
                    item.amount,
                    item.kind,
                    None,
                    next,
                    &format!("Recurring: {}", item.note),
                )?;
                next = item.frequency.advance(next);
                count += 1;
            }
            self.conn.execute(
                "UPDATE recurring SET next_date=?1 WHERE id=?2",
                params![next.to_string(), item.id],
            )?;
        }
        Ok(count)
    }

    // —— Reports ——

    pub fn month_summary(&self, year_month: &str) -> Result<MonthSummary> {
        let period = ReportPeriod::from_year_month(year_month)
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        self.period_summary(&period)
    }

    pub fn period_summary(&self, period: &ReportPeriod) -> Result<MonthSummary> {
        let from = period.from.to_string();
        let to = period.to.to_string();
        let income: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(amount),0) FROM transactions
             WHERE kind='Income' AND date >= ?1 AND date <= ?2",
            params![from, to],
            |r| r.get(0),
        )?;
        let expense: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(amount),0) FROM transactions
             WHERE kind='Expense' AND date >= ?1 AND date <= ?2",
            params![from, to],
            |r| r.get(0),
        )?;
        Ok(MonthSummary { income, expense })
    }

    pub fn expense_by_category(&self, year_month: &str) -> Result<Vec<CategorySpend>> {
        let period = ReportPeriod::from_year_month(year_month)
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        self.expense_by_category_period(&period)
    }

    pub fn expense_by_category_period(&self, period: &ReportPeriod) -> Result<Vec<CategorySpend>> {
        self.spend_by_category_period(period, TxKind::Expense)
    }

    pub fn income_by_category_period(&self, period: &ReportPeriod) -> Result<Vec<CategorySpend>> {
        self.spend_by_category_period(period, TxKind::Income)
    }

    fn spend_by_category_period(
        &self,
        period: &ReportPeriod,
        kind: TxKind,
    ) -> Result<Vec<CategorySpend>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.name, COALESCE(SUM(t.amount),0)
             FROM transactions t
             JOIN categories c ON c.id = t.category_id
             WHERE t.kind=?1 AND t.date >= ?2 AND t.date <= ?3
             GROUP BY c.id
             ORDER BY 2 DESC",
        )?;
        let rows = stmt.query_map(
            params![kind.as_str(), period.from.to_string(), period.to.to_string()],
            |row| {
                Ok(CategorySpend {
                    name: row.get(0)?,
                    amount: row.get(1)?,
                })
            },
        )?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn monthly_totals(&self, months: usize) -> Result<Vec<(String, MonthSummary)>> {
        let today = Local::now().date_naive();
        let mut out = Vec::new();
        let mut y = today.year();
        let mut m = today.month();
        let mut keys = Vec::new();
        for _ in 0..months {
            keys.push(format!("{:04}-{:02}", y, m));
            if m == 1 {
                m = 12;
                y -= 1;
            } else {
                m -= 1;
            }
        }
        keys.reverse();

        for ym in keys {
            let summary = self.month_summary(&ym)?;
            out.push((ym, summary));
        }
        Ok(out)
    }

    pub fn monthly_totals_for_period(
        &self,
        period: &ReportPeriod,
    ) -> Result<Vec<(String, MonthSummary)>> {
        let mut out = Vec::new();
        for ym in period.month_keys() {
            out.push((ym.clone(), self.month_summary(&ym)?));
        }
        Ok(out)
    }

    pub fn total_balance(&self) -> Result<i64> {
        Ok(self.list_accounts()?.iter().map(|a| a.balance).sum())
    }

    pub fn export_transactions_csv(&self, path: &Path) -> Result<usize> {
        self.export_transactions_csv_filtered(path, &TxFilter {
            limit: 100_000,
            ..TxFilter::default()
        })
    }

    pub fn export_transactions_csv_filtered(
        &self,
        path: &Path,
        filter: &TxFilter,
    ) -> Result<usize> {
        let mut filter = filter.clone();
        if filter.limit < 100_000 {
            filter.limit = 100_000;
        }
        let txs = self.list_transactions_filtered(&filter)?;
        let mut wtr = csv::Writer::from_path(path)?;
        wtr.write_record([
            "id",
            "date",
            "kind",
            "account",
            "category",
            "to_account",
            "amount_idr",
            "note",
            "year_month",
        ])?;
        for t in &txs {
            wtr.write_record(&[
                t.id.to_string(),
                t.date.to_string(),
                t.kind.as_str().to_string(),
                t.account_name.clone(),
                t.category_name.clone(),
                t.to_account_name.clone().unwrap_or_default(),
                t.amount.to_string(),
                t.note.clone(),
                crate::util::year_month_of(t.date),
            ])?;
        }
        wtr.flush()?;
        Ok(txs.len())
    }

    /// Copy the on-disk database to `dest` (no-op for in-memory DBs).
    pub fn backup_to(&self, dest: &Path) -> Result<()> {
        let Some(src) = &self.path else {
            anyhow::bail!("In-memory database cannot be backed up to a file");
        };
        // Checkpoint WAL if present, then copy.
        let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(FULL);");
        std::fs::copy(src, dest)
            .with_context(|| format!("Failed to copy DB to {}", dest.display()))?;
        self.audit("backup", "database", None, &dest.display().to_string());
        Ok(())
    }

    pub fn path_display(&self) -> String {
        self.path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| ":memory:".into())
    }
}

fn map_transaction(row: &rusqlite::Row<'_>) -> rusqlite::Result<Transaction> {
    let date_str: String = row.get(6)?;
    Ok(Transaction {
        id: row.get(0)?,
        account_id: row.get(1)?,
        category_id: row.get(2)?,
        amount: row.get(3)?,
        kind: TxKind::parse(&row.get::<_, String>(4)?),
        to_account_id: row.get(5)?,
        date: NaiveDate::parse_from_str(&date_str, "%Y-%m-%d").unwrap_or_else(|_| {
            Local::now().date_naive()
        }),
        note: row.get(7)?,
        account_name: row.get(8)?,
        category_name: row.get(9)?,
        to_account_name: row.get(10)?,
    })
}

fn db_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("com", "FinanceManager", "FinanceManager")
        .context("Could not resolve application data directory")?;
    Ok(dirs.data_dir().join("finance.db"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn setup() -> Database {
        Database::open_memory().expect("memory db")
    }

    fn cash_and_food(db: &Database) -> (i64, i64) {
        let accounts = db.list_accounts().unwrap();
        let cash = accounts.iter().find(|a| a.name == "Cash").unwrap().id;
        let food = db
            .list_categories()
            .unwrap()
            .into_iter()
            .find(|c| c.name == "Food")
            .unwrap()
            .id;
        (cash, food)
    }

    #[test]
    fn seeds_defaults_and_schema_version() {
        let db = setup();
        assert!(db.schema_version().unwrap() >= 3);
        assert!(!db.list_accounts().unwrap().is_empty());
        assert!(db.list_categories().unwrap().len() >= 10);
    }

    #[test]
    fn add_and_filter_transactions() {
        let db = setup();
        let (cash, food) = cash_and_food(&db);
        let d = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        db.add_transaction(cash, food, 25_000, TxKind::Expense, None, d, "lunch")
            .unwrap();
        db.add_transaction(
            cash,
            food,
            80_000,
            TxKind::Expense,
            None,
            NaiveDate::from_ymd_opt(2026, 4, 1).unwrap(),
            "dinner",
        )
        .unwrap();

        let filtered = db
            .list_transactions_filtered(&TxFilter {
                date_from: Some(NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()),
                date_to: Some(NaiveDate::from_ymd_opt(2026, 3, 31).unwrap()),
                note_query: "lunch".into(),
                limit: 100,
                ..TxFilter::default()
            })
            .unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].amount, 25_000);
    }

    #[test]
    fn update_transaction_changes_amount_and_balance() {
        let db = setup();
        let (cash, food) = cash_and_food(&db);
        let d = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        let id = db
            .add_transaction(cash, food, 10_000, TxKind::Expense, None, d, "a")
            .unwrap();
        let before = db.get_account(cash).unwrap().unwrap().balance;
        db.update_transaction(id, cash, food, 40_000, TxKind::Expense, None, d, "b")
            .unwrap();
        let after = db.get_account(cash).unwrap().unwrap().balance;
        assert_eq!(before - after, 30_000);
        let tx = db.get_transaction(id).unwrap().unwrap();
        assert_eq!(tx.note, "b");
        assert_eq!(tx.amount, 40_000);
    }

    #[test]
    fn transfer_moves_between_accounts() {
        let db = setup();
        let cash = db.list_accounts().unwrap()[0].id;
        let bank = db
            .add_account("Bank A", AccountType::Bank, 0, "")
            .unwrap();
        let transfer_cat = db.find_category_by_name("Transfer").unwrap().unwrap().id;
        let d = NaiveDate::from_ymd_opt(2026, 2, 1).unwrap();
        db.add_transaction(
            cash,
            transfer_cat,
            50_000,
            TxKind::Transfer,
            Some(bank),
            d,
            "move",
        )
        .unwrap();
        let cash_bal = db.get_account(cash).unwrap().unwrap().balance;
        let bank_bal = db.get_account(bank).unwrap().unwrap().balance;
        assert_eq!(cash_bal, -50_000);
        assert_eq!(bank_bal, 50_000);
    }

    #[test]
    fn period_summary_and_category_breakdown() {
        let db = setup();
        let (cash, food) = cash_and_food(&db);
        let salary = db.find_category_by_name("Salary").unwrap().unwrap().id;
        db.add_transaction(
            cash,
            salary,
            1_000_000,
            TxKind::Income,
            None,
            NaiveDate::from_ymd_opt(2026, 5, 1).unwrap(),
            "pay",
        )
        .unwrap();
        db.add_transaction(
            cash,
            food,
            100_000,
            TxKind::Expense,
            None,
            NaiveDate::from_ymd_opt(2026, 5, 2).unwrap(),
            "food",
        )
        .unwrap();
        let period = ReportPeriod::from_year_month("2026-05").unwrap();
        let summary = db.period_summary(&period).unwrap();
        assert_eq!(summary.income, 1_000_000);
        assert_eq!(summary.expense, 100_000);
        let by = db.expense_by_category_period(&period).unwrap();
        assert_eq!(by[0].name, "Food");
    }

    #[test]
    fn budget_tracks_spend() {
        let db = setup();
        let (cash, food) = cash_and_food(&db);
        db.upsert_budget(food, "2026-06", 200_000).unwrap();
        db.add_transaction(
            cash,
            food,
            50_000,
            TxKind::Expense,
            None,
            NaiveDate::from_ymd_opt(2026, 6, 3).unwrap(),
            "",
        )
        .unwrap();
        let budgets = db.list_budgets("2026-06").unwrap();
        assert_eq!(budgets.len(), 1);
        assert_eq!(budgets[0].spent, 50_000);
        assert!(!budgets[0].is_over());
    }

    #[test]
    fn recurring_processes_due() {
        let db = setup();
        let (cash, food) = cash_and_food(&db);
        let past = Local::now().date_naive() - chrono::Duration::days(3);
        db.add_recurring(
            cash,
            food,
            12_000,
            TxKind::Expense,
            Frequency::Daily,
            past,
            "coffee",
        )
        .unwrap();
        let n = db.process_due_recurring().unwrap();
        assert!(n >= 3);
        assert!(!db.list_transactions(50).unwrap().is_empty());
    }

    #[test]
    fn csv_export_filtered_writes_rows() {
        let db = setup();
        let (cash, food) = cash_and_food(&db);
        db.add_transaction(
            cash,
            food,
            9_000,
            TxKind::Expense,
            None,
            NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
            "x",
        )
        .unwrap();
        let dir = std::env::temp_dir();
        let path = dir.join(format!("fm-test-{}.csv", std::process::id()));
        let n = db
            .export_transactions_csv_filtered(
                &path,
                &TxFilter {
                    limit: 1000,
                    ..TxFilter::default()
                },
            )
            .unwrap();
        assert_eq!(n, 1);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("amount_idr"));
        assert!(text.contains("9000"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn audit_log_records_creates() {
        let db = setup();
        let (cash, food) = cash_and_food(&db);
        db.add_transaction(
            cash,
            food,
            1_000,
            TxKind::Expense,
            None,
            NaiveDate::from_ymd_opt(2026, 8, 1).unwrap(),
            "",
        )
        .unwrap();
        let audit = db.list_audit(20).unwrap();
        assert!(audit.iter().any(|a| a.entity == "transaction"));
    }
}
