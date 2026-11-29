//! Enlace de traspasos de efectivo con el banco.
//!
//! Confirmado por Diego: "Banco" en el Excel = efectivo ingresado en Banco
//! Sabadell. Ese ingreso también llega por PSD2 como abono en Sabadell, así
//! que se enlazan (mismo importe con signo contrario y fecha ± N días) y los
//! dos quedan como traspaso interno: no cuentan como gasto ni como ingreso.
//!
//! "Banco" positivo = retirada de cajero (confirmado). El banco concreto se
//! deduce del cargo que case, en cualquier cuenta bancaria.

use chrono::Duration;
use rusqlite::params;

use crate::categorize::{CAT_TRANSFER_FROM_BANK, CAT_TRANSFER_TO_BANK};
use crate::db::Db;
use crate::model::{AccountKind, TxKind};
use crate::text::normalize;
use crate::Result;

/// Recalcula todos los enlaces. Devuelve el número de parejas enlazadas.
pub fn relink_all(db: &Db) -> Result<usize> {
    let settings = db.settings()?;
    let cash = &settings.cash_rules;
    db.conn.execute("UPDATE transactions SET transfer_link_id = NULL", [])?;

    let target = normalize(&cash.bank_link_account);
    let banks: Vec<_> = db.accounts()?.into_iter().filter(|a| a.kind == AccountKind::Bank).collect();
    // Ingresos de efectivo: solo en la cuenta configurada (Sabadell).
    let deposit_accounts: Vec<i64> =
        banks.iter().filter(|a| normalize(&a.name).contains(&target)).map(|a| a.id).collect();
    // Retiradas de cajero: en cualquier banco.
    let withdrawal_accounts: Vec<i64> = banks.iter().map(|a| a.id).collect();
    if withdrawal_accounts.is_empty() {
        return Ok(0);
    }

    let cash_txs = db.query_transactions(
        "WHERE a.kind = 'cash' AND t.kind = 'internal_transfer' AND c.name IN (?1, ?2) AND t.date IS NOT NULL
         ORDER BY t.date, t.id",
        params![CAT_TRANSFER_TO_BANK, CAT_TRANSFER_FROM_BANK],
    )?;
    let mut used = std::collections::HashSet::new();
    let mut linked = 0;
    for c in cash_txs {
        let date = c.date.unwrap();
        let from = (date - Duration::days(cash.transfer_link_days)).to_string();
        let to = (date + Duration::days(cash.transfer_link_days)).to_string();
        let accounts = if c.amount_cents < 0 { &deposit_accounts } else { &withdrawal_accounts };
        if accounts.is_empty() {
            continue;
        }
        let placeholders = accounts.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",");
        let candidates = db.query_transactions(
            &format!(
                "WHERE t.account_id IN ({placeholders}) AND t.amount_cents = ?1 AND t.date BETWEEN ?2 AND ?3
                 AND (t.category_source IS NULL OR t.category_source != 'manual')
                 ORDER BY abs(julianday(t.date) - julianday(?4)), t.id"
            ),
            params![-c.amount_cents, from, to, date.to_string()],
        )?;
        if let Some(b) = candidates.into_iter().find(|b| !used.contains(&b.id)) {
            used.insert(b.id);
            db.conn.execute("UPDATE transactions SET transfer_link_id = ?2 WHERE id = ?1", params![c.id, b.id])?;
            db.conn.execute(
                "UPDATE transactions SET transfer_link_id = ?2, category_id = ?3, kind = ?4,
                    category_source = 'transfer_link' WHERE id = ?1",
                params![b.id, c.id, c.category_id, TxKind::InternalTransfer.as_str()],
            )?;
            linked += 1;
        }
    }
    Ok(linked)
}

/// Recategoriza y vuelve a enlazar: se llama tras cada importación o cambio de ajustes.
pub fn refresh(db: &Db) -> Result<usize> {
    crate::categorize::recategorize_all(db)?;
    relink_all(db)
}
