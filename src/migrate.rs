// Mine — Versioned SQLite schema migrations

use anyhow::{bail, Context, Result};
use chrono::Local;
use rusqlite::{params, Connection};

/// Current schema version applied by this build.
pub const SCHEMA_VERSION: i32 = 3;

/// Apply all pending migrations. Safe to call on every open.
pub fn run(conn: &Connection) -> Result<()> {
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    ensure_migrations_table(conn)?;
    let mut current = current_version(conn)?;

    if current == 0 {
        // Fresh or legacy DB without version tracking.
        if has_legacy_schema(conn)? {
            // Existing production DB created before versioning.
            apply_v1_baseline_markers(conn)?;
            current = 1;
            set_version(conn, 1)?;
        } else {
            apply_v1(conn)?;
            set_version(conn, 1)?;
            current = 1;
        }
    }

    if current < 2 {
        apply_v2(conn)?;
        set_version(conn, 2)?;
        current = 2;
    }

    if current < 3 {
        apply_v3(conn)?;
        set_version(conn, 3)?;
        current = 3;
    }

    if current > SCHEMA_VERSION {
        bail!(
            "Database schema version {current} is newer than this app ({SCHEMA_VERSION})"
        );
    }

    Ok(())
}

fn ensure_migrations_table(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL,
            notes TEXT NOT NULL DEFAULT ''
        );
        "#,
    )?;
    Ok(())
}

fn current_version(conn: &Connection) -> Result<i32> {
    let version: Option<i32> = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .optional_compat()?;
    Ok(version.unwrap_or(0))
}

fn set_version(conn: &Connection, version: i32) -> Result<()> {
    let now = Local::now().to_rfc3339();
    conn.execute(
        "INSERT OR REPLACE INTO schema_migrations (version, applied_at, notes)
         VALUES (?1, ?2, ?3)",
        params![
            version,
            now,
            format!("Applied schema v{version}")
        ],
    )?;
    Ok(())
}

fn has_legacy_schema(conn: &Connection) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='accounts'",
        [],
        |r| r.get(0),
    )?;
    Ok(count > 0)
}

fn apply_v1_baseline_markers(conn: &Connection) -> Result<()> {
    // Ensure indexes exist on legacy databases.
    conn.execute_batch(
        r#"
        CREATE INDEX IF NOT EXISTS idx_tx_date ON transactions(date);
        CREATE INDEX IF NOT EXISTS idx_tx_account ON transactions(account_id);
        CREATE INDEX IF NOT EXISTS idx_tx_category ON transactions(category_id);
        "#,
    )?;
    Ok(())
}

/// v1 — core finance tables.
fn apply_v1(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            account_type TEXT NOT NULL,
            opening_balance INTEGER NOT NULL DEFAULT 0,
            notes TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            kind TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS transactions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id INTEGER NOT NULL,
            category_id INTEGER NOT NULL,
            amount INTEGER NOT NULL CHECK(amount >= 0),
            kind TEXT NOT NULL,
            to_account_id INTEGER,
            date TEXT NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            FOREIGN KEY(account_id) REFERENCES accounts(id) ON DELETE CASCADE,
            FOREIGN KEY(category_id) REFERENCES categories(id) ON DELETE RESTRICT,
            FOREIGN KEY(to_account_id) REFERENCES accounts(id) ON DELETE SET NULL
        );

        CREATE TABLE IF NOT EXISTS budgets (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            category_id INTEGER NOT NULL,
            year_month TEXT NOT NULL,
            limit_amount INTEGER NOT NULL CHECK(limit_amount >= 0),
            UNIQUE(category_id, year_month),
            FOREIGN KEY(category_id) REFERENCES categories(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS recurring (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id INTEGER NOT NULL,
            category_id INTEGER NOT NULL,
            amount INTEGER NOT NULL CHECK(amount >= 0),
            kind TEXT NOT NULL,
            frequency TEXT NOT NULL,
            next_date TEXT NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            active INTEGER NOT NULL DEFAULT 1,
            FOREIGN KEY(account_id) REFERENCES accounts(id) ON DELETE CASCADE,
            FOREIGN KEY(category_id) REFERENCES categories(id) ON DELETE RESTRICT
        );

        CREATE INDEX IF NOT EXISTS idx_tx_date ON transactions(date);
        CREATE INDEX IF NOT EXISTS idx_tx_account ON transactions(account_id);
        CREATE INDEX IF NOT EXISTS idx_tx_category ON transactions(category_id);
        "#,
    )
    .context("Failed applying schema v1")?;
    Ok(())
}

/// v2 — updated_at + note search index support.
fn apply_v2(conn: &Connection) -> Result<()> {
    if !column_exists(conn, "transactions", "updated_at")? {
        conn.execute(
            "ALTER TABLE transactions ADD COLUMN updated_at TEXT NOT NULL DEFAULT ''",
            [],
        )?;
        let now = Local::now().to_rfc3339();
        conn.execute(
            "UPDATE transactions SET updated_at = created_at WHERE updated_at = '' OR updated_at IS NULL",
            [],
        )?;
        // Touch so legacy rows have a stamp even if created_at was odd.
        let _ = now;
    }

    conn.execute_batch(
        r#"
        CREATE INDEX IF NOT EXISTS idx_tx_kind ON transactions(kind);
        CREATE INDEX IF NOT EXISTS idx_tx_note ON transactions(note);
        CREATE INDEX IF NOT EXISTS idx_budget_month ON budgets(year_month);
        "#,
    )?;
    Ok(())
}

/// v3 — lightweight audit log for destructive actions (local only).
fn apply_v3(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS audit_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            at TEXT NOT NULL,
            action TEXT NOT NULL,
            entity TEXT NOT NULL,
            entity_id INTEGER,
            detail TEXT NOT NULL DEFAULT ''
        );

        CREATE INDEX IF NOT EXISTS idx_audit_at ON audit_log(at);
        CREATE INDEX IF NOT EXISTS idx_recurring_next ON recurring(next_date);
        "#,
    )
    .context("Failed applying schema v3")?;
    Ok(())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let rows = stmt.query_map([], |row| {
        let name: String = row.get(1)?;
        Ok(name)
    })?;
    for name in rows {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Small adapter: rusqlite OptionalExtension without importing in every call site.
trait OptionalCompat<T> {
    fn optional_compat(self) -> Result<Option<T>>;
}

impl<T> OptionalCompat<T> for std::result::Result<T, rusqlite::Error> {
    fn optional_compat(self) -> Result<Option<T>> {
        match self {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

/// Describe migrations for diagnostics / about screen.
pub fn migration_history(conn: &Connection) -> Result<Vec<(i32, String, String)>> {
    ensure_migrations_table(conn)?;
    let mut stmt = conn.prepare(
        "SELECT version, applied_at, notes FROM schema_migrations ORDER BY version",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn schema_version(conn: &Connection) -> Result<i32> {
    ensure_migrations_table(conn)?;
    current_version(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        Connection::open_in_memory().unwrap()
    }

    #[test]
    fn migrate_fresh_reaches_current() {
        let conn = mem();
        run(&conn).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
        let history = migration_history(&conn).unwrap();
        assert!(history.len() >= 3);
    }

    #[test]
    fn migrate_is_idempotent() {
        let conn = mem();
        run(&conn).unwrap();
        run(&conn).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn legacy_db_gets_versioned() {
        let conn = mem();
        // Simulate pre-migration schema
        conn.execute_batch(
            r#"
            CREATE TABLE accounts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                account_type TEXT NOT NULL,
                opening_balance INTEGER NOT NULL DEFAULT 0,
                notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );
            CREATE TABLE categories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                kind TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE transactions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                account_id INTEGER NOT NULL,
                category_id INTEGER NOT NULL,
                amount INTEGER NOT NULL,
                kind TEXT NOT NULL,
                to_account_id INTEGER,
                date TEXT NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );
            CREATE TABLE budgets (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                category_id INTEGER NOT NULL,
                year_month TEXT NOT NULL,
                limit_amount INTEGER NOT NULL,
                UNIQUE(category_id, year_month)
            );
            CREATE TABLE recurring (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                account_id INTEGER NOT NULL,
                category_id INTEGER NOT NULL,
                amount INTEGER NOT NULL,
                kind TEXT NOT NULL,
                frequency TEXT NOT NULL,
                next_date TEXT NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                active INTEGER NOT NULL DEFAULT 1
            );
            "#,
        )
        .unwrap();
        run(&conn).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
        assert!(column_exists(&conn, "transactions", "updated_at").unwrap());
        let audit: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='audit_log'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(audit, 1);
    }
}
