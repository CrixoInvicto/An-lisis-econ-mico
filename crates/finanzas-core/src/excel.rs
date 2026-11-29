//! Importador del Excel de efectivo (sección 0.6 del diseño).
//!
//! Lee el .xlsx **desde un buffer en memoria** (nunca desde disco) y aplica
//! las reglas de limpieza: separadores de año, totales sueltos, fechas sin
//! año, fechas vacías, fechas imposibles y duplicados intencionados.

use std::io::Cursor;

use calamine::{open_workbook_from_rs, Data, Reader, Xlsx};
use chrono::{Datelike, Duration, NaiveDate};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::ExcelConfig;
use crate::text::normalize;
use crate::{Error, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParsedRow {
    /// Fila del Excel (1 = primera fila).
    pub row: usize,
    pub date: Option<NaiveDate>,
    pub date_estimated: bool,
    pub amount_cents: i64,
    pub concept: String,
    pub group: Option<String>,
    pub notes: Option<String>,
    pub needs_review: bool,
    pub review_reason: Option<String>,
    /// Número de fila + hash del contenido: identidad estable sin deduplicar.
    pub external_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkippedRow {
    pub row: usize,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParsedSheet {
    pub sheet: String,
    pub rows: Vec<ParsedRow>,
    pub skipped: Vec<SkippedRow>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct Columns {
    concept: usize,
    date: usize,
    amount: usize,
    group: Option<usize>,
    notes: Option<usize>,
}

/// Orden por defecto si no se encuentra la cabecera: Concepto, Fecha, Importe, Grupo, Notas.
const DEFAULT_COLUMNS: Columns = Columns { concept: 0, date: 1, amount: 2, group: Some(3), notes: Some(4) };

fn header_kind(cell: &str) -> Option<&'static str> {
    let n = normalize(cell);
    let n = n.trim_matches(|c: char| !c.is_alphanumeric());
    match n {
        "concepto" | "descripcion" | "detalle" => Some("concept"),
        "fecha" | "dia" => Some("date"),
        "importe" | "cantidad" | "euros" | "eur" | "valor" => Some("amount"),
        "grupo" | "categoria" | "grupo / categoria" | "grupo/categoria" | "tipo" => Some("group"),
        "notas" | "nota" | "observaciones" | "comentarios" => Some("notes"),
        _ => None,
    }
}

fn detect_columns(rows: &[Vec<Data>]) -> Option<(usize, Columns)> {
    for (i, row) in rows.iter().enumerate().take(15) {
        let mut c = (None, None, None, None, None);
        for (j, cell) in row.iter().enumerate() {
            if let Data::String(s) = cell {
                match header_kind(s) {
                    Some("concept") => c.0 = c.0.or(Some(j)),
                    Some("date") => c.1 = c.1.or(Some(j)),
                    Some("amount") => c.2 = c.2.or(Some(j)),
                    Some("group") => c.3 = c.3.or(Some(j)),
                    Some("notes") => c.4 = c.4.or(Some(j)),
                    _ => {}
                }
            }
        }
        if let (Some(concept), Some(date), Some(amount)) = (c.0, c.1, c.2) {
            return Some((i, Columns { concept, date, amount, group: c.3, notes: c.4 }));
        }
    }
    None
}

fn cell(row: &[Data], idx: usize) -> &Data {
    row.get(idx).unwrap_or(&Data::Empty)
}

fn cell_text(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) => {
            if f.fract() == 0.0 {
                format!("{}", *f as i64)
            } else {
                f.to_string()
            }
        }
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => dt.as_f64().to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(e) => format!("#{e:?}"),
    }
}

fn opt_text(d: &Data) -> Option<String> {
    let t = cell_text(d);
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

/// Convierte texto de importe a céntimos. Acepta "1.234,56", "-12,5", "12.50 €".
pub fn parse_amount_text(s: &str) -> Option<i64> {
    let cleaned: String = s.chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | '+')).collect();
    if cleaned.is_empty() || !cleaned.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let normalized = if cleaned.contains(',') { cleaned.replace('.', "").replace(',', ".") } else { cleaned };
    normalized.parse::<f64>().ok().map(|f| (f * 100.0).round() as i64)
}

fn parse_amount(d: &Data) -> Option<i64> {
    match d {
        Data::Float(f) => Some((f * 100.0).round() as i64),
        Data::Int(i) => Some(i * 100),
        Data::String(s) => parse_amount_text(s),
        _ => None,
    }
}

fn excel_serial_to_date(serial: f64) -> Option<NaiveDate> {
    if !(1.0..2_958_466.0).contains(&serial) {
        return None;
    }
    NaiveDate::from_ymd_opt(1899, 12, 30)?.checked_add_signed(Duration::days(serial.floor() as i64))
}

#[derive(Debug, PartialEq)]
enum RawDate {
    Empty,
    Full(NaiveDate),
    /// Día y mes sin año ("13/6").
    Partial(u32, u32),
    Invalid(String),
}

fn parse_date_cell(d: &Data, min_year: i32) -> RawDate {
    match d {
        Data::Empty => RawDate::Empty,
        Data::DateTime(dt) => match excel_serial_to_date(dt.as_f64()) {
            Some(date) => RawDate::Full(date),
            None => RawDate::Invalid(cell_text(d)),
        },
        Data::Float(_) | Data::Int(_) => {
            let v = match d {
                Data::Float(f) => *f,
                Data::Int(i) => *i as f64,
                _ => unreachable!(),
            };
            // Un número suelto en la columna fecha: si parece un serial de
            // Excel razonable se acepta; un "1955" se trata como erróneo.
            let min_serial = NaiveDate::from_ymd_opt(min_year, 1, 1)
                .map(|m| (m - NaiveDate::from_ymd_opt(1899, 12, 30).unwrap()).num_days() as f64)
                .unwrap_or(36526.0);
            if v >= min_serial {
                excel_serial_to_date(v).map(RawDate::Full).unwrap_or(RawDate::Invalid(cell_text(d)))
            } else {
                RawDate::Invalid(cell_text(d))
            }
        }
        Data::String(s) | Data::DateTimeIso(s) => parse_date_text(s),
        other => RawDate::Invalid(cell_text(other)),
    }
}

fn parse_date_text(s: &str) -> RawDate {
    let s = s.trim();
    if s.is_empty() {
        return RawDate::Empty;
    }
    if let Ok(d) = NaiveDate::parse_from_str(s.get(..10).unwrap_or(s), "%Y-%m-%d") {
        return RawDate::Full(d);
    }
    let parts: Vec<&str> = s.split(['/', '-', '.']).map(str::trim).collect();
    let num = |p: &str| p.parse::<u32>().ok();
    match parts.as_slice() {
        [d, m] => match (num(d), num(m)) {
            (Some(d), Some(m)) if (1..=31).contains(&d) && (1..=12).contains(&m) => RawDate::Partial(d, m),
            _ => RawDate::Invalid(s.into()),
        },
        [d, m, y] => match (num(d), num(m), y.parse::<i32>().ok()) {
            (Some(d), Some(m), Some(y)) => {
                let y = if y < 100 { 2000 + y } else { y };
                NaiveDate::from_ymd_opt(y, m, d).map(RawDate::Full).unwrap_or(RawDate::Invalid(s.into()))
            }
            _ => RawDate::Invalid(s.into()),
        },
        _ => RawDate::Invalid(s.into()),
    }
}

fn content_hash(parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p.as_bytes());
        h.update([0x1f]);
    }
    hex::encode(&h.finalize()[..6])
}

/// Lee un .xlsx desde memoria y aplica las reglas de limpieza.
pub fn parse_xlsx(bytes: &[u8], cfg: &ExcelConfig, today: NaiveDate) -> Result<ParsedSheet> {
    let mut wb: Xlsx<_> =
        open_workbook_from_rs(Cursor::new(bytes)).map_err(|e: calamine::XlsxError| Error::Excel(e.to_string()))?;
    let names = wb.sheet_names().to_vec();
    let sheet = if names.iter().any(|n| n == &cfg.sheet_name) {
        cfg.sheet_name.clone()
    } else {
        names.first().cloned().ok_or_else(|| Error::Excel("el libro no tiene hojas".into()))?
    };
    let range = wb.worksheet_range(&sheet).map_err(|e| Error::Excel(e.to_string()))?;
    let start_row = range.start().map(|(r, _)| r as usize).unwrap_or(0);
    let start_col = range.start().map(|(_, c)| c as usize).unwrap_or(0);
    // Normaliza a filas que empiezan en la columna A.
    let rows: Vec<Vec<Data>> = range
        .rows()
        .map(|r| {
            let mut v = vec![Data::Empty; start_col];
            v.extend(r.iter().cloned());
            v
        })
        .collect();
    parse_rows(&rows, start_row, cfg, today, sheet)
}

fn parse_rows(
    rows: &[Vec<Data>],
    start_row: usize,
    cfg: &ExcelConfig,
    today: NaiveDate,
    sheet: String,
) -> Result<ParsedSheet> {
    let mut out = ParsedSheet { sheet, ..Default::default() };
    let (header_idx, cols) = match detect_columns(rows) {
        Some((i, c)) => (Some(i), c),
        None => {
            out.warnings
                .push("No se encontró la cabecera (Concepto, Fecha, Importe…). Se usa el orden por defecto.".into());
            (None, DEFAULT_COLUMNS)
        }
    };
    let separator = Regex::new(r"^\s*((?:19|20)\d{2})\s*[,;.:]?\s*-{2,}\s*$").unwrap();

    let mut year: Option<i32> = None;
    let mut last_month: Option<u32> = None;
    let mut last_date: Option<NaiveDate> = None;

    for (i, row) in rows.iter().enumerate() {
        let excel_row = start_row + i + 1;
        if Some(i) == header_idx {
            continue;
        }
        if header_idx.is_some_and(|h| i < h) {
            out.skipped.push(SkippedRow { row: excel_row, reason: "encima de la cabecera (total suelto)".into() });
            continue;
        }
        if row.iter().all(|c| matches!(c, Data::Empty) || cell_text(c).is_empty()) {
            continue;
        }

        // Separador de año tipo "2019,-----" en cualquier celda de texto.
        if let Some(y) = row.iter().find_map(|c| match c {
            Data::String(s) => separator.captures(s).and_then(|cap| cap[1].parse::<i32>().ok()),
            _ => None,
        }) {
            year = Some(y);
            last_month = None;
            out.skipped.push(SkippedRow { row: excel_row, reason: format!("separador de año {y}") });
            continue;
        }

        let concept = cell_text(cell(row, cols.concept));
        let group = cols.group.and_then(|g| opt_text(cell(row, g)));
        let notes = cols.notes.and_then(|n| opt_text(cell(row, n)));
        let date_cell = cell(row, cols.date);
        let amount_cell = cell(row, cols.amount);
        let amount = parse_amount(amount_cell);

        // Total suelto: solo hay un número, sin concepto, grupo ni fecha.
        if concept.is_empty() && group.is_none() && matches!(date_cell, Data::Empty) {
            out.skipped.push(SkippedRow { row: excel_row, reason: "total suelto".into() });
            continue;
        }

        let mut review: Vec<String> = Vec::new();
        let mut date = None;
        let mut estimated = false;

        match parse_date_cell(date_cell, cfg.min_year) {
            RawDate::Full(d) => {
                if d.year() < cfg.min_year || d > today {
                    review.push(format!("fecha imposible ({})", d.format("%d/%m/%Y")));
                } else {
                    date = Some(d);
                }
            }
            RawDate::Partial(d, m) => match year {
                Some(y0) => {
                    let mut y = y0;
                    if last_month.is_some_and(|lm| m < lm) {
                        y += 1;
                    }
                    match NaiveDate::from_ymd_opt(y, m, d) {
                        Some(full) if full <= today => date = Some(full),
                        Some(full) => review.push(format!("fecha futura ({})", full.format("%d/%m/%Y"))),
                        None => review.push(format!("fecha no válida ({d}/{m})")),
                    }
                }
                None => review.push(format!("fecha sin año y sin contexto ({d}/{m})")),
            },
            RawDate::Empty => match last_date {
                Some(prev) => {
                    date = Some(prev);
                    estimated = true;
                }
                None => review.push("fecha vacía sin fila anterior".into()),
            },
            RawDate::Invalid(raw) => review.push(format!("fecha no válida ({raw})")),
        }

        if let Some(d) = date {
            if !estimated {
                year = Some(d.year());
                last_month = Some(d.month());
            }
            last_date = Some(d);
        }

        let amount_cents = match amount {
            Some(a) => a,
            None => {
                review.push(format!("importe no válido ({})", cell_text(amount_cell)));
                0
            }
        };

        let hash = content_hash(&[
            &concept,
            &cell_text(date_cell),
            &cell_text(amount_cell),
            group.as_deref().unwrap_or(""),
            notes.as_deref().unwrap_or(""),
        ]);
        out.rows.push(ParsedRow {
            row: excel_row,
            date,
            date_estimated: estimated,
            amount_cents,
            concept,
            group,
            notes,
            needs_review: !review.is_empty(),
            review_reason: if review.is_empty() { None } else { Some(review.join("; ")) },
            external_id: format!("r{excel_row}-{hash}"),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Data {
        Data::String(v.into())
    }
    fn f(v: f64) -> Data {
        Data::Float(v)
    }
    const E: Data = Data::Empty;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
    }

    fn parse(rows: Vec<Vec<Data>>) -> ParsedSheet {
        parse_rows(&rows, 0, &ExcelConfig::default(), today(), "Hoja1".into()).unwrap()
    }

    fn d(y: i32, m: u32, dd: u32) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(y, m, dd)
    }

    #[test]
    fn aplica_reglas_de_limpieza() {
        let p = parse(vec![
            vec![E, E, f(1234.5)], // total en cabecera
            vec![s("Concepto"), s("Fecha"), s("Importe"), s("Grupo"), s("Notas")],
            vec![s("2025,-----")],                                   // separador
            vec![s("Gasolina"), s("13/6"), f(-40.0), s("Gasolina")], // sin año -> 2025
            vec![s("Pan"), E, f(-1.2), s("Cash")],                   // vacía -> hereda
            vec![s("Pan"), E, f(-1.2), s("Cash")],                   // duplicado intencionado
            vec![s("Regalo"), s("2/1"), f(20.0), s("Paga")],         // mes retrocede -> 2026
            vec![E, E, f(-41.2)],                                    // total intermedio
            vec![s("Error"), f(1955.0), f(-3.0), s("Cash")],         // imposible -> revisar
            vec![s("Futuro"), s("01/01/2027"), f(-3.0)],             // futura -> revisar
            vec![s("2026 -----")],
            vec![s("Ingreso"), s("05/03/2026"), s("-200,00"), s("Banco"), s("Sabadell")],
        ]);
        assert_eq!(p.rows.len(), 7, "{:#?}", p.rows);
        assert_eq!(p.rows[0].date, d(2025, 6, 13));
        assert_eq!(p.rows[1].date, d(2025, 6, 13));
        assert!(p.rows[1].date_estimated);
        assert_eq!(p.rows[1], ParsedRow { row: 5, external_id: p.rows[1].external_id.clone(), ..p.rows[2].clone() });
        assert_ne!(p.rows[1].external_id, p.rows[2].external_id, "duplicados no se fusionan");
        assert_eq!(p.rows[3].date, d(2026, 1, 2));
        assert!(p.rows[4].needs_review);
        assert!(p.rows[4].date.is_none());
        assert!(p.rows[5].needs_review);
        assert_eq!(p.rows[6].amount_cents, -20000);
        assert_eq!(p.rows[6].notes.as_deref(), Some("Sabadell"));
        assert_eq!(p.skipped.iter().filter(|s| s.reason.contains("total")).count(), 2);
        assert_eq!(p.skipped.iter().filter(|s| s.reason.contains("separador")).count(), 2);
    }

    #[test]
    fn importes_en_texto() {
        assert_eq!(parse_amount_text("1.234,56 €"), Some(123456));
        assert_eq!(parse_amount_text("-12,5"), Some(-1250));
        assert_eq!(parse_amount_text("12.50"), Some(1250));
        assert_eq!(parse_amount_text("abc"), None);
    }

    #[test]
    fn sin_cabecera_usa_orden_por_defecto() {
        let p = parse(vec![vec![s("Café"), s("01/02/2026"), f(-1.5), s("Cash")]]);
        assert_eq!(p.warnings.len(), 1);
        assert_eq!(p.rows[0].amount_cents, -150);
    }

    #[test]
    fn sin_contexto_de_anio_va_a_revisar() {
        let p = parse(vec![vec![s("Concepto"), s("Fecha"), s("Importe")], vec![s("Algo"), s("3/4"), f(-1.0)]]);
        assert!(p.rows[0].needs_review);
    }
}
