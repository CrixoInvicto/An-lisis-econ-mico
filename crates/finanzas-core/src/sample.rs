//! Datos de ejemplo **inventados** para probar la app sin cuentas externas.
//! No contienen ningún dato real.
//!
//! - Un .xlsx de efectivo generado en memoria con los mismos "defectos" que
//!   describe la sección 0.6 (separadores, totales, fechas sin año, vacías,
//!   imposibles y duplicados).
//! - Movimientos de Sabadell, Santander y Trade Republic con las mismas
//!   interfaces que usarán los conectores reales.

use chrono::{Datelike, Duration, Months, NaiveDate};
use rust_xlsxwriter::{Format, Workbook};

use crate::db::Db;
use crate::goals::{self, GoalInput, HouseParams};
use crate::integrations::{
    BankConnector, BrokerConnector, DriveFileMeta, DriveFileSource, RemoteAccount, RemoteTransaction,
};
use crate::sync::{self, ImportSummary};
use crate::{Error, Result};

pub const SAMPLE_TAG: &str = "sample";
pub const SAMPLE_FILE_ID: &str = "ejemplo-efectivo";

/// Generador pseudoaleatorio determinista (xorshift) para que el ejemplo sea reproducible.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[(self.next() % v.len() as u64) as usize]
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
}

#[derive(Debug, Clone)]
struct CashRow {
    concept: String,
    date: NaiveDate,
    amount_cents: i64,
    group: String,
    notes: Option<String>,
}

fn months_back(today: NaiveDate, n: u32) -> Vec<NaiveDate> {
    let start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap();
    (0..n).rev().map(|i| start.checked_sub_months(Months::new(i)).unwrap()).collect()
}

fn day(m: NaiveDate, d: i64, today: NaiveDate) -> Option<NaiveDate> {
    let date = m + Duration::days(d - 1);
    (date.month() == m.month() && date <= today).then_some(date)
}

/// Movimientos de efectivo inventados (24 meses).
fn cash_rows(today: NaiveDate) -> Vec<CashRow> {
    let mut rng = Rng(0x5eed_cafe);
    let mut rows = Vec::new();
    let small = ["Pan", "Café", "Mercadillo", "Churros", "Prensa", "Lotería", "Fruta"];
    for m in months_back(today, 24) {
        let mut month_rows = Vec::new();
        for _ in 0..rng.range(4, 8) {
            if let Some(d) = day(m, rng.range(1, 28), today) {
                month_rows.push(CashRow {
                    concept: rng.pick(&small).to_string(),
                    date: d,
                    amount_cents: -rng.range(120, 1800),
                    group: "Cash".into(),
                    notes: None,
                });
            }
        }
        if let Some(d) = day(m, rng.range(3, 25), today) {
            month_rows.push(CashRow {
                concept: "Repostaje".into(),
                date: d,
                amount_cents: -rng.range(3500, 6500),
                group: "Gasolina".into(),
                notes: None,
            });
        }
        if rng.chance(30) {
            if let Some(d) = day(m, rng.range(1, 28), today) {
                month_rows.push(CashRow {
                    concept: "Camiseta".into(),
                    date: d,
                    amount_cents: -rng.range(1500, 4500),
                    group: "Ropa".into(),
                    notes: None,
                });
            }
        }
        if rng.chance(12) {
            if let Some(d) = day(m, rng.range(1, 28), today) {
                month_rows.push(CashRow {
                    concept: "Cambio de aceite".into(),
                    date: d,
                    amount_cents: -rng.range(6000, 14000),
                    group: "Taller".into(),
                    notes: Some("Taller ejemplo".into()),
                });
            }
        }
        if rng.chance(25) {
            if let Some(d) = day(m, rng.range(1, 28), today) {
                month_rows.push(CashRow {
                    concept: "Sesión".into(),
                    date: d,
                    amount_cents: -4000,
                    group: "Fisio".into(),
                    notes: None,
                });
            }
        }
        if let Some(d) = day(m, 2, today) {
            month_rows.push(CashRow {
                concept: "Paga".into(),
                date: d,
                amount_cents: 30000,
                group: "Paga".into(),
                notes: None,
            });
        }
        if rng.chance(40) {
            if let Some(d) = day(m, rng.range(1, 10), today) {
                month_rows.push(CashRow {
                    concept: "Cajero".into(),
                    date: d,
                    amount_cents: 10000,
                    group: "Banco".into(),
                    notes: Some("Retirada".into()),
                });
            }
        }
        // Ingreso de efectivo en Sabadell (grupo "Banco", negativo).
        if let Some(d) = day(m, rng.range(15, 27), today) {
            month_rows.push(CashRow {
                concept: "Ingreso en cuenta".into(),
                date: d,
                amount_cents: -rng.range(10, 30) * 1000,
                group: "Banco".into(),
                notes: None,
            });
        }
        month_rows.sort_by_key(|r| r.date);
        rows.extend(month_rows);
    }
    rows
}

/// .xlsx de efectivo inventado, generado en memoria, con los defectos reales.
pub fn sample_xlsx(today: NaiveDate) -> Result<Vec<u8>> {
    let x = |e: rust_xlsxwriter::XlsxError| Error::Excel(e.to_string());
    let rows = cash_rows(today);
    let mut wb = Workbook::new();
    let date_fmt = Format::new().set_num_format("dd/mm/yyyy");
    let money = Format::new().set_num_format("#,##0.00 €");
    let ws = wb.add_worksheet().set_name("Hoja1").map_err(x)?;
    let total: i64 = rows.iter().map(|r| r.amount_cents).sum();
    // Fila 1: total suelto encima de la cabecera.
    ws.write_number_with_format(0, 2, total as f64 / 100.0, &money).map_err(x)?;
    for (c, h) in ["Concepto", "Fecha", "Importe", "Grupo", "Notas"].iter().enumerate() {
        ws.write_string(1, c as u16, *h).map_err(x)?;
    }
    let base = NaiveDate::from_ymd_opt(1899, 12, 30).unwrap();
    let mut r: u32 = 2;
    let mut current_year = None;
    let mut rng = Rng(0xfeed_beef);
    for (i, row) in rows.iter().enumerate() {
        if current_year != Some(row.date.year()) {
            current_year = Some(row.date.year());
            ws.write_string(r, 0, format!("{},-----", row.date.year())).map_err(x)?;
            r += 1;
        }
        ws.write_string(r, 0, &row.concept).map_err(x)?;
        let roll = rng.next() % 100;
        let prev_same_day = i > 0 && rows[i - 1].date == row.date;
        if prev_same_day && roll < 50 {
            // Fecha vacía: hereda la anterior.
        } else if roll < 20 {
            ws.write_string(r, 1, format!("{}/{}", row.date.day(), row.date.month())).map_err(x)?;
        } else {
            let serial = (row.date - base).num_days() as f64;
            ws.write_number_with_format(r, 1, serial, &date_fmt).map_err(x)?;
        }
        ws.write_number_with_format(r, 2, row.amount_cents as f64 / 100.0, &money).map_err(x)?;
        ws.write_string(r, 3, &row.group).map_err(x)?;
        if let Some(n) = &row.notes {
            ws.write_string(r, 4, n).map_err(x)?;
        }
        r += 1;
        // Duplicado intencionado de vez en cuando.
        if row.group == "Cash" && roll > 95 {
            ws.write_string(r, 0, &row.concept).map_err(x)?;
            ws.write_number_with_format(r, 2, row.amount_cents as f64 / 100.0, &money).map_err(x)?;
            ws.write_string(r, 3, &row.group).map_err(x)?;
            r += 1;
        }
        // Total intermedio a mitad del fichero.
        if i == rows.len() / 2 {
            ws.write_number_with_format(r, 2, total as f64 / 200.0, &money).map_err(x)?;
            r += 1;
        }
    }
    // Una fila con fecha errónea (va a "Revisar").
    ws.write_string(r, 0, "Pago antiguo").map_err(x)?;
    ws.write_number(r, 1, 1955.0).map_err(x)?;
    ws.write_number_with_format(r, 2, -12.0, &money).map_err(x)?;
    ws.write_string(r, 3, "Cash").map_err(x)?;
    wb.save_to_buffer().map_err(x)
}

/// Drive de ejemplo: sirve el .xlsx inventado desde memoria.
pub struct SampleDrive {
    pub today: NaiveDate,
}

impl DriveFileSource for SampleDrive {
    fn metadata(&self, file_id: &str) -> Result<DriveFileMeta> {
        Ok(DriveFileMeta {
            id: file_id.into(),
            name: "Efectivo (ejemplo).xlsx".into(),
            modified_time: format!("{}T00:00:00Z", self.today),
            md5_checksum: None,
        })
    }
    fn download(&self, _file_id: &str) -> Result<Vec<u8>> {
        sample_xlsx(self.today)
    }
}

fn rt(id: String, date: NaiveDate, cents: i64, desc: &str) -> RemoteTransaction {
    RemoteTransaction {
        id,
        date,
        amount_cents: cents,
        currency: "EUR".into(),
        description: desc.into(),
        counterparty: None,
    }
}

/// Bancos de ejemplo (Sabadell y Santander).
pub struct SampleBanks {
    pub today: NaiveDate,
}

impl BankConnector for SampleBanks {
    fn provider(&self) -> &'static str {
        "enable_banking"
    }
    fn accounts(&self) -> Result<Vec<RemoteAccount>> {
        Ok(vec![
            RemoteAccount { reference: "sab".into(), name: "Sabadell (ejemplo)".into(), currency: "EUR".into() },
            RemoteAccount { reference: "san".into(), name: "Santander (ejemplo)".into(), currency: "EUR".into() },
        ])
    }
    fn transactions(&self, a: &RemoteAccount, _since: Option<NaiveDate>) -> Result<Vec<RemoteTransaction>> {
        let today = self.today;
        let mut out = Vec::new();
        let mut rng = Rng(if a.reference == "sab" { 0xabad_1dea } else { 0x0dd_ba11 });
        let mut n = 0;
        let mut id = |p: &str| {
            n += 1;
            format!("{}-{p}-{n}", a.reference)
        };
        if a.reference == "sab" {
            out.push(rt(id("saldo"), months_back(today, 24)[0], 350_000, "Saldo inicial"));
            for m in months_back(today, 24) {
                let push = |out: &mut Vec<_>, idv: String, d: i64, c: i64, s: &str| {
                    if let Some(date) = day(m, d, today) {
                        out.push(rt(idv, date, c, s));
                    }
                };
                push(&mut out, id("nom"), 1, rng.range(185_000, 192_000), "NOMINA EMPRESA EJEMPLO SL");
                push(&mut out, id("alq"), 3, -65_000, "TRANSFERENCIA ALQUILER PISO");
                push(&mut out, id("luz"), 8, -rng.range(4_000, 9_000), "IBERDROLA RECIBO");
                push(&mut out, id("tr"), 5, -30_000, "TRANSFERENCIA A TRADE REPUBLIC");
                push(&mut out, id("san"), 19, -30_000, "TRASPASO A SANTANDER");
                for _ in 0..rng.range(3, 6) {
                    let d = rng.range(1, 28);
                    let c = -rng.range(1_500, 9_000);
                    push(&mut out, id("merc"), d, c, "COMPRA TARJ. MERCADONA");
                }
                for _ in 0..2 {
                    let d = rng.range(1, 28);
                    let c = -rng.range(4_000, 7_000);
                    push(&mut out, id("rep"), d, c, "COMPRA TARJ. REPSOL ESTACION");
                }
                push(&mut out, id("net"), 12, -1_399, "NETFLIX.COM");
                push(&mut out, id("spo"), 14, -1_099, "SPOTIFY");
            }
            // Ingresos de efectivo que corresponden al grupo "Banco" del Excel.
            for c in cash_rows(today).iter().filter(|r| r.group == "Banco" && r.amount_cents < 0) {
                let date = (c.date + Duration::days(1)).min(today);
                out.push(rt(id("efe"), date, -c.amount_cents, "INGRESO EFECTIVO CAJERO"));
            }
        } else {
            out.push(rt(id("saldo"), months_back(today, 24)[0], 80_000, "Saldo inicial"));
            for m in months_back(today, 24) {
                let opts: [(&str, i64, i64); 7] = [
                    ("RESTAURANTE LA PLAZA", 2_000, 6_000),
                    ("GLOVO PEDIDO", 1_500, 3_000),
                    ("ZARA ONLINE", 2_500, 8_000),
                    ("CINE YELMO", 900, 2_000),
                    ("FARMACIA CENTRAL", 500, 3_000),
                    ("LIBRERIA PAPEL", 1_000, 4_000),
                    ("BAR EL RINCON", 300, 2_500),
                ];
                for _ in 0..rng.range(4, 9) {
                    let (s, lo, hi) = *rng.pick(&opts);
                    if let Some(date) = day(m, rng.range(1, 28), today) {
                        out.push(rt(id("tarj"), date, -rng.range(lo, hi), s));
                    }
                }
                if rng.chance(50) {
                    if let Some(date) = day(m, rng.range(1, 28), today) {
                        out.push(rt(id("biz"), date, rng.range(1_000, 4_000), "BIZUM DE AMIGO EJEMPLO"));
                    }
                }
                if let Some(date) = day(m, 20, today) {
                    out.push(rt(id("tras"), date, 30_000, "TRASPASO DESDE SABADELL"));
                }
            }
            // Retiradas de cajero ("Banco" positivo en el Excel) hechas con Santander.
            for c in cash_rows(today).iter().filter(|r| r.group == "Banco" && r.amount_cents > 0) {
                out.push(rt(id("caj"), c.date, -c.amount_cents, "RETIRADA EFECTIVO CAJERO"));
            }
        }
        Ok(out)
    }
}

/// Trade Republic de ejemplo (solo la cuenta de efectivo del bróker).
pub struct SampleBroker {
    pub today: NaiveDate,
}

impl BrokerConnector for SampleBroker {
    fn provider(&self) -> &'static str {
        "trade_republic"
    }
    fn account(&self) -> Result<RemoteAccount> {
        Ok(RemoteAccount { reference: "tr".into(), name: "Trade Republic (ejemplo)".into(), currency: "EUR".into() })
    }
    fn transactions(&self, _since: Option<NaiveDate>) -> Result<Vec<RemoteTransaction>> {
        let mut out = Vec::new();
        for (i, m) in months_back(self.today, 24).into_iter().enumerate() {
            if let Some(d) = day(m, 6, self.today) {
                out.push(rt(format!("tr-dep-{i}"), d, 30_000, "Ingreso desde Sabadell (Trade Republic)"));
            }
            if let Some(d) = day(m, 28, self.today) {
                out.push(rt(format!("tr-int-{i}"), d, 150 + i as i64 * 12, "Intereses"));
            }
        }
        Ok(out)
    }
}

/// Carga todos los datos de ejemplo y unos objetivos de muestra.
pub fn load_sample(db: &Db, today: NaiveDate) -> Result<Vec<ImportSummary>> {
    let mut out = Vec::new();
    out.push(sync::sync_bank(db, &SampleBanks { today }, SAMPLE_TAG, None)?);
    out.push(sync::sync_broker(db, &SampleBroker { today }, SAMPLE_TAG, None)?);
    let drive = SampleDrive { today };
    out.push(sync::sync_excel(db, &drive, SAMPLE_FILE_ID, SAMPLE_TAG, "Efectivo (ejemplo)", today, true)?);

    if goals::progress(db, today)?.is_empty() {
        let casa = goals::create_goal(
            db,
            &GoalInput {
                name: "Entrada de la casa".into(),
                target_cents: 0,
                monthly_plan_cents: 60_000,
                target_date: today.checked_add_months(Months::new(48)),
                template: Some("casa".into()),
                template_params: Some(HouseParams { price_cents: 22_000_000, down_payment_pct: 20.0, costs_pct: 10.0 }),
            },
        )?;
        let fondo = goals::create_goal(
            db,
            &GoalInput {
                name: "Fondo de emergencia".into(),
                target_cents: 900_000,
                monthly_plan_cents: 25_000,
                target_date: today.checked_add_months(Months::new(12)),
                template: None,
                template_params: None,
            },
        )?;
        for (i, m) in months_back(today, 14).into_iter().enumerate() {
            goals::add_contribution(db, casa, m + Duration::days(4), 55_000 + (i as i64 % 3) * 5_000, None)?;
            if i >= 6 {
                goals::add_contribution(db, fondo, m + Duration::days(9), 30_000, None)?;
            }
        }
    }
    Ok(out)
}

/// Borra las cuentas de ejemplo (y sus movimientos).
pub fn clear_sample(db: &Db) -> Result<()> {
    db.conn.execute("DELETE FROM accounts WHERE source = ?1", [SAMPLE_TAG])?;
    db.conn.execute("DELETE FROM sync_state WHERE source LIKE ?1", [format!("{SAMPLE_TAG}:%")])?;
    Ok(())
}
