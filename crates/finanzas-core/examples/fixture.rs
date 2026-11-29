//! Genera `src/mock/fixture.json` con datos inventados para previsualizar la
//! interfaz en el navegador sin Tauri: `cargo run -p finanzas-core --example fixture`.

use chrono::NaiveDate;
use finanzas_core::dashboard::{self, TxFilter};
use finanzas_core::db::Db;
use finanzas_core::{categorize, goals, sample};

fn main() {
    let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
    let db = Db::open_in_memory(&"ab".repeat(32)).unwrap();
    sample::load_sample(&db, today).unwrap();
    let json = serde_json::json!({
        "today": today,
        "dashboard": dashboard::dashboard(&db, today, None, None).unwrap(),
        "transactions": dashboard::list_transactions(&db, &TxFilter { limit: Some(5000), ..Default::default() }).unwrap(),
        "categories": db.categories().unwrap(),
        "accounts": db.accounts().unwrap(),
        "rules": categorize::rules(&db).unwrap(),
        "groups": categorize::group_mappings(&db).unwrap(),
        "goals": goals::progress(&db, today).unwrap(),
        "settings": db.settings().unwrap(),
    });
    println!("{}", serde_json::to_string(&json).unwrap());
}
