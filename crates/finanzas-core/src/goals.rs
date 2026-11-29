//! Objetivos financieros (sección 6 del diseño): importe meta, aportaciones
//! mensuales y % conseguido.

use chrono::{Datelike, Months, NaiveDate, Utc};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::{Error, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalInput {
    pub name: String,
    pub target_cents: i64,
    /// Aportación mensual prevista.
    pub monthly_plan_cents: i64,
    pub target_date: Option<NaiveDate>,
    /// "casa" o None.
    pub template: Option<String>,
    pub template_params: Option<HouseParams>,
}

/// Plantilla "Casa": entrada no financiada + gastos de compra.
/// [S] En España los gastos suelen sumar un 8-12 % (ITP o IVA, notaría,
/// registro, gestoría) según la comunidad autónoma. Es orientativo.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct HouseParams {
    pub price_cents: i64,
    /// Porcentaje no financiado (habitualmente 20).
    pub down_payment_pct: f64,
    /// Gastos de compra en % del precio (8-12 según CCAA).
    pub costs_pct: f64,
}

impl HouseParams {
    pub fn down_payment_cents(&self) -> i64 {
        (self.price_cents as f64 * self.down_payment_pct / 100.0).round() as i64
    }
    pub fn costs_cents(&self) -> i64 {
        (self.price_cents as f64 * self.costs_pct / 100.0).round() as i64
    }
    pub fn target_cents(&self) -> i64 {
        self.down_payment_cents() + self.costs_cents()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contribution {
    pub id: i64,
    pub goal_id: i64,
    pub date: NaiveDate,
    pub amount_cents: i64,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthPoint {
    /// "AAAA-MM"
    pub month: String,
    pub cumulative_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalProgress {
    pub id: i64,
    pub name: String,
    pub target_cents: i64,
    pub monthly_plan_cents: i64,
    pub target_date: Option<NaiveDate>,
    pub template: Option<String>,
    pub template_params: Option<HouseParams>,
    pub contributed_cents: i64,
    pub remaining_cents: i64,
    /// 0-100 (puede pasar de 100 si se supera la meta).
    pub percent: f64,
    /// Media mensual de aportaciones de los últimos 6 meses.
    pub avg_monthly_cents: i64,
    /// Meses que faltan al ritmo usado para proyectar.
    pub months_remaining: Option<u32>,
    pub projected_date: Option<NaiveDate>,
    /// "plan" si se usa la aportación prevista, "media" si la media real.
    pub projection_basis: String,
    /// None si no hay fecha meta.
    pub on_track: Option<bool>,
    /// Aportación mensual necesaria para llegar en la fecha meta.
    pub required_monthly_cents: Option<i64>,
    pub contributions: Vec<Contribution>,
    pub history: Vec<MonthPoint>,
}

fn validate(g: &GoalInput) -> Result<()> {
    if g.name.trim().is_empty() {
        return Err(Error::Invalid("el objetivo necesita un nombre".into()));
    }
    if g.target_cents <= 0 {
        return Err(Error::Invalid("el importe meta debe ser mayor que 0".into()));
    }
    if g.monthly_plan_cents < 0 {
        return Err(Error::Invalid("la aportación mensual no puede ser negativa".into()));
    }
    Ok(())
}

fn effective_target(g: &GoalInput) -> i64 {
    match (&g.template, &g.template_params) {
        (Some(t), Some(p)) if t == "casa" => p.target_cents(),
        _ => g.target_cents,
    }
}

pub fn create_goal(db: &Db, g: &GoalInput) -> Result<i64> {
    let target = effective_target(g);
    validate(&GoalInput { target_cents: target, ..g.clone() })?;
    db.conn.execute(
        "INSERT INTO goals(name, target_cents, monthly_plan_cents, target_date, template, template_params, created_at)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            g.name.trim(),
            target,
            g.monthly_plan_cents,
            g.target_date.map(|d| d.to_string()),
            g.template,
            g.template_params.map(|p| serde_json::to_string(&p)).transpose()?,
            Utc::now().to_rfc3339(),
        ],
    )?;
    Ok(db.conn.last_insert_rowid())
}

pub fn update_goal(db: &Db, id: i64, g: &GoalInput) -> Result<()> {
    let target = effective_target(g);
    validate(&GoalInput { target_cents: target, ..g.clone() })?;
    let n = db.conn.execute(
        "UPDATE goals SET name=?2, target_cents=?3, monthly_plan_cents=?4, target_date=?5, template=?6,
            template_params=?7 WHERE id=?1",
        params![
            id,
            g.name.trim(),
            target,
            g.monthly_plan_cents,
            g.target_date.map(|d| d.to_string()),
            g.template,
            g.template_params.map(|p| serde_json::to_string(&p)).transpose()?,
        ],
    )?;
    if n == 0 {
        return Err(Error::NotFound(format!("objetivo {id}")));
    }
    Ok(())
}

pub fn delete_goal(db: &Db, id: i64) -> Result<()> {
    db.conn.execute("DELETE FROM goals WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn add_contribution(
    db: &Db,
    goal_id: i64,
    date: NaiveDate,
    amount_cents: i64,
    note: Option<String>,
) -> Result<i64> {
    if amount_cents == 0 {
        return Err(Error::Invalid("la aportación no puede ser 0".into()));
    }
    let exists: Option<i64> =
        db.conn.query_row("SELECT id FROM goals WHERE id = ?1", params![goal_id], |r| r.get(0)).optional()?;
    if exists.is_none() {
        return Err(Error::NotFound(format!("objetivo {goal_id}")));
    }
    db.conn.execute(
        "INSERT INTO goal_contributions(goal_id, date, amount_cents, note) VALUES(?1, ?2, ?3, ?4)",
        params![goal_id, date.to_string(), amount_cents, note],
    )?;
    Ok(db.conn.last_insert_rowid())
}

pub fn delete_contribution(db: &Db, id: i64) -> Result<()> {
    db.conn.execute("DELETE FROM goal_contributions WHERE id = ?1", params![id])?;
    Ok(())
}

fn month_key(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

fn first_of_month(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap()
}

/// Meses completos entre dos fechas (redondeando hacia arriba, mínimo 0).
fn months_between(from: NaiveDate, to: NaiveDate) -> i64 {
    let m = (to.year() - from.year()) as i64 * 12 + to.month() as i64 - from.month() as i64;
    m.max(0)
}

pub fn progress(db: &Db, today: NaiveDate) -> Result<Vec<GoalProgress>> {
    let mut st = db.conn.prepare(
        "SELECT id, name, target_cents, monthly_plan_cents, target_date, template, template_params
         FROM goals ORDER BY id",
    )?;
    type Row = (i64, String, i64, i64, Option<String>, Option<String>, Option<String>);
    let goals: Vec<Row> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<std::result::Result<_, _>>()?;

    let mut out = Vec::new();
    for (id, name, target, plan, target_date, template, params_json) in goals {
        let mut cst = db.conn.prepare(
            "SELECT id, goal_id, date, amount_cents, note FROM goal_contributions WHERE goal_id = ?1 ORDER BY date, id",
        )?;
        let contributions: Vec<Contribution> = cst
            .query_map(params![id], |r| {
                let d: String = r.get(2)?;
                Ok(Contribution {
                    id: r.get(0)?,
                    goal_id: r.get(1)?,
                    date: NaiveDate::parse_from_str(&d, "%Y-%m-%d").unwrap_or(today),
                    amount_cents: r.get(3)?,
                    note: r.get(4)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let target_date = target_date.and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok());
        let template_params: Option<HouseParams> = params_json.map(|j| serde_json::from_str(&j)).transpose()?;
        out.push(compute(id, name, target, plan, target_date, template, template_params, contributions, today));
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn compute(
    id: i64,
    name: String,
    target: i64,
    plan: i64,
    target_date: Option<NaiveDate>,
    template: Option<String>,
    template_params: Option<HouseParams>,
    contributions: Vec<Contribution>,
    today: NaiveDate,
) -> GoalProgress {
    let contributed: i64 = contributions.iter().map(|c| c.amount_cents).sum();
    let remaining = (target - contributed).max(0);
    let percent = if target > 0 { contributed as f64 * 100.0 / target as f64 } else { 0.0 };

    // Media de los últimos 6 meses (incluido el actual).
    let six_ago = first_of_month(today).checked_sub_months(Months::new(5)).unwrap();
    let last6: i64 =
        contributions.iter().filter(|c| c.date >= six_ago && c.date <= today).map(|c| c.amount_cents).sum();
    let avg = last6 / 6;

    let (rate, basis) = if plan > 0 { (plan, "plan") } else { (avg, "media") };
    let months_remaining = if remaining == 0 {
        Some(0)
    } else if rate > 0 {
        Some(((remaining + rate - 1) / rate) as u32)
    } else {
        None
    };
    let projected_date = months_remaining.and_then(|m| today.checked_add_months(Months::new(m)));

    let (on_track, required) = match target_date {
        Some(td) => {
            let months_left = months_between(today, td);
            let required = if remaining == 0 {
                0
            } else if months_left == 0 {
                remaining
            } else {
                (remaining + months_left - 1) / months_left
            };
            let ok = remaining == 0 || projected_date.is_some_and(|p| p <= td);
            (Some(ok), Some(required))
        }
        None => (None, None),
    };

    let mut history = Vec::new();
    let mut acc = 0;
    for c in &contributions {
        acc += c.amount_cents;
        let k = month_key(c.date);
        match history.last_mut() {
            Some(MonthPoint { month, cumulative_cents }) if *month == k => *cumulative_cents = acc,
            _ => history.push(MonthPoint { month: k, cumulative_cents: acc }),
        }
    }

    GoalProgress {
        id,
        name,
        target_cents: target,
        monthly_plan_cents: plan,
        target_date,
        template,
        template_params,
        contributed_cents: contributed,
        remaining_cents: remaining,
        percent,
        avg_monthly_cents: avg,
        months_remaining,
        projected_date,
        projection_basis: basis.into(),
        on_track,
        required_monthly_cents: required,
        contributions,
        history,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::TEST_KEY;

    fn d(y: i32, m: u32, dd: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, dd).unwrap()
    }

    #[test]
    fn porcentaje_y_proyeccion() {
        let db = Db::open_in_memory(TEST_KEY).unwrap();
        let id = create_goal(
            &db,
            &GoalInput {
                name: "Fondo de emergencia".into(),
                target_cents: 600_000,
                monthly_plan_cents: 50_000,
                target_date: Some(d(2027, 6, 1)),
                template: None,
                template_params: None,
            },
        )
        .unwrap();
        add_contribution(&db, id, d(2026, 9, 1), 100_000, None).unwrap();
        add_contribution(&db, id, d(2026, 10, 1), 50_000, None).unwrap();
        add_contribution(&db, id, d(2026, 11, 1), 50_000, None).unwrap();
        let g = &progress(&db, d(2026, 11, 29)).unwrap()[0];
        assert_eq!(g.contributed_cents, 200_000);
        assert!((g.percent - 33.333).abs() < 0.01);
        assert_eq!(g.remaining_cents, 400_000);
        assert_eq!(g.months_remaining, Some(8));
        assert_eq!(g.projected_date, Some(d(2027, 7, 29)));
        assert_eq!(g.on_track, Some(false));
        assert_eq!(g.required_monthly_cents, Some(57_143));
        assert_eq!(g.history.len(), 3);
        assert_eq!(g.history[2].cumulative_cents, 200_000);
    }

    #[test]
    fn plantilla_casa() {
        let p = HouseParams { price_cents: 25_000_000, down_payment_pct: 20.0, costs_pct: 10.0 };
        assert_eq!(p.target_cents(), 7_500_000);
        let db = Db::open_in_memory(TEST_KEY).unwrap();
        create_goal(
            &db,
            &GoalInput {
                name: "Casa".into(),
                target_cents: 1,
                monthly_plan_cents: 0,
                target_date: None,
                template: Some("casa".into()),
                template_params: Some(p),
            },
        )
        .unwrap();
        let g = &progress(&db, d(2026, 11, 29)).unwrap()[0];
        assert_eq!(g.target_cents, 7_500_000);
        assert_eq!(g.months_remaining, None, "sin plan ni aportaciones no hay proyección");
        assert_eq!(g.on_track, None);
    }

    #[test]
    fn valida_entradas() {
        let db = Db::open_in_memory(TEST_KEY).unwrap();
        let bad = GoalInput {
            name: " ".into(),
            target_cents: 100,
            monthly_plan_cents: 0,
            target_date: None,
            template: None,
            template_params: None,
        };
        assert!(create_goal(&db, &bad).is_err());
        assert!(add_contribution(&db, 999, d(2026, 1, 1), 10, None).is_err());
    }
}
