# Finance Manager

Personal finance desktop app built with **Rust** + **iced**, styled like classic **Windows XP**, using **Tahoma**.

Runs on **Windows** and **macOS**. All UI text is in English. Default currency is **IDR**.

## Features

- Income, expense, and transfer tracking (add / edit / delete)
- Transaction search and filters (date range, kind, account, category, note)
- Multiple accounts (Cash, Bank, E-Wallet, Investment, Other)
- Categories
- Monthly budgets with overspend warnings
- Recurring transactions (daily / weekly / monthly / yearly)
- Dashboard + bar charts
- Custom report period (income/expense by category)
- CSV export (all or filtered) and multi-page PDF period reports
- Database backup + versioned SQLite migrations
- Local SQLite database (no cloud)

## Requirements

- Rust 1.88+ (edition 2024)
- On macOS: install Tahoma if you want the authentic XP look (otherwise the system falls back to a similar sans-serif)

## Run

```bash
cargo run --release
```

## Data location

SQLite file is stored in the OS app data directory for `FinanceManager` (via the `directories` crate).
