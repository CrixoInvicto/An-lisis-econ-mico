//! Almacén SQLite cifrado con SQLCipher (AES-256).

use std::path::Path;

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};

use crate::config::AppSettings;
use crate::model::{Account, AccountKind, Category, NewTransaction, Transaction, TxKind};
use crate::{Error, Result};

const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS accounts (
    id       INTEGER PRIMARY KEY,
    name     TEXT NOT NULL,
    kind     TEXT NOT NULL,
    source   TEXT NOT NULL,
    currency TEXT NOT NULL DEFAULT 'EUR',
    UNIQUE(source, name)
);
CREATE TABLE IF NOT EXISTS categories (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL,
    parent_id INTEGER REFERENCES categories(id) ON DELETE CASCADE,
    kind      TEXT NOT NULL,
    color     TEXT,
    UNIQUE(name, parent_id)
);
CREATE TABLE IF NOT EXISTS category_rules (
    id          INTEGER PRIMARY KEY,
    pattern     TEXT NOT NULL,
    category_id INTEGER NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    priority    INTEGER NOT NULL DEFAULT 100,
    learned     INTEGER NOT NULL DEFAULT 0,
    UNIQUE(pattern)
);
CREATE TABLE IF NOT EXISTS group_map (
    group_name  TEXT PRIMARY KEY,
    category_id INTEGER NOT NULL REFERENCES categories(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS transactions (
    id               INTEGER PRIMARY KEY,
    account_id       INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    external_id      TEXT NOT NULL,
    date             TEXT,
    date_estimated   INTEGER NOT NULL DEFAULT 0,
    amount_cents     INTEGER NOT NULL,
    currency         TEXT NOT NULL DEFAULT 'EUR',
    concept          TEXT NOT NULL DEFAULT '',
    source_group     TEXT,
    notes            TEXT,
    category_id      INTEGER REFERENCES categories(id) ON DELETE SET NULL,
    kind             TEXT NOT NULL,
    category_source  TEXT,
    suggested_category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
    needs_review     INTEGER NOT NULL DEFAULT 0,
    review_reason    TEXT,
    transfer_link_id INTEGER REFERENCES transactions(id) ON DELETE SET NULL,
    UNIQUE(account_id, external_id)
);
CREATE INDEX IF NOT EXISTS idx_tx_date ON transactions(date);
CREATE TABLE IF NOT EXISTS goals (
    id                  INTEGER PRIMARY KEY,
    name                TEXT NOT NULL,
    target_cents        INTEGER NOT NULL,
    monthly_plan_cents  INTEGER NOT NULL DEFAULT 0,
    target_date         TEXT,
    template            TEXT,
    template_params     TEXT,
    created_at          TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS goal_contributions (
    id           INTEGER PRIMARY KEY,
    goal_id      INTEGER NOT NULL REFERENCES goals(id) ON DELETE CASCADE,
    date         TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    note         TEXT
);
CREATE TABLE IF NOT EXISTS sync_state (
    source     TEXT PRIMARY KEY,
    last_sync  TEXT,
    fingerprint TEXT,
    last_error TEXT
);
"#;

pub struct Db {
    pub conn: Connection,
}

/// Clave de SQLCipher: 32 bytes en hexadecimal (64 caracteres).
fn apply_key(conn: &Connection, key_hex: &str) -> Result<()> {
    if key_hex.len() != 64 || !key_hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Error::Invalid("la clave de la base de datos debe ser 32 bytes en hex".into()));
    }
    // Clave en bruto (sin derivación PBKDF2): x'..'
    conn.execute_batch(&format!("PRAGMA key = \"x'{key_hex}'\";"))?;
    // Comprueba que la clave abre la base de datos.
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| Error::Invalid("clave de base de datos incorrecta".into()))?;
    Ok(())
}

impl Db {
    pub fn open(path: &Path, key_hex: &str) -> Result<Db> {
        let conn = Connection::open(path)?;
        apply_key(&conn, key_hex)?;
        Self::init(conn)
    }

    pub fn open_in_memory(key_hex: &str) -> Result<Db> {
        let conn = Connection::open_in_memory()?;
        apply_key(&conn, key_hex)?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Db> {
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        conn.execute_batch(SCHEMA)?;
        let db = Db { conn };
        let version: i64 = db.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 {
            crate::categorize::seed_defaults(&db)?;
            db.conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
        }
        Ok(db)
    }

    // ---------- Ajustes ----------

    pub fn settings(&self) -> Result<AppSettings> {
        let raw: Option<String> =
            self.conn.query_row("SELECT value FROM settings WHERE key = 'app'", [], |r| r.get(0)).optional()?;
        Ok(match raw {
            Some(s) => serde_json::from_str(&s)?,
            None => AppSettings::default(),
        })
    }

    pub fn save_settings(&self, s: &AppSettings) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key, value) VALUES('app', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![serde_json::to_string(s)?],
        )?;
        Ok(())
    }

    // ---------- Cuentas ----------

    pub fn ensure_account(&self, name: &str, kind: AccountKind, source: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT OR IGNORE INTO accounts(name, kind, source) VALUES(?1, ?2, ?3)",
            params![name, kind.as_str(), source],
        )?;
        Ok(self.conn.query_row(
            "SELECT id FROM accounts WHERE source = ?1 AND name = ?2",
            params![source, name],
            |r| r.get(0),
        )?)
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        let mut st = self.conn.prepare("SELECT id, name, kind, source, currency FROM accounts ORDER BY id")?;
        let rows = st.query_map([], |r| {
            Ok(Account {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: AccountKind::parse(&r.get::<_, String>(2)?),
                source: r.get(3)?,
                currency: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    // ---------- Categorías ----------

    pub fn categories(&self) -> Result<Vec<Category>> {
        let mut st =
            self.conn.prepare("SELECT id, name, parent_id, kind, color FROM categories ORDER BY kind, name")?;
        let rows = st.query_map([], |r| {
            Ok(Category { id: r.get(0)?, name: r.get(1)?, parent_id: r.get(2)?, kind: r.get(3)?, color: r.get(4)? })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn ensure_category(&self, name: &str, parent_id: Option<i64>, kind: &str, color: Option<&str>) -> Result<i64> {
        let existing: Option<i64> = self
            .conn
            .query_row("SELECT id FROM categories WHERE name = ?1 AND parent_id IS ?2", params![name, parent_id], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(id) = existing {
            return Ok(id);
        }
        self.conn.execute(
            "INSERT INTO categories(name, parent_id, kind, color) VALUES(?1, ?2, ?3, ?4)",
            params![name, parent_id, kind, color],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn category_id_by_name(&self, name: &str) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row("SELECT id FROM categories WHERE name = ?1 AND parent_id IS NULL", params![name], |r| r.get(0))
            .optional()?)
    }

    pub fn category_kind(&self, id: i64) -> Result<String> {
        self.conn
            .query_row("SELECT kind FROM categories WHERE id = ?1", params![id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("categoría {id}")))
    }

    // ---------- Movimientos ----------

    /// Inserta o actualiza por (cuenta, external_id). Conserva la categoría
    /// manual del usuario si el contenido de la fila no ha cambiado de grupo.
    /// Devuelve el id.
    pub fn upsert_transaction(&self, t: &NewTransaction) -> Result<(i64, bool)> {
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM transactions WHERE account_id = ?1 AND external_id = ?2",
                params![t.account_id, t.external_id],
                |r| r.get(0),
            )
            .optional()?;
        let date = t.date.map(|d| d.to_string());
        match existing {
            Some(id) => {
                self.conn.execute(
                    "UPDATE transactions SET date=?2, date_estimated=?3, amount_cents=?4, currency=?5,
                        concept=?6, source_group=?7, notes=?8, needs_review=?9, review_reason=?10
                     WHERE id=?1",
                    params![
                        id,
                        date,
                        t.date_estimated,
                        t.amount_cents,
                        t.currency,
                        t.concept,
                        t.source_group,
                        t.notes,
                        t.needs_review,
                        t.review_reason
                    ],
                )?;
                Ok((id, false))
            }
            None => {
                self.conn.execute(
                    "INSERT INTO transactions(account_id, external_id, date, date_estimated, amount_cents,
                        currency, concept, source_group, notes, kind, needs_review, review_reason)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        t.account_id,
                        t.external_id,
                        date,
                        t.date_estimated,
                        t.amount_cents,
                        t.currency,
                        t.concept,
                        t.source_group,
                        t.notes,
                        TxKind::from_amount(t.amount_cents).as_str(),
                        t.needs_review,
                        t.review_reason
                    ],
                )?;
                Ok((self.conn.last_insert_rowid(), true))
            }
        }
    }

    /// Borra los movimientos de una cuenta cuyo external_id ya no está en el origen.
    pub fn delete_missing(&self, account_id: i64, keep: &[String]) -> Result<usize> {
        let mut st = self.conn.prepare("SELECT id, external_id FROM transactions WHERE account_id = ?1")?;
        let all: Vec<(i64, String)> = st
            .query_map(params![account_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let keep: std::collections::HashSet<&String> = keep.iter().collect();
        let mut n = 0;
        for (id, ext) in all {
            if !keep.contains(&ext) {
                n += self.conn.execute("DELETE FROM transactions WHERE id = ?1", params![id])?;
            }
        }
        Ok(n)
    }

    pub fn set_category(&self, tx_id: i64, category_id: Option<i64>, kind: TxKind, source: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE transactions SET category_id = ?2, kind = ?3, category_source = ?4 WHERE id = ?1",
            params![tx_id, category_id, kind.as_str(), source],
        )?;
        Ok(())
    }

    pub fn transaction(&self, id: i64) -> Result<Transaction> {
        self.query_transactions("WHERE t.id = ?1", params![id])?
            .pop()
            .ok_or_else(|| Error::NotFound(format!("movimiento {id}")))
    }

    pub fn query_transactions(&self, where_sql: &str, p: impl rusqlite::Params) -> Result<Vec<Transaction>> {
        let sql = format!(
            "SELECT t.id, t.account_id, a.name, t.external_id, t.date, t.date_estimated, t.amount_cents,
                    t.currency, t.concept, t.source_group, t.notes, t.category_id, c.name, t.kind,
                    t.category_source, t.needs_review, t.review_reason, t.transfer_link_id,
                    t.suggested_category_id, sc.name
             FROM transactions t
             JOIN accounts a ON a.id = t.account_id
             LEFT JOIN categories c ON c.id = t.category_id
             LEFT JOIN categories sc ON sc.id = t.suggested_category_id
             {where_sql}"
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map(p, |r| {
            let date: Option<String> = r.get(4)?;
            Ok(Transaction {
                id: r.get(0)?,
                account_id: r.get(1)?,
                account_name: r.get(2)?,
                external_id: r.get(3)?,
                date: date.and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()),
                date_estimated: r.get(5)?,
                amount_cents: r.get(6)?,
                currency: r.get(7)?,
                concept: r.get(8)?,
                source_group: r.get(9)?,
                notes: r.get(10)?,
                category_id: r.get(11)?,
                category_name: r.get(12)?,
                kind: TxKind::parse(&r.get::<_, String>(13)?),
                category_source: r.get(14)?,
                needs_review: r.get(15)?,
                review_reason: r.get(16)?,
                transfer_link_id: r.get(17)?,
                suggested_category_id: r.get(18)?,
                suggested_category_name: r.get(19)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn clear_review(&self, tx_id: i64, date: Option<NaiveDate>) -> Result<()> {
        self.conn.execute(
            "UPDATE transactions SET needs_review = 0, review_reason = NULL,
                date = COALESCE(?2, date), date_estimated = 0 WHERE id = ?1",
            params![tx_id, date.map(|d| d.to_string())],
        )?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) const TEST_KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichero_cifrado_no_es_sqlite_plano() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.db");
        {
            let db = Db::open(&path, TEST_KEY).unwrap();
            db.ensure_account("Efectivo", AccountKind::Cash, "excel_drive").unwrap();
            db.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
        }
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.starts_with(b"SQLite format 3"), "la BD debe estar cifrada");
        // Con otra clave no abre.
        let other = "ff".repeat(32);
        assert!(Db::open(&path, &other).is_err());
        // Con la buena sí, y conserva datos.
        let db = Db::open(&path, TEST_KEY).unwrap();
        assert_eq!(db.accounts().unwrap().len(), 1);
    }

    #[test]
    fn ajustes_por_defecto_y_guardado() {
        let db = Db::open_in_memory(TEST_KEY).unwrap();
        let mut s = db.settings().unwrap();
        assert!(s.cash_rules.bank_negative_is_transfer);
        s.cash_rules.bank_negative_is_transfer = false;
        db.save_settings(&s).unwrap();
        assert!(!db.settings().unwrap().cash_rules.bank_negative_is_transfer);
    }
}
