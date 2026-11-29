//! Flujo completo con datos inventados: bancos + bróker + Excel en memoria.

use chrono::NaiveDate;
use finanzas_core::categorize::{CAT_TRANSFER_FROM_BANK, CAT_TRANSFER_TO_BANK};
use finanzas_core::dashboard::{self, TxFilter};
use finanzas_core::db::Db;
use finanzas_core::integrations::google::DriveStub;
use finanzas_core::model::TxKind;
use finanzas_core::{goals, sample, sync, Error};

const KEY: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
}

#[test]
fn carga_ejemplo_y_enlaza_traspasos() {
    let db = Db::open_in_memory(KEY).unwrap();
    let res = sample::load_sample(&db, today()).unwrap();
    let excel = &res[2];
    assert!(excel.inserted > 200, "{excel:?}");
    assert!(excel.review >= 1, "la fila con 1955 va a Revisar");
    assert!(excel.skipped >= 3, "total + separadores");

    // Cada ingreso "Banco" del Excel queda enlazado con su abono en Sabadell.
    let banco = db.query_transactions("WHERE c.name = ?1 AND a.kind = 'cash'", [CAT_TRANSFER_TO_BANK]).unwrap();
    assert!(!banco.is_empty());
    for t in &banco {
        assert_eq!(t.kind, TxKind::InternalTransfer);
        let linked = t.transfer_link_id.expect("debe estar enlazado");
        let b = db.transaction(linked).unwrap();
        assert!(b.account_name.contains("Sabadell"));
        assert_eq!(b.amount_cents, -t.amount_cents);
        assert_eq!(b.kind, TxKind::InternalTransfer);
    }

    // Las retiradas de cajero casan con el banco donde aparece el cargo (aquí Santander).
    let retiradas = db.query_transactions("WHERE c.name = ?1 AND a.kind = 'cash'", [CAT_TRANSFER_FROM_BANK]).unwrap();
    assert!(!retiradas.is_empty());
    for t in &retiradas {
        let b = db.transaction(t.transfer_link_id.expect("retirada enlazada")).unwrap();
        assert!(b.account_name.contains("Santander"));
        assert_eq!(b.amount_cents, -t.amount_cents);
    }

    // Revisar: fila sin fecha válida.
    let review = dashboard::list_transactions(&db, &TxFilter { only_review: true, ..Default::default() }).unwrap();
    assert!(review.iter().any(|t| t.concept == "Pago antiguo"));

    let d = dashboard::dashboard(&db, today(), None, None).unwrap();
    assert_eq!(d.monthly.len(), 12);
    assert!(d.kpis.expense_cents > 0);
    assert!(d.by_category.iter().any(|c| c.name == "Supermercado"));
    assert!(!d.by_category.iter().any(|c| c.name == "Traspasos internos"), "los traspasos no son gasto");
    assert_eq!(d.accounts.len(), 4);

    let g = goals::progress(&db, today()).unwrap();
    assert_eq!(g.len(), 2);
    assert!(g[0].percent > 0.0 && g[0].percent < 100.0);

    // Reimportar no duplica.
    let before: i64 = db.conn.query_row("SELECT count(*) FROM transactions", [], |r| r.get(0)).unwrap();
    sample::load_sample(&db, today()).unwrap();
    let after: i64 = db.conn.query_row("SELECT count(*) FROM transactions", [], |r| r.get(0)).unwrap();
    assert_eq!(before, after);

    sample::clear_sample(&db).unwrap();
    let left: i64 = db.conn.query_row("SELECT count(*) FROM transactions", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0);
}

#[test]
fn drive_sin_configurar_devuelve_error_claro() {
    let db = Db::open_in_memory(KEY).unwrap();
    let err = sync::sync_excel(&db, &DriveStub, "x", "excel_drive", sync::CASH_ACCOUNT, today(), false).unwrap_err();
    assert!(matches!(err, Error::NotConfigured(_)));
    let state = sync::sync_state(&db, "excel_drive:excel").unwrap().unwrap();
    assert!(state.2.unwrap().contains("no está configurado"));
}

#[test]
fn no_descarga_si_el_fichero_no_cambia() {
    let db = Db::open_in_memory(KEY).unwrap();
    let drive = sample::SampleDrive { today: today() };
    let a = sync::sync_excel(&db, &drive, "f", "t", "Efectivo", today(), false).unwrap();
    assert!(!a.unchanged);
    let b = sync::sync_excel(&db, &drive, "f", "t", "Efectivo", today(), false).unwrap();
    assert!(b.unchanged);
}
