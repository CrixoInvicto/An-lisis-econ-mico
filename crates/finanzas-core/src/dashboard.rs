//! Consultas del dashboard y del listado de movimientos.

use chrono::{Datelike, Months, NaiveDate};
use rusqlite::{params, params_from_iter, types::Value};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::model::Transaction;
use crate::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Kpis {
    pub month: String,
    pub income_cents: i64,
    pub expense_cents: i64,
    pub savings_cents: i64,
    /// Ahorro / ingresos, en %. None si no hay ingresos.
    pub savings_rate: Option<f64>,
    pub net_worth_cents: i64,
    pub review_count: i64,
    pub uncategorized_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyPoint {
    pub month: String,
    pub income_cents: i64,
    pub expense_cents: i64,
    pub net_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategorySlice {
    pub category_id: Option<i64>,
    pub name: String,
    pub color: Option<String>,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BalancePoint {
    pub month: String,
    pub balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountBalance {
    pub account_id: i64,
    pub name: String,
    pub kind: String,
    pub source: String,
    pub balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dashboard {
    pub kpis: Kpis,
    pub monthly: Vec<MonthlyPoint>,
    pub by_category: Vec<CategorySlice>,
    pub category_period: (NaiveDate, NaiveDate),
    pub net_worth: Vec<BalancePoint>,
    pub accounts: Vec<AccountBalance>,
}

fn month_key(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

fn month_start(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap()
}

fn month_end(d: NaiveDate) -> NaiveDate {
    month_start(d).checked_add_months(Months::new(1)).unwrap().pred_opt().unwrap()
}

/// Gasto = movimientos de tipo gasto (signo invertido). Ingreso = tipo ingreso.
/// Los traspasos internos no cuentan.
fn income_expense(db: &Db, from: NaiveDate, to: NaiveDate) -> Result<(i64, i64)> {
    Ok(db.conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN kind='income' THEN amount_cents END), 0),
                COALESCE(SUM(CASE WHEN kind='expense' THEN -amount_cents END), 0)
         FROM transactions WHERE date BETWEEN ?1 AND ?2",
        params![from.to_string(), to.to_string()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

pub fn dashboard(db: &Db, today: NaiveDate, from: Option<NaiveDate>, to: Option<NaiveDate>) -> Result<Dashboard> {
    let ms = month_start(today);
    let (income, expense) = income_expense(db, ms, today)?;
    let net_worth_cents: i64 = db.conn.query_row(
        "SELECT COALESCE(SUM(amount_cents),0) FROM transactions WHERE date IS NOT NULL",
        [],
        |r| r.get(0),
    )?;
    let review_count: i64 =
        db.conn.query_row("SELECT count(*) FROM transactions WHERE needs_review = 1", [], |r| r.get(0))?;
    let uncategorized_count: i64 = db.conn.query_row(
        "SELECT count(*) FROM transactions WHERE category_id IS NULL AND needs_review = 0",
        [],
        |r| r.get(0),
    )?;
    let kpis = Kpis {
        month: month_key(today),
        income_cents: income,
        expense_cents: expense,
        savings_cents: income - expense,
        savings_rate: if income > 0 { Some((income - expense) as f64 * 100.0 / income as f64) } else { None },
        net_worth_cents,
        review_count,
        uncategorized_count,
    };

    // Últimos 12 meses.
    let mut monthly = Vec::new();
    for i in (0..12).rev() {
        let m = ms.checked_sub_months(Months::new(i)).unwrap();
        let (inc, exp) = income_expense(db, m, month_end(m))?;
        monthly.push(MonthlyPoint { month: month_key(m), income_cents: inc, expense_cents: exp, net_cents: inc - exp });
    }

    // Gasto por categoría en el periodo pedido (por defecto, últimos 12 meses).
    let cfrom = from.unwrap_or_else(|| ms.checked_sub_months(Months::new(11)).unwrap());
    let cto = to.unwrap_or(today);
    let mut st = db.conn.prepare(
        "SELECT COALESCE(p.id, c.id), COALESCE(p.name, c.name, 'Sin categoría'), COALESCE(p.color, c.color),
                SUM(-t.amount_cents) AS total
         FROM transactions t
         LEFT JOIN categories c ON c.id = t.category_id
         LEFT JOIN categories p ON p.id = c.parent_id
         WHERE t.kind = 'expense' AND t.date BETWEEN ?1 AND ?2
         GROUP BY 1, 2, 3 HAVING total > 0 ORDER BY total DESC",
    )?;
    let by_category = st
        .query_map(params![cfrom.to_string(), cto.to_string()], |r| {
            Ok(CategorySlice { category_id: r.get(0)?, name: r.get(1)?, color: r.get(2)?, amount_cents: r.get(3)? })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    // Patrimonio acumulado (suma de todas las cuentas) al cierre de cada mes.
    let mut net_worth = Vec::new();
    for i in (0..24).rev() {
        let m = ms.checked_sub_months(Months::new(i)).unwrap();
        let end = month_end(m).min(today);
        let bal: i64 = db.conn.query_row(
            "SELECT COALESCE(SUM(amount_cents),0) FROM transactions WHERE date <= ?1",
            params![end.to_string()],
            |r| r.get(0),
        )?;
        net_worth.push(BalancePoint { month: month_key(m), balance_cents: bal });
    }
    // Quita los meses iniciales sin datos.
    let first_tx: Option<String> =
        db.conn.query_row("SELECT min(date) FROM transactions WHERE date IS NOT NULL", [], |r| r.get(0))?;
    if let Some(first) = first_tx {
        let first_month = &first[..7];
        net_worth.retain(|p| p.month.as_str() >= first_month);
    } else {
        net_worth.clear();
    }

    let mut st = db.conn.prepare(
        "SELECT a.id, a.name, a.kind, a.source, COALESCE(SUM(t.amount_cents),0)
         FROM accounts a LEFT JOIN transactions t ON t.account_id = a.id AND t.date IS NOT NULL
         GROUP BY a.id ORDER BY a.id",
    )?;
    let accounts = st
        .query_map([], |r| {
            Ok(AccountBalance {
                account_id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                source: r.get(3)?,
                balance_cents: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    Ok(Dashboard { kpis, monthly, by_category, category_period: (cfrom, cto), net_worth, accounts })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TxFilter {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub account_id: Option<i64>,
    pub category_id: Option<i64>,
    pub search: Option<String>,
    #[serde(default)]
    pub only_review: bool,
    #[serde(default)]
    pub only_uncategorized: bool,
    pub limit: Option<i64>,
}

pub fn list_transactions(db: &Db, f: &TxFilter) -> Result<Vec<Transaction>> {
    let mut clauses: Vec<String> = Vec::new();
    let mut vals: Vec<Value> = Vec::new();
    let mut push = |c: &str, v: Value| {
        vals.push(v);
        clauses.push(c.replace('?', &format!("?{}", vals.len())));
    };
    if let Some(d) = f.from {
        push("t.date >= ?", Value::Text(d.to_string()));
    }
    if let Some(d) = f.to {
        push("t.date <= ?", Value::Text(d.to_string()));
    }
    if let Some(a) = f.account_id {
        push("t.account_id = ?", Value::Integer(a));
    }
    if let Some(c) = f.category_id {
        push("(t.category_id = ? OR c.parent_id = ?)", Value::Integer(c));
    }
    if let Some(s) = f.search.as_ref().filter(|s| !s.trim().is_empty()) {
        push("(t.concept LIKE ? OR t.notes LIKE ?)", Value::Text(format!("%{}%", s.trim())));
    }
    if f.only_review {
        clauses.push("t.needs_review = 1".into());
    }
    if f.only_uncategorized {
        clauses.push("t.category_id IS NULL AND t.needs_review = 0".into());
    }
    let where_sql = if clauses.is_empty() { String::new() } else { format!("WHERE {}", clauses.join(" AND ")) };
    let limit = f.limit.unwrap_or(500).clamp(1, 5000);
    db.query_transactions(
        &format!("{where_sql} ORDER BY t.date IS NULL DESC, t.date DESC, t.id DESC LIMIT {limit}"),
        params_from_iter(vals),
    )
}
