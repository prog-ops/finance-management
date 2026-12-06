// Mine — CSV/PDF export with date-range and multi-page support

use anyhow::{Context, Result};
use printpdf::*;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use crate::db::Database;
use crate::filter::{ReportPeriod, TxFilter};
use crate::models::MonthSummary;
use crate::util::{current_year_month, format_idr};

const PAGE_WIDTH: f32 = 210.0;
const PAGE_HEIGHT: f32 = 297.0;
const MARGIN_LEFT: f32 = 20.0;
const MARGIN_RIGHT: f32 = 20.0;
const MARGIN_TOP: f32 = 280.0;
const MARGIN_BOTTOM: f32 = 18.0;
const LINE_GAP: f32 = 5.5;

/// Backward-compatible monthly PDF for the current calendar month.
pub fn export_monthly_pdf(db: &Database, path: &Path) -> Result<()> {
    let period = ReportPeriod::from_year_month(&current_year_month())
        .map_err(|e| anyhow::anyhow!(e.to_string()))?;
    export_period_pdf(db, path, &period)
}

/// PDF report for an arbitrary inclusive date range (multi-page when needed).
pub fn export_period_pdf(db: &Database, path: &Path, period: &ReportPeriod) -> Result<()> {
    let summary = db.period_summary(period)?;
    let expenses = db.expense_by_category_period(period)?;
    let income = db.income_by_category_period(period)?;
    let accounts = db.list_accounts()?;
    let total = db.total_balance()?;
    let monthly = db.monthly_totals_for_period(period)?;
    let txs = db.list_transactions_filtered(&period.as_tx_filter())?;

    let (doc, page1, layer1) =
        PdfDocument::new("Finance Manager Report", Mm(PAGE_WIDTH), Mm(PAGE_HEIGHT), "Layer 1");
    let font = doc.add_builtin_font(BuiltinFont::Helvetica)?;
    let font_bold = doc.add_builtin_font(BuiltinFont::HelveticaBold)?;
    let mut w = PdfWriter::new(&doc, &font, &font_bold, (page1, layer1));

    w.title_block(period);

    w.heading("Summary");
    w.line(&format!("Total Balance: {}", format_idr(total)));
    w.line(&format!("Income:        {}", format_idr(summary.income)));
    w.line(&format!("Expense:       {}", format_idr(summary.expense)));
    w.line(&format!("Net:           {}", format_idr(summary.net())));
    w.line(&format!("Transactions:  {}", txs.len()));
    w.gap();

    w.heading("Accounts");
    for a in &accounts {
        w.line(&format!(
            "{} ({}) — {}",
            a.name,
            a.account_type.as_str(),
            format_idr(a.balance)
        ));
    }
    w.gap();

    w.heading("Income by Category");
    if income.is_empty() {
        w.line("(none)");
    } else {
        for c in &income {
            w.line(&format!("{} — {}", c.name, format_idr(c.amount)));
        }
    }
    w.gap();

    w.heading("Expenses by Category");
    if expenses.is_empty() {
        w.line("(none)");
    } else {
        for c in &expenses {
            w.line(&format!("{} — {}", c.name, format_idr(c.amount)));
        }
    }
    w.gap();

    if !monthly.is_empty() {
        w.heading("Monthly Breakdown");
        for (ym, s) in &monthly {
            w.line(&format_month_line(ym, s));
        }
        w.gap();
    }

    w.heading("Transaction Ledger");
    if txs.is_empty() {
        w.line("(No transactions in this period)");
    } else {
        for t in &txs {
            let dest = t
                .to_account_name
                .as_deref()
                .map(|n| format!(" -> {n}"))
                .unwrap_or_default();
            let note = if t.note.is_empty() {
                String::new()
            } else {
                format!(" | {}", sanitize_pdf_text(&t.note, 40))
            };
            w.line(&format!(
                "{} | {} | {}{} | {} | {}{}",
                t.date,
                t.kind.as_str(),
                sanitize_pdf_text(&t.account_name, 16),
                dest,
                sanitize_pdf_text(&t.category_name, 14),
                format_idr(t.amount),
                note
            ));
        }
    }

    w.finish_page_numbers();

    doc.save(&mut BufWriter::new(
        File::create(path).with_context(|| format!("Cannot create {}", path.display()))?,
    ))?;
    Ok(())
}

struct PdfWriter<'a> {
    doc: &'a PdfDocumentReference,
    font: &'a IndirectFontRef,
    font_bold: &'a IndirectFontRef,
    pages: Vec<(PdfPageIndex, PdfLayerIndex)>,
    page_idx: usize,
    y: f32,
}

impl<'a> PdfWriter<'a> {
    fn new(
        doc: &'a PdfDocumentReference,
        font: &'a IndirectFontRef,
        font_bold: &'a IndirectFontRef,
        first: (PdfPageIndex, PdfLayerIndex),
    ) -> Self {
        Self {
            doc,
            font,
            font_bold,
            pages: vec![first],
            page_idx: 0,
            y: MARGIN_TOP,
        }
    }

    fn ensure(&mut self, needed: f32) {
        if self.y - needed < MARGIN_BOTTOM {
            let (p, l) = self
                .doc
                .add_page(Mm(PAGE_WIDTH), Mm(PAGE_HEIGHT), "Layer 1");
            self.pages.push((p, l));
            self.page_idx += 1;
            self.y = MARGIN_TOP;
        }
    }

    fn layer(&self) -> PdfLayerReference {
        let (p, l) = self.pages[self.page_idx];
        self.doc.get_page(p).get_layer(l)
    }

    fn heading(&mut self, title: &str) {
        self.ensure(14.0);
        self.layer()
            .use_text(title, 13.0, Mm(MARGIN_LEFT), Mm(self.y), self.font_bold);
        self.y -= 8.0;
    }

    fn line(&mut self, text: &str) {
        self.ensure(LINE_GAP + 1.0);
        let clipped = sanitize_pdf_text(text, 110);
        self.layer()
            .use_text(clipped, 9.5, Mm(MARGIN_LEFT + 5.0), Mm(self.y), self.font);
        self.y -= LINE_GAP;
    }

    fn gap(&mut self) {
        self.y -= 4.0;
    }

    fn title_block(&mut self, period: &ReportPeriod) {
        self.layer().use_text(
            "Personal Finance Report",
            18.0,
            Mm(MARGIN_LEFT),
            Mm(self.y),
            self.font_bold,
        );
        self.y -= 9.0;
        self.layer().use_text(
            format!(
                "Period: {}  |  Currency: IDR  |  Generated by Finance Manager",
                period.label()
            ),
            10.0,
            Mm(MARGIN_LEFT),
            Mm(self.y),
            self.font,
        );
        self.y -= 12.0;
    }

    fn finish_page_numbers(self) {
        let total = self.pages.len();
        for (i, (page, layer_id)) in self.pages.iter().enumerate() {
            let layer = self.doc.get_page(*page).get_layer(*layer_id);
            layer.use_text(
                format!("Page {} / {}", i + 1, total),
                9.0,
                Mm(PAGE_WIDTH - MARGIN_RIGHT - 30.0),
                Mm(10.0),
                self.font,
            );
        }
    }
}

fn format_month_line(ym: &str, s: &MonthSummary) -> String {
    format!(
        "{}  income {}  expense {}  net {}",
        ym,
        format_idr(s.income),
        format_idr(s.expense),
        format_idr(s.net())
    )
}

fn sanitize_pdf_text(input: &str, max_chars: usize) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    crate::util::truncate_chars(&cleaned, max_chars)
}

/// Export CSV using an explicit filter (date/kind/account/category/note).
pub fn export_csv_filtered(db: &Database, path: &Path, filter: &TxFilter) -> Result<usize> {
    db.export_transactions_csv_filtered(path, filter)
}

/// Build a default export filter from a report period.
pub fn filter_for_period(period: &ReportPeriod) -> TxFilter {
    period.as_tx_filter()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AccountType, TxKind};
    use chrono::NaiveDate;

    #[test]
    fn sanitize_strips_controls_and_truncates() {
        let s = sanitize_pdf_text("hello\nworld\u{0000}!!", 8);
        assert!(!s.contains('\n'));
        assert!(s.chars().count() <= 8);
    }

    #[test]
    fn pdf_export_creates_file() {
        let db = Database::open_memory().unwrap();
        let cash = db.list_accounts().unwrap()[0].id;
        let food = db.find_category_by_name("Food").unwrap().unwrap().id;
        db.add_transaction(
            cash,
            food,
            12_000,
            TxKind::Expense,
            None,
            NaiveDate::from_ymd_opt(2026, 1, 4).unwrap(),
            "pdf-test",
        )
        .unwrap();
        let _bank = db
            .add_account("Bank PDF", AccountType::Bank, 0, "")
            .unwrap();
        for i in 0..60 {
            db.add_transaction(
                cash,
                food,
                1000 + i,
                TxKind::Expense,
                None,
                NaiveDate::from_ymd_opt(2026, 1, 5).unwrap(),
                &format!("row-{i}"),
            )
            .unwrap();
        }
        let period = ReportPeriod::from_year_month("2026-01").unwrap();
        let path = std::env::temp_dir().join(format!("fm-pdf-{}.pdf", std::process::id()));
        export_period_pdf(&db, &path, &period).unwrap();
        let meta = std::fs::metadata(&path).unwrap();
        assert!(meta.len() > 500);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn monthly_wrapper_works() {
        let db = Database::open_memory().unwrap();
        let path = std::env::temp_dir().join(format!("fm-pdf-m-{}.pdf", std::process::id()));
        export_monthly_pdf(&db, &path).unwrap();
        assert!(path.exists());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn filter_for_period_sets_bounds() {
        let period = ReportPeriod::from_year_month("2026-02").unwrap();
        let f = filter_for_period(&period);
        assert_eq!(f.date_from, Some(period.from));
        assert_eq!(f.date_to, Some(period.to));
    }
}
