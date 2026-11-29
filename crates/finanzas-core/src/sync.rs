//! Orquestación de importaciones: origen → normalizado → BD → categorización.

use chrono::{NaiveDate, Utc};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::excel;
use crate::integrations::{BankConnector, BrokerConnector, DriveFileSource, RemoteAccount, RemoteTransaction};
use crate::model::{AccountKind, NewTransaction};
use crate::{transfers, Result};

pub const CASH_ACCOUNT: &str = "Efectivo";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportSummary {
    pub source: String,
    /// true si el fichero no había cambiado y no se descargó.
    pub unchanged: bool,
    pub inserted: usize,
    pub updated: usize,
    pub deleted: usize,
    pub review: usize,
    pub skipped: usize,
    pub linked_transfers: usize,
    pub warnings: Vec<String>,
}

fn sync_key(source_tag: &str, what: &str) -> String {
    format!("{source_tag}:{what}")
}

fn record_sync(db: &Db, key: &str, fingerprint: Option<&str>, error: Option<&str>) -> Result<()> {
    db.conn.execute(
        "INSERT INTO sync_state(source, last_sync, fingerprint, last_error) VALUES(?1, ?2, ?3, ?4)
         ON CONFLICT(source) DO UPDATE SET
            last_sync = CASE WHEN excluded.last_error IS NULL THEN excluded.last_sync ELSE sync_state.last_sync END,
            fingerprint = COALESCE(excluded.fingerprint, sync_state.fingerprint),
            last_error = excluded.last_error",
        params![key, Utc::now().to_rfc3339(), fingerprint, error],
    )?;
    Ok(())
}

/// (última sincronización, huella del fichero, último error)
pub type SyncState = (Option<String>, Option<String>, Option<String>);

pub fn sync_state(db: &Db, key: &str) -> Result<Option<SyncState>> {
    Ok(db
        .conn
        .query_row("SELECT last_sync, fingerprint, last_error FROM sync_state WHERE source = ?1", params![key], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?)
}

/// Importa el Excel de efectivo desde Drive. Solo descarga si cambió
/// (`modifiedTime` + `md5Checksum`), salvo `force`.
pub fn sync_excel(
    db: &Db,
    source: &dyn DriveFileSource,
    file_id: &str,
    source_tag: &str,
    account_name: &str,
    today: NaiveDate,
    force: bool,
) -> Result<ImportSummary> {
    let key = sync_key(source_tag, "excel");
    let result = (|| -> Result<(ImportSummary, String)> {
        let meta = source.metadata(file_id)?;
        let fp = meta.fingerprint();
        let previous = sync_state(db, &key)?.and_then(|s| s.1);
        if !force && previous.as_deref() == Some(fp.as_str()) {
            return Ok((ImportSummary { source: key.clone(), unchanged: true, ..Default::default() }, fp));
        }
        let mut bytes = source.download(file_id)?;
        let settings = db.settings()?;
        let parsed = excel::parse_xlsx(&bytes, &settings.excel, today);
        // El buffer se borra tras procesarlo (sección 0.5 del diseño).
        bytes.iter_mut().for_each(|b| *b = 0);
        drop(bytes);
        let parsed = parsed?;

        let account = db.ensure_account(account_name, AccountKind::Cash, source_tag)?;
        let mut s = ImportSummary { source: key.clone(), warnings: parsed.warnings.clone(), ..Default::default() };
        s.skipped = parsed.skipped.len();
        let tx = db.conn.unchecked_transaction()?;
        let mut keep = Vec::with_capacity(parsed.rows.len());
        for r in &parsed.rows {
            let n = NewTransaction {
                account_id: account,
                external_id: r.external_id.clone(),
                date: r.date,
                date_estimated: r.date_estimated,
                amount_cents: r.amount_cents,
                currency: "EUR".into(),
                concept: r.concept.clone(),
                source_group: r.group.clone(),
                notes: r.notes.clone(),
                needs_review: r.needs_review,
                review_reason: r.review_reason.clone(),
            };
            let (_, inserted) = db.upsert_transaction(&n)?;
            if inserted {
                s.inserted += 1;
            } else {
                s.updated += 1;
            }
            if r.needs_review {
                s.review += 1;
            }
            keep.push(r.external_id.clone());
        }
        s.deleted = db.delete_missing(account, &keep)?;
        s.linked_transfers = transfers::refresh(db)?;
        tx.commit()?;
        Ok((s, fp))
    })();
    match result {
        Ok((s, fp)) => {
            record_sync(db, &key, Some(&fp), None)?;
            Ok(s)
        }
        Err(e) => {
            record_sync(db, &key, None, Some(&e.to_string()))?;
            Err(e)
        }
    }
}

fn store_remote(
    db: &Db,
    account: &RemoteAccount,
    kind: AccountKind,
    source_tag: &str,
    txs: &[RemoteTransaction],
    s: &mut ImportSummary,
) -> Result<()> {
    let acc = db.ensure_account(&account.name, kind, source_tag)?;
    for t in txs {
        let concept = match &t.counterparty {
            Some(c) if !t.description.contains(c.as_str()) => format!("{} · {}", t.description, c),
            _ => t.description.clone(),
        };
        let n = NewTransaction {
            account_id: acc,
            external_id: t.id.clone(),
            date: Some(t.date),
            date_estimated: false,
            amount_cents: t.amount_cents,
            currency: t.currency.clone(),
            concept,
            source_group: None,
            notes: None,
            needs_review: false,
            review_reason: None,
        };
        if db.upsert_transaction(&n)?.1 {
            s.inserted += 1;
        } else {
            s.updated += 1;
        }
    }
    Ok(())
}

pub fn sync_bank(db: &Db, c: &dyn BankConnector, source_tag: &str, since: Option<NaiveDate>) -> Result<ImportSummary> {
    let key = sync_key(source_tag, c.provider());
    let result = (|| -> Result<ImportSummary> {
        let mut s = ImportSummary { source: key.clone(), ..Default::default() };
        for a in c.accounts()? {
            let txs = c.transactions(&a, since)?;
            store_remote(db, &a, AccountKind::Bank, source_tag, &txs, &mut s)?;
        }
        s.linked_transfers = transfers::refresh(db)?;
        Ok(s)
    })();
    record_sync(db, &key, None, result.as_ref().err().map(|e: &crate::Error| e.to_string()).as_deref())?;
    result
}

pub fn sync_broker(
    db: &Db,
    c: &dyn BrokerConnector,
    source_tag: &str,
    since: Option<NaiveDate>,
) -> Result<ImportSummary> {
    let key = sync_key(source_tag, c.provider());
    let result = (|| -> Result<ImportSummary> {
        let mut s = ImportSummary { source: key.clone(), ..Default::default() };
        let a = c.account()?;
        let txs = c.transactions(since)?;
        store_remote(db, &a, AccountKind::Broker, source_tag, &txs, &mut s)?;
        s.linked_transfers = transfers::refresh(db)?;
        Ok(s)
    })();
    record_sync(db, &key, None, result.as_ref().err().map(|e: &crate::Error| e.to_string()).as_deref())?;
    result
}
