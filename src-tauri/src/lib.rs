//! Capa Tauri: expone el núcleo a la interfaz mediante comandos IPC.

mod secrets;

use std::sync::Mutex;

use chrono::{Local, NaiveDate};
use finanzas_core::config::AppSettings;
use finanzas_core::dashboard::{self, Dashboard, TxFilter};
use finanzas_core::db::Db;
use finanzas_core::goals::{self, GoalInput, GoalProgress};
use finanzas_core::integrations::enable_banking::EnableBankingStub;
use finanzas_core::integrations::google::{DriveStub, GoogleAuth, GoogleStub};
use finanzas_core::integrations::trade_republic::TradeRepublicStub;
use finanzas_core::integrations::IntegrationStatus;
use finanzas_core::model::{Account, Category, Transaction};
use finanzas_core::sync::{self, ImportSummary};
use finanzas_core::{categorize, sample, transfers, Error};
use tauri::{Manager, State};

struct AppState {
    db: Mutex<Db>,
}

type R<T> = Result<T, Error>;

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn lock<'a>(s: &'a State<'_, AppState>) -> std::sync::MutexGuard<'a, Db> {
    s.db.lock().unwrap_or_else(|p| p.into_inner())
}

// ---------- Dashboard y movimientos ----------

#[tauri::command]
fn get_dashboard(state: State<'_, AppState>, from: Option<NaiveDate>, to: Option<NaiveDate>) -> R<Dashboard> {
    dashboard::dashboard(&lock(&state), today(), from, to)
}

#[tauri::command]
fn list_transactions(state: State<'_, AppState>, filter: TxFilter) -> R<Vec<Transaction>> {
    dashboard::list_transactions(&lock(&state), &filter)
}

#[tauri::command]
fn list_accounts(state: State<'_, AppState>) -> R<Vec<Account>> {
    lock(&state).accounts()
}

#[tauri::command]
fn set_transaction_category(state: State<'_, AppState>, id: i64, category_id: i64, learn: bool) -> R<()> {
    let db = lock(&state);
    categorize::set_manual_category(&db, id, category_id, learn)?;
    if learn {
        transfers::refresh(&db)?;
    }
    Ok(())
}

#[tauri::command]
fn resolve_review(state: State<'_, AppState>, id: i64, date: Option<NaiveDate>) -> R<()> {
    lock(&state).clear_review(id, date)
}

// ---------- Categorías y reglas ----------

#[tauri::command]
fn list_categories(state: State<'_, AppState>) -> R<Vec<Category>> {
    lock(&state).categories()
}

#[tauri::command]
fn create_category(state: State<'_, AppState>, name: String, parent_id: Option<i64>, kind: String) -> R<i64> {
    if name.trim().is_empty() {
        return Err(Error::Invalid("la categoría necesita un nombre".into()));
    }
    if !["expense", "income", "transfer"].contains(&kind.as_str()) {
        return Err(Error::Invalid("tipo de categoría no válido".into()));
    }
    lock(&state).ensure_category(name.trim(), parent_id, &kind, None)
}

#[tauri::command]
fn list_rules(state: State<'_, AppState>) -> R<Vec<categorize::Rule>> {
    categorize::rules(&lock(&state))
}

#[tauri::command]
fn add_rule(state: State<'_, AppState>, pattern: String, category_id: i64) -> R<i64> {
    let db = lock(&state);
    let id = categorize::add_rule(&db, &pattern, category_id, 20, false)?;
    transfers::refresh(&db)?;
    Ok(id)
}

#[tauri::command]
fn delete_rule(state: State<'_, AppState>, id: i64) -> R<()> {
    let db = lock(&state);
    categorize::delete_rule(&db, id)?;
    transfers::refresh(&db)?;
    Ok(())
}

#[tauri::command]
fn list_group_mappings(state: State<'_, AppState>) -> R<Vec<categorize::GroupMapping>> {
    categorize::group_mappings(&lock(&state))
}

#[tauri::command]
fn set_group_mapping(state: State<'_, AppState>, group: String, category_id: i64) -> R<()> {
    let db = lock(&state);
    categorize::set_group_mapping(&db, &group, category_id)?;
    transfers::refresh(&db)?;
    Ok(())
}

#[tauri::command]
fn delete_group_mapping(state: State<'_, AppState>, group: String) -> R<()> {
    let db = lock(&state);
    categorize::delete_group_mapping(&db, &group)?;
    transfers::refresh(&db)?;
    Ok(())
}

// ---------- Ajustes ----------

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> R<AppSettings> {
    lock(&state).settings()
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> R<usize> {
    let db = lock(&state);
    db.save_settings(&settings)?;
    transfers::refresh(&db)
}

// ---------- Objetivos ----------

#[tauri::command]
fn list_goals(state: State<'_, AppState>) -> R<Vec<GoalProgress>> {
    goals::progress(&lock(&state), today())
}

#[tauri::command]
fn create_goal(state: State<'_, AppState>, input: GoalInput) -> R<i64> {
    goals::create_goal(&lock(&state), &input)
}

#[tauri::command]
fn update_goal(state: State<'_, AppState>, id: i64, input: GoalInput) -> R<()> {
    goals::update_goal(&lock(&state), id, &input)
}

#[tauri::command]
fn delete_goal(state: State<'_, AppState>, id: i64) -> R<()> {
    goals::delete_goal(&lock(&state), id)
}

#[tauri::command]
fn add_contribution(
    state: State<'_, AppState>,
    goal_id: i64,
    date: NaiveDate,
    amount_cents: i64,
    note: Option<String>,
) -> R<i64> {
    goals::add_contribution(&lock(&state), goal_id, date, amount_cents, note)
}

#[tauri::command]
fn delete_contribution(state: State<'_, AppState>, id: i64) -> R<()> {
    goals::delete_contribution(&lock(&state), id)
}

// ---------- Datos de ejemplo ----------

#[tauri::command]
fn load_sample_data(state: State<'_, AppState>) -> R<Vec<ImportSummary>> {
    sample::load_sample(&lock(&state), today())
}

#[tauri::command]
fn clear_sample_data(state: State<'_, AppState>) -> R<()> {
    sample::clear_sample(&lock(&state))
}

// ---------- Integraciones (stubs hasta tener cuentas) ----------

#[tauri::command]
fn sync_excel(state: State<'_, AppState>, force: bool) -> R<ImportSummary> {
    let db = lock(&state);
    let file_id = db.settings()?.drive_file_id.ok_or(Error::NotConfigured("El fichero de Drive"))?;
    sync::sync_excel(&db, &DriveStub, &file_id, "excel_drive", sync::CASH_ACCOUNT, today(), force)
}

#[tauri::command]
fn sync_banks(state: State<'_, AppState>) -> R<ImportSummary> {
    sync::sync_bank(&lock(&state), &EnableBankingStub, "enable_banking", None)
}

#[tauri::command]
fn sync_trade_republic(state: State<'_, AppState>) -> R<ImportSummary> {
    sync::sync_broker(&lock(&state), &TradeRepublicStub, "trade_republic", None)
}

#[tauri::command]
fn google_sign_in() -> R<()> {
    GoogleStub.sign_in()
}

#[tauri::command]
fn integration_status(state: State<'_, AppState>) -> R<Vec<IntegrationStatus>> {
    let db = lock(&state);
    let st = |key: &str| sync::sync_state(&db, key).map(|s| s.unwrap_or((None, None, None)));
    let (gl, _, ge) = st("excel_drive:excel")?;
    let (bl, _, be) = st("enable_banking:enable_banking")?;
    let (tl, _, te) = st("trade_republic:trade_republic")?;
    Ok(vec![
        IntegrationStatus {
            id: "google".into(),
            name: "Google Drive (Excel de efectivo)".into(),
            configured: GoogleStub.is_signed_in(),
            last_sync: gl,
            last_error: ge,
            pending: Some("Crear el proyecto de Google Cloud y el cliente OAuth \"Desktop\".".into()),
        },
        IntegrationStatus {
            id: "enable_banking".into(),
            name: "Sabadell y Santander (Enable Banking)".into(),
            configured: false,
            last_sync: bl,
            last_error: be,
            pending: Some("Crear la app en Enable Banking y vincular las cuentas.".into()),
        },
        IntegrationStatus {
            id: "trade_republic".into(),
            name: "Trade Republic (pytr)".into(),
            configured: false,
            last_sync: tl,
            last_error: te,
            pending: Some("Empaquetar el sidecar de pytr e iniciar sesión.".into()),
        },
    ])
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let key = secrets::db_key(&dir).map_err(Box::<dyn std::error::Error>::from)?;
            let db = Db::open(&dir.join("finanzas.db"), &key)?;
            app.manage(AppState { db: Mutex::new(db) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_dashboard,
            list_transactions,
            list_accounts,
            set_transaction_category,
            resolve_review,
            list_categories,
            create_category,
            list_rules,
            add_rule,
            delete_rule,
            list_group_mappings,
            set_group_mapping,
            delete_group_mapping,
            get_settings,
            save_settings,
            list_goals,
            create_goal,
            update_goal,
            delete_goal,
            add_contribution,
            delete_contribution,
            load_sample_data,
            clear_sample_data,
            sync_excel,
            sync_banks,
            sync_trade_republic,
            google_sign_in,
            integration_status,
        ])
        .run(tauri::generate_context!())
        .expect("error al arrancar la app");
}
