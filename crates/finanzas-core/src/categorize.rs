//! Categorización por reglas (sección 5 del diseño) y reglas específicas del
//! Excel de efectivo (sección 0.6).

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::config::CashRules;
use crate::db::Db;
use crate::model::{Transaction, TxKind};
use crate::text::normalize;
use crate::Result;

pub const CAT_TRANSFER_TO_BANK: &str = "Ingreso de efectivo en banco";
pub const CAT_TRANSFER_FROM_BANK: &str = "Retirada de efectivo";
pub const CAT_INCOME: &str = "Ingresos";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: i64,
    pub pattern: String,
    pub category_id: i64,
    pub category_name: String,
    pub priority: i64,
    pub learned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupMapping {
    pub group_name: String,
    pub category_id: i64,
    pub category_name: String,
}

const EXPENSE_CATEGORIES: &[(&str, &str)] = &[
    ("Supermercado", "#4ade80"),
    ("Restaurantes", "#f97316"),
    ("Transporte", "#38bdf8"),
    ("Vehículo", "#0ea5e9"),
    ("Ropa", "#e879f9"),
    ("Salud", "#f43f5e"),
    ("Hogar", "#facc15"),
    ("Ocio", "#a78bfa"),
    ("Suscripciones", "#818cf8"),
    ("Viajes", "#2dd4bf"),
    ("Educación", "#fb7185"),
    ("Regalos", "#fbbf24"),
    ("Impuestos y comisiones", "#94a3b8"),
    ("Efectivo sin categorizar", "#64748b"),
    ("Otros gastos", "#475569"),
];

const DEFAULT_RULES: &[(&str, &str)] = &[
    ("mercadona", "Supermercado"),
    ("carrefour", "Supermercado"),
    ("lidl", "Supermercado"),
    ("aldi", "Supermercado"),
    ("alcampo", "Supermercado"),
    ("eroski", "Supermercado"),
    ("consum", "Supermercado"),
    ("supermercado", "Supermercado"),
    ("repsol", "Transporte"),
    ("cepsa", "Transporte"),
    ("galp", "Transporte"),
    ("gasolinera", "Transporte"),
    ("gasolina", "Transporte"),
    ("renfe", "Transporte"),
    ("metro", "Transporte"),
    ("cabify", "Transporte"),
    ("uber", "Transporte"),
    ("parking", "Vehículo"),
    ("taller", "Vehículo"),
    ("itv", "Vehículo"),
    ("netflix", "Suscripciones"),
    ("spotify", "Suscripciones"),
    ("hbo", "Suscripciones"),
    ("disney", "Suscripciones"),
    ("farmacia", "Salud"),
    ("fisio", "Salud"),
    ("dentista", "Salud"),
    ("zara", "Ropa"),
    ("primark", "Ropa"),
    ("ikea", "Hogar"),
    ("alquiler", "Hogar"),
    ("leroy merlin", "Hogar"),
    ("iberdrola", "Hogar"),
    ("endesa", "Hogar"),
    ("naturgy", "Hogar"),
    ("restaurante", "Restaurantes"),
    ("bar", "Restaurantes"),
    ("cafeteria", "Restaurantes"),
    ("glovo", "Restaurantes"),
    ("just eat", "Restaurantes"),
    ("cine", "Ocio"),
    ("comision", "Impuestos y comisiones"),
];

const DEFAULT_GROUPS: &[(&str, &str)] = &[
    ("gasolina", "Transporte"),
    ("transporte", "Transporte"),
    ("ropa", "Ropa"),
    ("taller", "Vehículo"),
    ("coche", "Vehículo"),
    ("fisio", "Salud"),
    ("farmacia", "Salud"),
    ("salud", "Salud"),
    ("comida", "Supermercado"),
    ("super", "Supermercado"),
    ("supermercado", "Supermercado"),
    ("restaurante", "Restaurantes"),
    ("cena", "Restaurantes"),
    ("ocio", "Ocio"),
    ("regalo", "Regalos"),
    ("regalos", "Regalos"),
    ("viaje", "Viajes"),
    ("viajes", "Viajes"),
    ("casa", "Hogar"),
    ("hogar", "Hogar"),
];

pub(crate) fn seed_defaults(db: &Db) -> Result<()> {
    for (name, color) in EXPENSE_CATEGORIES {
        db.ensure_category(name, None, "expense", Some(color))?;
    }
    let income = db.ensure_category(CAT_INCOME, None, "income", Some("#22c55e"))?;
    for sub in ["Nómina", "Bizum", "Otros ingresos"] {
        db.ensure_category(sub, Some(income), "income", None)?;
    }
    let transfers = db.ensure_category("Traspasos internos", None, "transfer", Some("#334155"))?;
    db.ensure_category(CAT_TRANSFER_TO_BANK, Some(transfers), "transfer", None)?;
    db.ensure_category(CAT_TRANSFER_FROM_BANK, Some(transfers), "transfer", None)?;
    db.ensure_category("Inversión", Some(transfers), "transfer", None)?;

    for (pattern, cat) in DEFAULT_RULES {
        if let Some(id) = db.category_id_by_name(cat)? {
            add_rule(db, pattern, id, 100, false)?;
        }
    }
    let nomina = db.ensure_category("Nómina", Some(income), "income", None)?;
    add_rule(db, "nomina", nomina, 50, false)?;
    let bizum = db.ensure_category("Bizum", Some(income), "income", None)?;
    add_rule(db, "bizum de", bizum, 50, false)?;
    let otros = db.ensure_category("Otros ingresos", Some(income), "income", None)?;
    add_rule(db, "intereses", otros, 60, false)?;
    let inversion = db.ensure_category("Inversión", Some(transfers), "transfer", None)?;
    add_rule(db, "trade republic", inversion, 40, false)?;
    add_rule(db, "traspaso", transfers, 45, false)?;

    for (group, cat) in DEFAULT_GROUPS {
        if let Some(id) = db.category_id_by_name(cat)? {
            set_group_mapping(db, group, id)?;
        }
    }
    Ok(())
}

// ---------- Reglas ----------

pub fn add_rule(db: &Db, pattern: &str, category_id: i64, priority: i64, learned: bool) -> Result<i64> {
    let pattern = normalize(pattern);
    if pattern.is_empty() {
        return Err(crate::Error::Invalid("el patrón no puede estar vacío".into()));
    }
    db.conn.execute(
        "INSERT INTO category_rules(pattern, category_id, priority, learned) VALUES(?1, ?2, ?3, ?4)
         ON CONFLICT(pattern) DO UPDATE SET category_id = excluded.category_id,
            priority = excluded.priority, learned = excluded.learned",
        params![pattern, category_id, priority, learned],
    )?;
    Ok(db.conn.query_row("SELECT id FROM category_rules WHERE pattern = ?1", params![pattern], |r| r.get(0))?)
}

pub fn delete_rule(db: &Db, id: i64) -> Result<()> {
    db.conn.execute("DELETE FROM category_rules WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn rules(db: &Db) -> Result<Vec<Rule>> {
    let mut st = db.conn.prepare(
        "SELECT r.id, r.pattern, r.category_id, c.name, r.priority, r.learned
         FROM category_rules r JOIN categories c ON c.id = r.category_id
         ORDER BY r.priority, length(r.pattern) DESC, r.pattern",
    )?;
    let rows = st.query_map([], |r| {
        Ok(Rule {
            id: r.get(0)?,
            pattern: r.get(1)?,
            category_id: r.get(2)?,
            category_name: r.get(3)?,
            priority: r.get(4)?,
            learned: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Texto preparado para buscar palabras completas: " palabra1 palabra2 ".
fn words(s: &str) -> String {
    let n: String = normalize(s).chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    format!(" {} ", n.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Primera regla que encaja (por prioridad, y a igualdad el patrón más largo).
pub fn match_rule<'a>(rules: &'a [Rule], concept: &str) -> Option<&'a Rule> {
    let hay = words(concept);
    rules.iter().find(|r| hay.contains(&words(&r.pattern)))
}

// ---------- Mapeo de grupos del Excel ----------

pub fn set_group_mapping(db: &Db, group: &str, category_id: i64) -> Result<()> {
    db.conn.execute(
        "INSERT INTO group_map(group_name, category_id) VALUES(?1, ?2)
         ON CONFLICT(group_name) DO UPDATE SET category_id = excluded.category_id",
        params![normalize(group), category_id],
    )?;
    Ok(())
}

pub fn delete_group_mapping(db: &Db, group: &str) -> Result<()> {
    db.conn.execute("DELETE FROM group_map WHERE group_name = ?1", params![normalize(group)])?;
    Ok(())
}

pub fn group_mappings(db: &Db) -> Result<Vec<GroupMapping>> {
    let mut st = db.conn.prepare(
        "SELECT g.group_name, g.category_id, c.name FROM group_map g
         JOIN categories c ON c.id = g.category_id ORDER BY g.group_name",
    )?;
    let rows = st.query_map([], |r| {
        Ok(GroupMapping { group_name: r.get(0)?, category_id: r.get(1)?, category_name: r.get(2)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn group_category(db: &Db, group_norm: &str) -> Result<Option<i64>> {
    use rusqlite::OptionalExtension;
    Ok(db
        .conn
        .query_row("SELECT category_id FROM group_map WHERE group_name = ?1", params![group_norm], |r| r.get(0))
        .optional()?)
}

// ---------- Motor ----------

#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub category_id: Option<i64>,
    pub kind: TxKind,
    pub source: Option<&'static str>,
    pub suggested_category_id: Option<i64>,
}

fn kind_for_category(db: &Db, category_id: i64, amount: i64) -> Result<TxKind> {
    Ok(match db.category_kind(category_id)?.as_str() {
        "income" => TxKind::Income,
        "transfer" => TxKind::InternalTransfer,
        "expense" => TxKind::Expense,
        _ => TxKind::from_amount(amount),
    })
}

/// Decide la categoría de un movimiento sin tocar la BD (salvo crear
/// subcategorías de ingreso nuevas).
pub fn decide(db: &Db, tx: &Transaction, cash: &CashRules, rules: &[Rule]) -> Result<Decision> {
    let group = tx.source_group.as_deref().map(normalize).filter(|g| !g.is_empty());
    let amount = tx.amount_cents;

    if let Some(g) = &group {
        let is_bank = cash.bank_group_names.iter().any(|b| normalize(b) == *g);
        if is_bank {
            let (applies, name) = if amount < 0 {
                (cash.bank_negative_is_transfer, CAT_TRANSFER_TO_BANK)
            } else {
                (cash.bank_positive_is_transfer, CAT_TRANSFER_FROM_BANK)
            };
            if applies {
                let parent = db.category_id_by_name("Traspasos internos")?;
                let id = db.ensure_category(name, parent, "transfer", None)?;
                return Ok(Decision {
                    category_id: Some(id),
                    kind: TxKind::InternalTransfer,
                    source: Some("cash_rule"),
                    suggested_category_id: None,
                });
            }
        }
        let is_cash = cash.cash_group_names.iter().any(|c| normalize(c) == *g);
        if is_cash && cash.cash_is_expense && amount < 0 {
            let id = db.ensure_category(&cash.cash_category_name, None, "expense", Some("#64748b"))?;
            let suggestion = match_rule(rules, &tx.concept).map(|r| r.category_id).filter(|c| *c != id);
            return Ok(Decision {
                category_id: Some(id),
                kind: TxKind::Expense,
                source: Some("cash_rule"),
                suggested_category_id: suggestion,
            });
        }
        if let Some(cat) = group_category(db, g)? {
            return Ok(Decision {
                category_id: Some(cat),
                kind: kind_for_category(db, cat, amount)?,
                source: Some("group_map"),
                suggested_category_id: None,
            });
        }
        if amount > 0 {
            // Grupo de ingreso nuevo: "Ingresos" con subcategoría = grupo.
            let income = db.category_id_by_name(CAT_INCOME)?;
            let original = tx.source_group.clone().unwrap_or_default();
            let id = db.ensure_category(original.trim(), income, "income", None)?;
            set_group_mapping(db, g, id)?;
            return Ok(Decision {
                category_id: Some(id),
                kind: TxKind::Income,
                source: Some("group_map"),
                suggested_category_id: None,
            });
        }
    }

    if let Some(rule) = match_rule(rules, &tx.concept) {
        return Ok(Decision {
            category_id: Some(rule.category_id),
            kind: kind_for_category(db, rule.category_id, amount)?,
            source: Some("rule"),
            suggested_category_id: None,
        });
    }

    Ok(Decision { category_id: None, kind: TxKind::from_amount(amount), source: None, suggested_category_id: None })
}

/// Recategoriza todos los movimientos que no tienen categoría manual.
pub fn recategorize_all(db: &Db) -> Result<usize> {
    let settings = db.settings()?;
    let rules = rules(db)?;
    let txs = db.query_transactions("WHERE t.category_source IS NULL OR t.category_source != 'manual'", [])?;
    let mut n = 0;
    for tx in &txs {
        let d = decide(db, tx, &settings.cash_rules, &rules)?;
        db.set_category(tx.id, d.category_id, d.kind, d.source)?;
        db.conn.execute(
            "UPDATE transactions SET suggested_category_id = ?2 WHERE id = ?1",
            params![tx.id, d.suggested_category_id],
        )?;
        n += 1;
    }
    Ok(n)
}

/// Corrección manual. Si `learn` es true, crea una regla con el concepto
/// para que los siguientes movimientos iguales se categoricen solos.
pub fn set_manual_category(db: &Db, tx_id: i64, category_id: i64, learn: bool) -> Result<()> {
    let tx = db.transaction(tx_id)?;
    let kind = kind_for_category(db, category_id, tx.amount_cents)?;
    db.set_category(tx_id, Some(category_id), kind, Some("manual"))?;
    if learn {
        let pattern = normalize(&tx.concept);
        if !pattern.is_empty() {
            add_rule(db, &pattern, category_id, 10, true)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::TEST_KEY;
    use crate::model::{AccountKind, NewTransaction};

    fn tx(db: &Db, concept: &str, group: Option<&str>, cents: i64) -> i64 {
        let acc = db.ensure_account("Efectivo", AccountKind::Cash, "test").unwrap();
        let n = NewTransaction {
            account_id: acc,
            external_id: format!("{concept}{cents}{group:?}"),
            date: chrono::NaiveDate::from_ymd_opt(2026, 1, 10),
            date_estimated: false,
            amount_cents: cents,
            currency: "EUR".into(),
            concept: concept.into(),
            source_group: group.map(String::from),
            notes: None,
            needs_review: false,
            review_reason: None,
        };
        db.upsert_transaction(&n).unwrap().0
    }

    #[test]
    fn reglas_especificas_del_excel() {
        let db = Db::open_in_memory(TEST_KEY).unwrap();
        let banco = tx(&db, "Ingreso", Some("Banco"), -20000);
        let cash = tx(&db, "Mercadona", Some("cash"), -2350);
        let gasolina = tx(&db, "Repostaje", Some("Gasolina"), -6000);
        let paga = tx(&db, "Paga abuela", Some("Paga"), 5000);
        let sin_grupo = tx(&db, "Compra MERCADONA Centro", None, -1520);
        let nada = tx(&db, "Algo raro", None, -100);
        recategorize_all(&db).unwrap();

        let t = db.transaction(banco).unwrap();
        assert_eq!(t.kind, TxKind::InternalTransfer);
        assert_eq!(t.category_name.as_deref(), Some(CAT_TRANSFER_TO_BANK));

        let t = db.transaction(cash).unwrap();
        assert_eq!(t.kind, TxKind::Expense);
        assert_eq!(t.category_name.as_deref(), Some("Efectivo sin categorizar"));
        let sug: Option<i64> = db
            .conn
            .query_row("SELECT suggested_category_id FROM transactions WHERE id=?1", [cash], |r| r.get(0))
            .unwrap();
        assert_eq!(sug, db.category_id_by_name("Supermercado").unwrap());

        assert_eq!(db.transaction(gasolina).unwrap().category_name.as_deref(), Some("Transporte"));
        let t = db.transaction(paga).unwrap();
        assert_eq!(t.kind, TxKind::Income);
        assert_eq!(t.category_name.as_deref(), Some("Paga"));
        assert_eq!(db.transaction(sin_grupo).unwrap().category_name.as_deref(), Some("Supermercado"));
        assert_eq!(db.transaction(nada).unwrap().category_id, None);
    }

    #[test]
    fn banco_configurable() {
        let db = Db::open_in_memory(TEST_KEY).unwrap();
        let mut s = db.settings().unwrap();
        s.cash_rules.bank_negative_is_transfer = false;
        db.save_settings(&s).unwrap();
        let id = tx(&db, "Ingreso", Some("Banco"), -20000);
        recategorize_all(&db).unwrap();
        assert_eq!(db.transaction(id).unwrap().kind, TxKind::Expense);
    }

    #[test]
    fn palabras_completas() {
        let db = Db::open_in_memory(TEST_KEY).unwrap();
        let r = rules(&db).unwrap();
        assert!(match_rule(&r, "BAR PEPE").is_some());
        assert!(match_rule(&r, "Barcelona tienda").is_none());
    }

    #[test]
    fn aprende_de_correcciones_y_respeta_manual() {
        let db = Db::open_in_memory(TEST_KEY).unwrap();
        let a = tx(&db, "Academia Inglés", None, -9000);
        let ocio = db.category_id_by_name("Educación").unwrap().unwrap();
        set_manual_category(&db, a, ocio, true).unwrap();
        let b = tx(&db, "academia ingles", None, -9000);
        recategorize_all(&db).unwrap();
        assert_eq!(db.transaction(a).unwrap().category_source.as_deref(), Some("manual"));
        assert_eq!(db.transaction(b).unwrap().category_name.as_deref(), Some("Educación"));
    }
}
