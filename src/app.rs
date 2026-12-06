// Mine — Application state, update, and Windows XP views

use chrono::Local;
use iced::widget::{
    button, column, container, pick_list, row, scrollable, text, text_input, Space,
};
use iced::{Alignment, Element, Fill, Task};

use finance_manager::chart::BarChart;
use finance_manager::db::Database;
use finance_manager::export;
use finance_manager::filter::{period_status_line, KindFilter, ReportPeriod, TxFilter};
use finance_manager::models::*;
use finance_manager::theme::{
    face_container, inset_panel, label_text, section_header, title_bar, title_text, white_panel,
    xp_button, xp_input, xp_tab, XP_DANGER, XP_SUCCESS, XP_TEXT,
};
use finance_manager::util::{current_year_month, format_idr, today_iso};
use finance_manager::validation::{
    validate_account, validate_budget, validate_category, validate_recurring, validate_transaction,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Transactions,
    Accounts,
    Categories,
    Budgets,
    Recurring,
    Reports,
    Export,
}

impl Tab {
    const ALL: [Tab; 8] = [
        Self::Dashboard,
        Self::Transactions,
        Self::Accounts,
        Self::Categories,
        Self::Budgets,
        Self::Recurring,
        Self::Reports,
        Self::Export,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Transactions => "Transactions",
            Self::Accounts => "Accounts",
            Self::Categories => "Categories",
            Self::Budgets => "Budgets",
            Self::Recurring => "Recurring",
            Self::Reports => "Reports",
            Self::Export => "Export",
        }
    }
}

pub struct App {
    db: Database,
    tab: Tab,
    status: String,

    accounts: Vec<Account>,
    categories: Vec<Category>,
    transactions: Vec<Transaction>,
    budgets: Vec<Budget>,
    recurring: Vec<Recurring>,
    summary: MonthSummary,
    by_category: Vec<CategorySpend>,
    income_by_category: Vec<CategorySpend>,
    monthly: Vec<(String, MonthSummary)>,
    total_balance: i64,

    // transaction form
    tx_amount: String,
    tx_note: String,
    tx_date: String,
    tx_kind: TxKind,
    tx_account: Option<Account>,
    tx_category: Option<Category>,
    tx_to_account: Option<Account>,
    editing_tx: Option<i64>,

    // transaction filters
    filter_from: String,
    filter_to: String,
    filter_note: String,
    filter_kind: KindFilter,
    filter_account: Option<AccountFilterOption>,
    filter_category: Option<CategoryFilterOption>,
    active_filter: TxFilter,

    // accounts / categories / budgets / recurring forms
    acc_name: String,
    acc_notes: String,
    acc_opening: String,
    acc_type: AccountType,
    editing_account: Option<i64>,

    cat_name: String,
    cat_kind: CategoryKind,
    editing_category: Option<i64>,

    budget_amount: String,
    budget_category: Option<Category>,
    budget_month: String,

    rec_amount: String,
    rec_note: String,
    rec_date: String,
    rec_kind: TxKind,
    rec_freq: Frequency,
    rec_account: Option<Account>,
    rec_category: Option<Category>,

    // reports / export period
    report_from: String,
    report_to: String,
    report_period: ReportPeriod,
    export_from: String,
    export_to: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    SwitchTab(Tab),
    Refresh,

    // transactions
    TxAmountChanged(String),
    TxNoteChanged(String),
    TxDateChanged(String),
    TxKindSelected(TxKind),
    TxAccountSelected(Account),
    TxCategorySelected(Category),
    TxToAccountSelected(Account),
    SaveTransaction,
    EditTransaction(i64),
    CancelEditTransaction,
    DeleteTransaction(i64),

    // filters
    FilterFromChanged(String),
    FilterToChanged(String),
    FilterNoteChanged(String),
    FilterKindSelected(KindFilter),
    FilterAccountSelected(AccountFilterOption),
    FilterCategorySelected(CategoryFilterOption),
    ApplyFilter,
    ClearFilter,

    // accounts
    AccNameChanged(String),
    AccNotesChanged(String),
    AccOpeningChanged(String),
    AccTypeSelected(AccountType),
    SaveAccount,
    EditAccount(i64),
    DeleteAccount(i64),
    CancelEditAccount,

    // categories
    CatNameChanged(String),
    CatKindSelected(CategoryKind),
    SaveCategory,
    EditCategory(i64),
    DeleteCategory(i64),
    CancelEditCategory,

    // budgets
    BudgetAmountChanged(String),
    BudgetCategorySelected(Category),
    BudgetMonthChanged(String),
    SaveBudget,
    DeleteBudget(i64),

    // recurring
    RecAmountChanged(String),
    RecNoteChanged(String),
    RecDateChanged(String),
    RecKindSelected(TxKind),
    RecFreqSelected(Frequency),
    RecAccountSelected(Account),
    RecCategorySelected(Category),
    AddRecurring,
    ToggleRecurring(i64, bool),
    DeleteRecurring(i64),
    ProcessRecurring,

    // reports
    ReportFromChanged(String),
    ReportToChanged(String),
    ApplyReportPeriod,
    ResetReportPeriod,

    // export
    ExportFromChanged(String),
    ExportToChanged(String),
    ExportCsv,
    ExportPdf,
    ExportCsvFiltered,
    ExportPdfPeriod,
    BackupDatabase,
}

impl App {
    pub fn new() -> (Self, Task<Message>) {
        let db = Database::open_default().expect("Failed to open database");
        let period = ReportPeriod::current_month();
        let mut app = Self {
            db,
            tab: Tab::Dashboard,
            status: String::new(),
            accounts: vec![],
            categories: vec![],
            transactions: vec![],
            budgets: vec![],
            recurring: vec![],
            summary: MonthSummary::default(),
            by_category: vec![],
            income_by_category: vec![],
            monthly: vec![],
            total_balance: 0,
            tx_amount: String::new(),
            tx_note: String::new(),
            tx_date: today_iso(),
            tx_kind: TxKind::Expense,
            tx_account: None,
            tx_category: None,
            tx_to_account: None,
            editing_tx: None,
            filter_from: String::new(),
            filter_to: String::new(),
            filter_note: String::new(),
            filter_kind: KindFilter::All,
            filter_account: None,
            filter_category: None,
            active_filter: TxFilter::new(),
            acc_name: String::new(),
            acc_notes: String::new(),
            acc_opening: "0".into(),
            acc_type: AccountType::Cash,
            editing_account: None,
            cat_name: String::new(),
            cat_kind: CategoryKind::Expense,
            editing_category: None,
            budget_amount: String::new(),
            budget_category: None,
            budget_month: current_year_month(),
            rec_amount: String::new(),
            rec_note: String::new(),
            rec_date: today_iso(),
            rec_kind: TxKind::Expense,
            rec_freq: Frequency::Monthly,
            rec_account: None,
            rec_category: None,
            report_from: period.from.to_string(),
            report_to: period.to.to_string(),
            report_period: period.clone(),
            export_from: period.from.to_string(),
            export_to: period.to.to_string(),
        };

        match app.db.process_due_recurring() {
            Ok(n) if n > 0 => {
                app.status = format!("Applied {n} due recurring transaction(s).");
            }
            Ok(_) => {}
            Err(e) => app.status = format!("Recurring error: {e}"),
        }
        app.reload();
        (app, Task::none())
    }

    fn account_filter_options(&self) -> Vec<AccountFilterOption> {
        let mut opts = vec![AccountFilterOption {
            id: None,
            label: "All accounts".into(),
        }];
        for a in &self.accounts {
            opts.push(AccountFilterOption {
                id: Some(a.id),
                label: a.name.clone(),
            });
        }
        opts
    }

    fn category_filter_options(&self) -> Vec<CategoryFilterOption> {
        let mut opts = vec![CategoryFilterOption {
            id: None,
            label: "All categories".into(),
        }];
        for c in &self.categories {
            opts.push(CategoryFilterOption {
                id: Some(c.id),
                label: format!("{} [{}]", c.name, c.kind),
            });
        }
        opts
    }

    fn reload(&mut self) {
        self.accounts = self.db.list_accounts().unwrap_or_default();
        self.categories = self.db.list_categories().unwrap_or_default();
        self.active_filter.limit = 500;
        self.transactions = self
            .db
            .list_transactions_filtered(&self.active_filter)
            .unwrap_or_default();
        self.budgets = self.db.list_budgets(&self.budget_month).unwrap_or_default();
        self.recurring = self.db.list_recurring().unwrap_or_default();
        self.summary = self
            .db
            .period_summary(&self.report_period)
            .unwrap_or_default();
        self.by_category = self
            .db
            .expense_by_category_period(&self.report_period)
            .unwrap_or_default();
        self.income_by_category = self
            .db
            .income_by_category_period(&self.report_period)
            .unwrap_or_default();
        self.monthly = self
            .db
            .monthly_totals_for_period(&self.report_period)
            .unwrap_or_else(|_| self.db.monthly_totals(6).unwrap_or_default());
        if self.monthly.is_empty() {
            self.monthly = self.db.monthly_totals(6).unwrap_or_default();
        }
        self.total_balance = self.db.total_balance().unwrap_or(0);

        if self.tx_account.is_none() {
            self.tx_account = self.accounts.first().cloned();
        }
        if self.tx_category.is_none() {
            self.tx_category = self
                .categories
                .iter()
                .find(|c| c.kind == CategoryKind::Expense)
                .cloned();
        }
        if self.budget_category.is_none() {
            self.budget_category = self
                .categories
                .iter()
                .find(|c| c.kind == CategoryKind::Expense)
                .cloned();
        }
        if self.rec_account.is_none() {
            self.rec_account = self.accounts.first().cloned();
        }
        if self.rec_category.is_none() {
            self.rec_category = self
                .categories
                .iter()
                .find(|c| c.kind == CategoryKind::Expense)
                .cloned();
        }
        if self.filter_account.is_none() {
            self.filter_account = self.account_filter_options().first().cloned();
        }
        if self.filter_category.is_none() {
            self.filter_category = self.category_filter_options().first().cloned();
        }
    }

    fn clear_tx_form(&mut self) {
        self.tx_amount.clear();
        self.tx_note.clear();
        self.tx_date = today_iso();
        self.editing_tx = None;
    }

    fn transfer_category_id(&self) -> Option<i64> {
        self.categories
            .iter()
            .find(|c| c.name == "Transfer")
            .map(|c| c.id)
            .or_else(|| self.categories.first().map(|c| c.id))
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SwitchTab(tab) => {
                self.tab = tab;
                self.reload();
            }
            Message::Refresh => self.reload(),

            Message::TxAmountChanged(v) => self.tx_amount = v,
            Message::TxNoteChanged(v) => self.tx_note = v,
            Message::TxDateChanged(v) => self.tx_date = v,
            Message::TxKindSelected(k) => {
                self.tx_kind = k;
                if k != TxKind::Transfer {
                    self.tx_category = self
                        .categories
                        .iter()
                        .find(|c| match (k, c.kind) {
                            (TxKind::Income, CategoryKind::Income)
                            | (TxKind::Expense, CategoryKind::Expense) => true,
                            _ => false,
                        })
                        .cloned();
                }
            }
            Message::TxAccountSelected(a) => self.tx_account = Some(a),
            Message::TxCategorySelected(c) => self.tx_category = Some(c),
            Message::TxToAccountSelected(a) => self.tx_to_account = Some(a),
            Message::SaveTransaction => {
                let validated = validate_transaction(
                    &self.tx_amount,
                    &self.tx_date,
                    &self.tx_note,
                    self.tx_kind,
                    self.tx_account.as_ref().map(|a| a.id),
                    self.tx_category.as_ref().map(|c| c.id),
                    self.tx_to_account.as_ref().map(|a| a.id),
                    self.transfer_category_id(),
                );
                let Ok(tx) = validated else {
                    self.status = validated.unwrap_err().user_message();
                    return Task::none();
                };

                let result = if let Some(id) = self.editing_tx {
                    self.db.update_transaction(
                        id,
                        tx.account_id,
                        tx.category_id,
                        tx.amount,
                        tx.kind,
                        tx.to_account_id,
                        tx.date,
                        &tx.note,
                    )
                } else {
                    self.db
                        .add_transaction(
                            tx.account_id,
                            tx.category_id,
                            tx.amount,
                            tx.kind,
                            tx.to_account_id,
                            tx.date,
                            &tx.note,
                        )
                        .map(|_| ())
                };

                match result {
                    Ok(()) => {
                        let msg = if self.editing_tx.is_some() {
                            "Transaction updated."
                        } else {
                            "Transaction saved."
                        };
                        self.clear_tx_form();
                        self.status = msg.into();
                        self.reload();
                    }
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
            Message::EditTransaction(id) => {
                if let Some(t) = self.transactions.iter().find(|t| t.id == id).cloned() {
                    self.editing_tx = Some(id);
                    self.tx_amount = t.amount.to_string();
                    self.tx_note = t.note.clone();
                    self.tx_date = t.date.to_string();
                    self.tx_kind = t.kind;
                    self.tx_account = self.accounts.iter().find(|a| a.id == t.account_id).cloned();
                    self.tx_category = self
                        .categories
                        .iter()
                        .find(|c| c.id == t.category_id)
                        .cloned();
                    self.tx_to_account = t
                        .to_account_id
                        .and_then(|id| self.accounts.iter().find(|a| a.id == id).cloned());
                    self.status = format!("Editing transaction #{id}.");
                }
            }
            Message::CancelEditTransaction => {
                self.clear_tx_form();
                self.status = "Edit cancelled.".into();
            }
            Message::DeleteTransaction(id) => match self.db.delete_transaction(id) {
                Ok(()) => {
                    if self.editing_tx == Some(id) {
                        self.clear_tx_form();
                    }
                    self.status = "Transaction deleted.".into();
                    self.reload();
                }
                Err(e) => self.status = format!("Error: {e}"),
            },

            Message::FilterFromChanged(v) => self.filter_from = v,
            Message::FilterToChanged(v) => self.filter_to = v,
            Message::FilterNoteChanged(v) => self.filter_note = v,
            Message::FilterKindSelected(k) => self.filter_kind = k,
            Message::FilterAccountSelected(a) => self.filter_account = Some(a),
            Message::FilterCategorySelected(c) => self.filter_category = Some(c),
            Message::ApplyFilter => {
                match TxFilter::from_ui(
                    &self.filter_from,
                    &self.filter_to,
                    self.filter_kind.to_tx_kind(),
                    self.filter_account.as_ref().and_then(|a| a.id),
                    self.filter_category.as_ref().and_then(|c| c.id),
                    &self.filter_note,
                    500,
                ) {
                    Ok(f) => {
                        self.active_filter = f;
                        self.reload();
                        self.status = format!("Filter: {}", self.active_filter.summary_label());
                    }
                    Err(e) => self.status = e.user_message(),
                }
            }
            Message::ClearFilter => {
                self.filter_from.clear();
                self.filter_to.clear();
                self.filter_note.clear();
                self.filter_kind = KindFilter::All;
                self.filter_account = self.account_filter_options().first().cloned();
                self.filter_category = self.category_filter_options().first().cloned();
                self.active_filter = TxFilter::new();
                self.reload();
                self.status = "Filters cleared.".into();
            },

            Message::AccNameChanged(v) => self.acc_name = v,
            Message::AccNotesChanged(v) => self.acc_notes = v,
            Message::AccOpeningChanged(v) => self.acc_opening = v,
            Message::AccTypeSelected(t) => self.acc_type = t,
            Message::SaveAccount => {
                let validated =
                    validate_account(&self.acc_name, &self.acc_opening, &self.acc_notes);
                let Ok(acc) = validated else {
                    self.status = validated.unwrap_err().user_message();
                    return Task::none();
                };
                let result = if let Some(id) = self.editing_account {
                    self.db.update_account(
                        id,
                        &acc.name,
                        self.acc_type,
                        acc.opening_balance,
                        &acc.notes,
                    )
                } else {
                    self.db
                        .add_account(
                            &acc.name,
                            self.acc_type,
                            acc.opening_balance,
                            &acc.notes,
                        )
                        .map(|_| ())
                };
                match result {
                    Ok(()) => {
                        self.acc_name.clear();
                        self.acc_notes.clear();
                        self.acc_opening = "0".into();
                        self.editing_account = None;
                        self.status = "Account saved.".into();
                        self.reload();
                    }
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
            Message::EditAccount(id) => {
                if let Some(a) = self.accounts.iter().find(|a| a.id == id) {
                    self.editing_account = Some(id);
                    self.acc_name = a.name.clone();
                    self.acc_notes = a.notes.clone();
                    self.acc_opening = a.opening_balance.to_string();
                    self.acc_type = a.account_type;
                }
            }
            Message::CancelEditAccount => {
                self.editing_account = None;
                self.acc_name.clear();
                self.acc_notes.clear();
                self.acc_opening = "0".into();
            }
            Message::DeleteAccount(id) => match self.db.delete_account(id) {
                Ok(()) => {
                    self.status = "Account deleted.".into();
                    self.reload();
                }
                Err(e) => self.status = format!("Error: {e}"),
            },

            Message::CatNameChanged(v) => self.cat_name = v,
            Message::CatKindSelected(k) => self.cat_kind = k,
            Message::SaveCategory => {
                let validated = validate_category(&self.cat_name, self.cat_kind);
                let Ok(cat) = validated else {
                    self.status = validated.unwrap_err().user_message();
                    return Task::none();
                };
                let result = if let Some(id) = self.editing_category {
                    self.db.update_category(id, &cat.name, cat.kind)
                } else {
                    self.db.add_category(&cat.name, cat.kind).map(|_| ())
                };
                match result {
                    Ok(()) => {
                        self.cat_name.clear();
                        self.editing_category = None;
                        self.status = "Category saved.".into();
                        self.reload();
                    }
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
            Message::EditCategory(id) => {
                if let Some(c) = self.categories.iter().find(|c| c.id == id) {
                    self.editing_category = Some(id);
                    self.cat_name = c.name.clone();
                    self.cat_kind = c.kind;
                }
            }
            Message::CancelEditCategory => {
                self.editing_category = None;
                self.cat_name.clear();
            }
            Message::DeleteCategory(id) => match self.db.delete_category(id) {
                Ok(()) => {
                    self.status = "Category deleted.".into();
                    self.reload();
                }
                Err(e) => {
                    self.status = format!("Cannot delete (in use?): {e}");
                }
            },

            Message::BudgetAmountChanged(v) => self.budget_amount = v,
            Message::BudgetCategorySelected(c) => self.budget_category = Some(c),
            Message::BudgetMonthChanged(v) => {
                self.budget_month = v;
                self.budgets = self.db.list_budgets(&self.budget_month).unwrap_or_default();
            }
            Message::SaveBudget => {
                let validated = validate_budget(
                    self.budget_category.as_ref().map(|c| c.id),
                    &self.budget_month,
                    &self.budget_amount,
                );
                let Ok(b) = validated else {
                    self.status = validated.unwrap_err().user_message();
                    return Task::none();
                };
                match self
                    .db
                    .upsert_budget(b.category_id, &b.year_month, b.limit_amount)
                {
                    Ok(()) => {
                        self.budget_amount.clear();
                        self.budget_month = b.year_month;
                        self.status = "Budget saved.".into();
                        self.reload();
                    }
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
            Message::DeleteBudget(id) => match self.db.delete_budget(id) {
                Ok(()) => {
                    self.status = "Budget deleted.".into();
                    self.reload();
                }
                Err(e) => self.status = format!("Error: {e}"),
            },

            Message::RecAmountChanged(v) => self.rec_amount = v,
            Message::RecNoteChanged(v) => self.rec_note = v,
            Message::RecDateChanged(v) => self.rec_date = v,
            Message::RecKindSelected(k) => self.rec_kind = k,
            Message::RecFreqSelected(f) => self.rec_freq = f,
            Message::RecAccountSelected(a) => self.rec_account = Some(a),
            Message::RecCategorySelected(c) => self.rec_category = Some(c),
            Message::AddRecurring => {
                let validated = validate_recurring(
                    &self.rec_amount,
                    &self.rec_date,
                    &self.rec_note,
                    self.rec_kind,
                    self.rec_freq,
                    self.rec_account.as_ref().map(|a| a.id),
                    self.rec_category.as_ref().map(|c| c.id),
                );
                let Ok(r) = validated else {
                    self.status = validated.unwrap_err().user_message();
                    return Task::none();
                };
                match self.db.add_recurring(
                    r.account_id,
                    r.category_id,
                    r.amount,
                    r.kind,
                    r.frequency,
                    r.next_date,
                    &r.note,
                ) {
                    Ok(_) => {
                        self.rec_amount.clear();
                        self.rec_note.clear();
                        self.status = "Recurring rule added.".into();
                        self.reload();
                    }
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
            Message::ToggleRecurring(id, active) => {
                match self.db.set_recurring_active(id, active) {
                    Ok(()) => {
                        self.reload();
                    }
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
            Message::DeleteRecurring(id) => match self.db.delete_recurring(id) {
                Ok(()) => {
                    self.status = "Recurring rule deleted.".into();
                    self.reload();
                }
                Err(e) => self.status = format!("Error: {e}"),
            },
            Message::ProcessRecurring => match self.db.process_due_recurring() {
                Ok(n) => {
                    self.status = format!("Processed {n} recurring transaction(s).");
                    self.reload();
                }
                Err(e) => self.status = format!("Error: {e}"),
            },

            Message::ReportFromChanged(v) => self.report_from = v,
            Message::ReportToChanged(v) => self.report_to = v,
            Message::ApplyReportPeriod => {
                match ReportPeriod::from_raw(&self.report_from, &self.report_to) {
                    Ok(p) => {
                        self.report_period = p;
                        self.reload();
                        self.status = period_status_line(&self.report_period, &self.summary);
                    }
                    Err(e) => self.status = e.user_message(),
                }
            }
            Message::ResetReportPeriod => {
                let p = ReportPeriod::current_month();
                self.report_from = p.from.to_string();
                self.report_to = p.to.to_string();
                self.report_period = p;
                self.reload();
                self.status = "Report period reset to current month.".into();
            }

            Message::ExportFromChanged(v) => self.export_from = v,
            Message::ExportToChanged(v) => self.export_to = v,
            Message::ExportCsv => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Export CSV")
                    .set_file_name("transactions.csv")
                    .add_filter("CSV", &["csv"])
                    .save_file()
                {
                    match self.db.export_transactions_csv(&path) {
                        Ok(n) => self.status = format!("Exported {n} transactions to CSV."),
                        Err(e) => self.status = format!("CSV export failed: {e}"),
                    }
                }
            }
            Message::ExportCsvFiltered => {
                match ReportPeriod::from_raw(&self.export_from, &self.export_to) {
                    Ok(period) => {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_title("Export Filtered CSV")
                            .set_file_name("transactions-filtered.csv")
                            .add_filter("CSV", &["csv"])
                            .save_file()
                        {
                            match export::export_csv_filtered(
                                &self.db,
                                &path,
                                &export::filter_for_period(&period),
                            ) {
                                Ok(n) => {
                                    self.status = format!(
                                        "Exported {n} transactions ({}) to CSV.",
                                        period.label()
                                    );
                                }
                                Err(e) => self.status = format!("CSV export failed: {e}"),
                            }
                        }
                    }
                    Err(e) => self.status = e.user_message(),
                }
            }
            Message::ExportPdf => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Export PDF Report")
                    .set_file_name("finance-report.pdf")
                    .add_filter("PDF", &["pdf"])
                    .save_file()
                {
                    match export::export_monthly_pdf(&self.db, &path) {
                        Ok(()) => self.status = "PDF report exported.".into(),
                        Err(e) => self.status = format!("PDF export failed: {e}"),
                    }
                }
            }
            Message::ExportPdfPeriod => {
                match ReportPeriod::from_raw(&self.export_from, &self.export_to) {
                    Ok(period) => {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_title("Export Period PDF")
                            .set_file_name("finance-period-report.pdf")
                            .add_filter("PDF", &["pdf"])
                            .save_file()
                        {
                            match export::export_period_pdf(&self.db, &path, &period) {
                                Ok(()) => {
                                    self.status =
                                        format!("PDF exported for {}.", period.label());
                                }
                                Err(e) => self.status = format!("PDF export failed: {e}"),
                            }
                        }
                    }
                    Err(e) => self.status = e.user_message(),
                }
            }
            Message::BackupDatabase => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Backup Database")
                    .set_file_name(format!(
                        "finance-backup-{}.db",
                        Local::now().format("%Y%m%d-%H%M%S")
                    ))
                    .add_filter("SQLite DB", &["db"])
                    .save_file()
                {
                    match self.db.backup_to(&path) {
                        Ok(()) => self.status = format!("Database backed up to {}.", path.display()),
                        Err(e) => self.status = format!("Backup failed: {e}"),
                    }
                }
            }
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let title = container(
            row![
                title_text("Finance Manager"),
                Space::new().width(Fill),
                title_text("Currency: IDR"),
            ]
            .align_y(Alignment::Center)
            .padding([4, 8]),
        )
        .style(title_bar)
        .width(Fill);

        let tabs = row(Tab::ALL.iter().map(|t| {
            button(text(t.label()).size(12))
                .padding([6, 10])
                .style(xp_tab(self.tab == *t))
                .on_press(Message::SwitchTab(*t))
                .into()
        }))
        .spacing(2)
        .padding([4, 4]);

        let body = match self.tab {
            Tab::Dashboard => self.view_dashboard(),
            Tab::Transactions => self.view_transactions(),
            Tab::Accounts => self.view_accounts(),
            Tab::Categories => self.view_categories(),
            Tab::Budgets => self.view_budgets(),
            Tab::Recurring => self.view_recurring(),
            Tab::Reports => self.view_reports(),
            Tab::Export => self.view_export(),
        };

        let status = container(
            row![
                label_text(if self.status.is_empty() {
                    "Ready.".into()
                } else {
                    self.status.clone()
                }),
                Space::new().width(Fill),
                button(text("Refresh").size(12))
                    .padding([4, 10])
                    .style(xp_button)
                    .on_press(Message::Refresh),
            ]
            .align_y(Alignment::Center),
        )
        .padding(6)
        .style(face_container)
        .width(Fill);

        container(
            column![title, tabs, body, status]
                .spacing(0)
                .width(Fill)
                .height(Fill),
        )
        .style(face_container)
        .width(Fill)
        .height(Fill)
        .into()
    }

    fn view_dashboard(&self) -> Element<'_, Message> {
        let cards = row![
            Self::stat_box("Total Balance", format_idr(self.total_balance), XP_TEXT),
            Self::stat_box(
                "Income (Period)",
                format_idr(self.summary.income),
                XP_SUCCESS
            ),
            Self::stat_box(
                "Expense (Period)",
                format_idr(self.summary.expense),
                XP_DANGER
            ),
            Self::stat_box("Net (Period)", format_idr(self.summary.net()), XP_TEXT),
        ]
        .spacing(8);

        let recent = column(
            std::iter::once(section_header("Recent Transactions").into()).chain(
                self.transactions.iter().take(8).map(|t| {
                    label_text(t.list_label()).into()
                }),
            ),
        )
        .spacing(4);

        let chart_data = if self.monthly.len() > 6 {
            self.monthly[self.monthly.len() - 6..].to_vec()
        } else {
            self.monthly.clone()
        };

        let chart = container(
            column![
                section_header("Income vs Expense"),
                BarChart { data: chart_data }
                    .into_element()
                    .map(|_| Message::Refresh),
            ]
            .spacing(6),
        )
        .padding(8)
        .style(white_panel)
        .width(Fill);

        scrollable(
            container(
                column![
                    section_header(format!(
                        "Dashboard — {}",
                        self.report_period.label()
                    )),
                    cards,
                    chart,
                    container(recent).padding(8).style(white_panel).width(Fill),
                ]
                .spacing(10)
                .padding(10),
            )
            .width(Fill),
        )
        .height(Fill)
        .into()
    }

    fn stat_box(title: &str, value: String, color: iced::Color) -> Element<'static, Message> {
        container(
            column![
                text(title.to_string()).size(12).color(XP_TEXT),
                text(value).size(16).color(color),
            ]
            .spacing(4),
        )
        .padding(10)
        .style(white_panel)
        .width(Fill)
        .into()
    }

    fn view_transactions(&self) -> Element<'_, Message> {
        let kind_filter_cats: Vec<Category> = self
            .categories
            .iter()
            .filter(|c| self.tx_kind.matches_category_kind(c.kind))
            .cloned()
            .collect();

        let form_title = if self.editing_tx.is_some() {
            format!("Edit Transaction #{}", self.editing_tx.unwrap())
        } else {
            "Add Transaction".into()
        };

        let form = container(
            column![
                section_header(form_title),
                row![
                    field(
                        "Type",
                        pick_list(TxKind::ALL, Some(self.tx_kind), Message::TxKindSelected)
                            .width(120),
                    ),
                    field(
                        "Amount (IDR)",
                        text_input("e.g. 50000", &self.tx_amount)
                            .on_input(Message::TxAmountChanged)
                            .style(xp_input)
                            .width(140),
                    ),
                    field(
                        "Date",
                        text_input("YYYY-MM-DD", &self.tx_date)
                            .on_input(Message::TxDateChanged)
                            .style(xp_input)
                            .width(120),
                    ),
                ]
                .spacing(8),
                row![
                    field(
                        "Account",
                        pick_list(
                            self.accounts.clone(),
                            self.tx_account.clone(),
                            Message::TxAccountSelected
                        )
                        .width(160),
                    ),
                    if self.tx_kind == TxKind::Transfer {
                        field(
                            "To Account",
                            pick_list(
                                self.accounts.clone(),
                                self.tx_to_account.clone(),
                                Message::TxToAccountSelected
                            )
                            .width(160),
                        )
                    } else {
                        field(
                            "Category",
                            pick_list(
                                kind_filter_cats,
                                self.tx_category.clone(),
                                Message::TxCategorySelected
                            )
                            .width(160),
                        )
                    },
                    field(
                        "Note",
                        text_input("Optional note", &self.tx_note)
                            .on_input(Message::TxNoteChanged)
                            .style(xp_input)
                            .width(200),
                    ),
                    column![
                        label_text(" "),
                        row![
                            button(
                                text(if self.editing_tx.is_some() {
                                    "Update"
                                } else {
                                    "Add"
                                })
                                .size(13)
                            )
                            .padding([6, 16])
                            .style(xp_button)
                            .on_press(Message::SaveTransaction),
                            button(text("Cancel").size(13))
                                .padding([6, 12])
                                .style(xp_button)
                                .on_press(Message::CancelEditTransaction),
                        ]
                        .spacing(4),
                    ]
                    .spacing(2),
                ]
                .spacing(8)
                .align_y(Alignment::End),
            ]
            .spacing(8),
        )
        .padding(10)
        .style(white_panel)
        .width(Fill);

        let filters = container(
            column![
                section_header(format!(
                    "Search / Filter ({})",
                    self.active_filter.summary_label()
                )),
                row![
                    field(
                        "From",
                        text_input("YYYY-MM-DD", &self.filter_from)
                            .on_input(Message::FilterFromChanged)
                            .style(xp_input)
                            .width(110),
                    ),
                    field(
                        "To",
                        text_input("YYYY-MM-DD", &self.filter_to)
                            .on_input(Message::FilterToChanged)
                            .style(xp_input)
                            .width(110),
                    ),
                    field(
                        "Kind",
                        pick_list(
                            KindFilter::ALL,
                            Some(self.filter_kind),
                            Message::FilterKindSelected
                        )
                        .width(120),
                    ),
                    field(
                        "Account",
                        pick_list(
                            self.account_filter_options(),
                            self.filter_account.clone(),
                            Message::FilterAccountSelected
                        )
                        .width(140),
                    ),
                    field(
                        "Category",
                        pick_list(
                            self.category_filter_options(),
                            self.filter_category.clone(),
                            Message::FilterCategorySelected
                        )
                        .width(160),
                    ),
                    field(
                        "Note contains",
                        text_input("keyword", &self.filter_note)
                            .on_input(Message::FilterNoteChanged)
                            .style(xp_input)
                            .width(140),
                    ),
                    column![
                        label_text(" "),
                        row![
                            button(text("Apply").size(12))
                                .padding([6, 12])
                                .style(xp_button)
                                .on_press(Message::ApplyFilter),
                            button(text("Clear").size(12))
                                .padding([6, 12])
                                .style(xp_button)
                                .on_press(Message::ClearFilter),
                        ]
                        .spacing(4),
                    ]
                    .spacing(2),
                ]
                .spacing(6)
                .align_y(Alignment::End),
            ]
            .spacing(6),
        )
        .padding(10)
        .style(white_panel)
        .width(Fill);

        let list = container(
            column(
                std::iter::once(
                    section_header(format!(
                        "Transactions ({})",
                        self.transactions.len()
                    ))
                    .into(),
                )
                .chain(self.transactions.iter().map(|t| {
                    row![
                        label_text(t.list_label()).width(Fill),
                        button(text("Edit").size(11))
                            .padding([3, 8])
                            .style(xp_button)
                            .on_press(Message::EditTransaction(t.id)),
                        button(text("Delete").size(11))
                            .padding([3, 8])
                            .style(xp_button)
                            .on_press(Message::DeleteTransaction(t.id)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into()
                })),
            )
            .spacing(4),
        )
        .padding(10)
        .style(inset_panel)
        .width(Fill);

        scrollable(column![form, filters, list].spacing(10).padding(10))
            .height(Fill)
            .into()
    }

    fn view_accounts(&self) -> Element<'_, Message> {
        let form = container(
            column![
                section_header(if self.editing_account.is_some() {
                    "Edit Account"
                } else {
                    "New Account"
                }),
                row![
                    field(
                        "Name",
                        text_input("Account name", &self.acc_name)
                            .on_input(Message::AccNameChanged)
                            .style(xp_input)
                            .width(160),
                    ),
                    field(
                        "Type",
                        pick_list(
                            AccountType::ALL,
                            Some(self.acc_type),
                            Message::AccTypeSelected
                        )
                        .width(130),
                    ),
                    field(
                        "Opening Balance",
                        text_input("0", &self.acc_opening)
                            .on_input(Message::AccOpeningChanged)
                            .style(xp_input)
                            .width(140),
                    ),
                    field(
                        "Notes",
                        text_input("Notes", &self.acc_notes)
                            .on_input(Message::AccNotesChanged)
                            .style(xp_input)
                            .width(180),
                    ),
                    column![
                        label_text(" "),
                        row![
                            button(text("Save").size(13))
                                .padding([6, 14])
                                .style(xp_button)
                                .on_press(Message::SaveAccount),
                            button(text("Cancel").size(13))
                                .padding([6, 14])
                                .style(xp_button)
                                .on_press(Message::CancelEditAccount),
                        ]
                        .spacing(4),
                    ]
                    .spacing(2),
                ]
                .spacing(8)
                .align_y(Alignment::End),
            ]
            .spacing(8),
        )
        .padding(10)
        .style(white_panel)
        .width(Fill);

        let list = container(
            column(
                std::iter::once(section_header("Accounts").into()).chain(
                    self.accounts.iter().map(|a| {
                        row![
                            label_text(format!(
                                "{}  [{}]  Balance: {}  Opening: {}",
                                a.name,
                                a.account_type,
                                format_idr(a.balance),
                                format_idr(a.opening_balance)
                            ))
                            .width(Fill),
                            button(text("Edit").size(11))
                                .padding([3, 8])
                                .style(xp_button)
                                .on_press(Message::EditAccount(a.id)),
                            button(text("Delete").size(11))
                                .padding([3, 8])
                                .style(xp_button)
                                .on_press(Message::DeleteAccount(a.id)),
                        ]
                        .spacing(6)
                        .into()
                    }),
                ),
            )
            .spacing(4),
        )
        .padding(10)
        .style(inset_panel)
        .width(Fill);

        scrollable(column![form, list].spacing(10).padding(10))
            .height(Fill)
            .into()
    }

    fn view_categories(&self) -> Element<'_, Message> {
        let form = container(
            column![
                section_header(if self.editing_category.is_some() {
                    "Edit Category"
                } else {
                    "New Category"
                }),
                row![
                    field(
                        "Name",
                        text_input("Category name", &self.cat_name)
                            .on_input(Message::CatNameChanged)
                            .style(xp_input)
                            .width(200),
                    ),
                    field(
                        "Kind",
                        pick_list(
                            CategoryKind::ALL,
                            Some(self.cat_kind),
                            Message::CatKindSelected
                        )
                        .width(120),
                    ),
                    column![
                        label_text(" "),
                        row![
                            button(text("Save").size(13))
                                .padding([6, 14])
                                .style(xp_button)
                                .on_press(Message::SaveCategory),
                            button(text("Cancel").size(13))
                                .padding([6, 14])
                                .style(xp_button)
                                .on_press(Message::CancelEditCategory),
                        ]
                        .spacing(4),
                    ]
                    .spacing(2),
                ]
                .spacing(8)
                .align_y(Alignment::End),
            ]
            .spacing(8),
        )
        .padding(10)
        .style(white_panel)
        .width(Fill);

        let list = container(
            column(
                std::iter::once(section_header("Categories").into()).chain(
                    self.categories.iter().map(|c| {
                        row![
                            label_text(format!("{}  [{}]", c.name, c.kind)).width(Fill),
                            button(text("Edit").size(11))
                                .padding([3, 8])
                                .style(xp_button)
                                .on_press(Message::EditCategory(c.id)),
                            button(text("Delete").size(11))
                                .padding([3, 8])
                                .style(xp_button)
                                .on_press(Message::DeleteCategory(c.id)),
                        ]
                        .spacing(6)
                        .into()
                    }),
                ),
            )
            .spacing(4),
        )
        .padding(10)
        .style(inset_panel)
        .width(Fill);

        scrollable(column![form, list].spacing(10).padding(10))
            .height(Fill)
            .into()
    }

    fn view_budgets(&self) -> Element<'_, Message> {
        let expense_cats: Vec<Category> = self
            .categories
            .iter()
            .filter(|c| c.kind == CategoryKind::Expense)
            .cloned()
            .collect();

        let form = container(
            column![
                section_header("Set Monthly Budget"),
                row![
                    field(
                        "Month (YYYY-MM)",
                        text_input("YYYY-MM", &self.budget_month)
                            .on_input(Message::BudgetMonthChanged)
                            .style(xp_input)
                            .width(120),
                    ),
                    field(
                        "Category",
                        pick_list(
                            expense_cats,
                            self.budget_category.clone(),
                            Message::BudgetCategorySelected
                        )
                        .width(160),
                    ),
                    field(
                        "Limit (IDR)",
                        text_input("e.g. 1000000", &self.budget_amount)
                            .on_input(Message::BudgetAmountChanged)
                            .style(xp_input)
                            .width(140),
                    ),
                    column![
                        label_text(" "),
                        button(text("Save Budget").size(13))
                            .padding([6, 14])
                            .style(xp_button)
                            .on_press(Message::SaveBudget),
                    ]
                    .spacing(2),
                ]
                .spacing(8)
                .align_y(Alignment::End),
            ]
            .spacing(8),
        )
        .padding(10)
        .style(white_panel)
        .width(Fill);

        let list = container(
            column(
                std::iter::once(
                    section_header(format!("Budgets — {}", self.budget_month)).into(),
                )
                .chain(self.budgets.iter().map(|b| {
                    let pct = finance_manager::util::budget_percent(b.spent, b.limit_amount);
                    let over = b.is_over();
                    row![
                        label_text(format!(
                            "{}  Spent {} / {}  ({:.0}%){}",
                            b.category_name,
                            format_idr(b.spent),
                            format_idr(b.limit_amount),
                            pct,
                            if over { "  OVER BUDGET" } else { "" }
                        ))
                        .color(if over { XP_DANGER } else { XP_TEXT })
                        .width(Fill),
                        button(text("Delete").size(11))
                            .padding([3, 8])
                            .style(xp_button)
                            .on_press(Message::DeleteBudget(b.id)),
                    ]
                    .spacing(6)
                    .into()
                })),
            )
            .spacing(4),
        )
        .padding(10)
        .style(inset_panel)
        .width(Fill);

        scrollable(column![form, list].spacing(10).padding(10))
            .height(Fill)
            .into()
    }

    fn view_recurring(&self) -> Element<'_, Message> {
        let form = container(
            column![
                section_header("New Recurring Rule"),
                row![
                    field(
                        "Type",
                        pick_list(
                            [TxKind::Income, TxKind::Expense],
                            Some(self.rec_kind),
                            Message::RecKindSelected
                        )
                        .width(120),
                    ),
                    field(
                        "Amount",
                        text_input("IDR", &self.rec_amount)
                            .on_input(Message::RecAmountChanged)
                            .style(xp_input)
                            .width(120),
                    ),
                    field(
                        "Frequency",
                        pick_list(
                            Frequency::ALL,
                            Some(self.rec_freq),
                            Message::RecFreqSelected
                        )
                        .width(120),
                    ),
                    field(
                        "Next Date",
                        text_input("YYYY-MM-DD", &self.rec_date)
                            .on_input(Message::RecDateChanged)
                            .style(xp_input)
                            .width(120),
                    ),
                ]
                .spacing(8),
                row![
                    field(
                        "Account",
                        pick_list(
                            self.accounts.clone(),
                            self.rec_account.clone(),
                            Message::RecAccountSelected
                        )
                        .width(160),
                    ),
                    field(
                        "Category",
                        pick_list(
                            self.categories.clone(),
                            self.rec_category.clone(),
                            Message::RecCategorySelected
                        )
                        .width(160),
                    ),
                    field(
                        "Note",
                        text_input("Note", &self.rec_note)
                            .on_input(Message::RecNoteChanged)
                            .style(xp_input)
                            .width(180),
                    ),
                    column![
                        label_text(" "),
                        button(text("Add Rule").size(13))
                            .padding([6, 14])
                            .style(xp_button)
                            .on_press(Message::AddRecurring),
                    ]
                    .spacing(2),
                ]
                .spacing(8)
                .align_y(Alignment::End),
                button(text("Process Due Now").size(12))
                    .padding([6, 12])
                    .style(xp_button)
                    .on_press(Message::ProcessRecurring),
            ]
            .spacing(8),
        )
        .padding(10)
        .style(white_panel)
        .width(Fill);

        let list = container(
            column(
                std::iter::once(section_header("Recurring Rules").into()).chain(
                    self.recurring.iter().map(|r| {
                        row![
                            label_text(format!(
                                "[{}] {} {} {} via {} / {} next {} — {}",
                                if r.active { "ON" } else { "OFF" },
                                r.kind,
                                format_idr(r.amount),
                                r.frequency,
                                r.account_name,
                                r.category_name,
                                r.next_date,
                                r.note
                            ))
                            .width(Fill),
                            button(text(if r.active { "Disable" } else { "Enable" }).size(11))
                                .padding([3, 8])
                                .style(xp_button)
                                .on_press(Message::ToggleRecurring(r.id, !r.active)),
                            button(text("Delete").size(11))
                                .padding([3, 8])
                                .style(xp_button)
                                .on_press(Message::DeleteRecurring(r.id)),
                        ]
                        .spacing(6)
                        .into()
                    }),
                ),
            )
            .spacing(4),
        )
        .padding(10)
        .style(inset_panel)
        .width(Fill);

        scrollable(column![form, list].spacing(10).padding(10))
            .height(Fill)
            .into()
    }

    fn view_reports(&self) -> Element<'_, Message> {
        let period_form = container(
            column![
                section_header("Report Period"),
                row![
                    field(
                        "From",
                        text_input("YYYY-MM-DD", &self.report_from)
                            .on_input(Message::ReportFromChanged)
                            .style(xp_input)
                            .width(120),
                    ),
                    field(
                        "To",
                        text_input("YYYY-MM-DD", &self.report_to)
                            .on_input(Message::ReportToChanged)
                            .style(xp_input)
                            .width(120),
                    ),
                    column![
                        label_text(" "),
                        row![
                            button(text("Apply").size(12))
                                .padding([6, 12])
                                .style(xp_button)
                                .on_press(Message::ApplyReportPeriod),
                            button(text("This Month").size(12))
                                .padding([6, 12])
                                .style(xp_button)
                                .on_press(Message::ResetReportPeriod),
                        ]
                        .spacing(4),
                    ]
                    .spacing(2),
                ]
                .spacing(8)
                .align_y(Alignment::End),
            ]
            .spacing(6),
        )
        .padding(10)
        .style(white_panel)
        .width(Fill);

        let cat_expense = column(
            std::iter::once(section_header("Expenses by Category").into()).chain(
                self.by_category.iter().map(|c| {
                    label_text(format!("{} — {}", c.name, format_idr(c.amount))).into()
                }),
            ),
        )
        .spacing(4);

        let cat_income = column(
            std::iter::once(section_header("Income by Category").into()).chain(
                self.income_by_category.iter().map(|c| {
                    label_text(format!("{} — {}", c.name, format_idr(c.amount))).into()
                }),
            ),
        )
        .spacing(4);

        let chart_data = if self.monthly.len() > 12 {
            self.monthly[self.monthly.len() - 12..].to_vec()
        } else {
            self.monthly.clone()
        };

        scrollable(
            column![
                section_header(format!("Reports — {}", self.report_period.label())),
                period_form,
                container(
                    column![
                        label_text(format!("Income:  {}", format_idr(self.summary.income))),
                        label_text(format!("Expense: {}", format_idr(self.summary.expense))),
                        label_text(format!("Net:     {}", format_idr(self.summary.net()))),
                        label_text(format!(
                            "Total Balance: {}",
                            format_idr(self.total_balance)
                        )),
                    ]
                    .spacing(4),
                )
                .padding(10)
                .style(white_panel)
                .width(Fill),
                container(
                    column![
                        section_header("Income vs Expense"),
                        BarChart { data: chart_data }
                            .into_element()
                            .map(|_| Message::Refresh),
                    ]
                    .spacing(6),
                )
                .padding(10)
                .style(white_panel)
                .width(Fill),
                row![
                    container(cat_income)
                        .padding(10)
                        .style(inset_panel)
                        .width(Fill),
                    container(cat_expense)
                        .padding(10)
                        .style(inset_panel)
                        .width(Fill),
                ]
                .spacing(8),
            ]
            .spacing(10)
            .padding(10),
        )
        .height(Fill)
        .into()
    }

    fn view_export(&self) -> Element<'_, Message> {
        container(
            column![
                section_header("Export Data"),
                label_text(
                    "Export all data, or limit CSV/PDF to a date range. PDF reports paginate automatically.",
                ),
                Space::new().height(8),
                row![
                    field(
                        "From",
                        text_input("YYYY-MM-DD", &self.export_from)
                            .on_input(Message::ExportFromChanged)
                            .style(xp_input)
                            .width(120),
                    ),
                    field(
                        "To",
                        text_input("YYYY-MM-DD", &self.export_to)
                            .on_input(Message::ExportToChanged)
                            .style(xp_input)
                            .width(120),
                    ),
                ]
                .spacing(8),
                Space::new().height(8),
                row![
                    button(text("Export All CSV").size(13))
                        .padding([8, 16])
                        .style(xp_button)
                        .on_press(Message::ExportCsv),
                    button(text("Export Period CSV").size(13))
                        .padding([8, 16])
                        .style(xp_button)
                        .on_press(Message::ExportCsvFiltered),
                    button(text("Export Month PDF").size(13))
                        .padding([8, 16])
                        .style(xp_button)
                        .on_press(Message::ExportPdf),
                    button(text("Export Period PDF").size(13))
                        .padding([8, 16])
                        .style(xp_button)
                        .on_press(Message::ExportPdfPeriod),
                ]
                .spacing(10),
                Space::new().height(12),
                button(text("Backup Database (.db)").size(13))
                    .padding([8, 16])
                    .style(xp_button)
                    .on_press(Message::BackupDatabase),
                Space::new().height(16),
                label_text(format!("Database: {}", self.db.path_display())),
                label_text(format!(
                    "Schema version: {}",
                    self.db.schema_version().unwrap_or(0)
                )),
            ]
            .spacing(6),
        )
        .padding(16)
        .style(white_panel)
        .width(Fill)
        .height(Fill)
        .into()
    }
}

// Mine — labeled form field
fn field<'a>(label: &'a str, child: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![label_text(label.to_string()), child.into()]
        .spacing(2)
        .into()
}
