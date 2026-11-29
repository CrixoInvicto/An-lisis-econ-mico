use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Tipo de movimiento a efectos de gasto/ingreso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TxKind {
    Expense,
    Income,
    /// Traspaso entre cuentas propias: no cuenta como gasto ni ingreso.
    InternalTransfer,
}

impl TxKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            TxKind::Expense => "expense",
            TxKind::Income => "income",
            TxKind::InternalTransfer => "internal_transfer",
        }
    }
    pub fn parse(s: &str) -> TxKind {
        match s {
            "income" => TxKind::Income,
            "internal_transfer" => TxKind::InternalTransfer,
            _ => TxKind::Expense,
        }
    }
    pub fn from_amount(cents: i64) -> TxKind {
        if cents >= 0 {
            TxKind::Income
        } else {
            TxKind::Expense
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Cash,
    Bank,
    Broker,
}

impl AccountKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountKind::Cash => "cash",
            AccountKind::Bank => "bank",
            AccountKind::Broker => "broker",
        }
    }
    pub fn parse(s: &str) -> AccountKind {
        match s {
            "bank" => AccountKind::Bank,
            "broker" => AccountKind::Broker,
            _ => AccountKind::Cash,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub kind: AccountKind,
    /// Origen de los datos: "excel_drive", "enable_banking", "trade_republic", "sample".
    pub source: String,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    /// "expense", "income" o "transfer".
    pub kind: String,
    pub color: Option<String>,
}

/// Movimiento ya normalizado, listo para guardar.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewTransaction {
    pub account_id: i64,
    /// Identidad estable dentro de su origen (para reimportar sin duplicar).
    pub external_id: String,
    pub date: Option<NaiveDate>,
    pub date_estimated: bool,
    pub amount_cents: i64,
    pub currency: String,
    pub concept: String,
    /// Grupo/categoría tal como venía en el origen (p. ej. columna "Grupo" del Excel).
    pub source_group: Option<String>,
    pub notes: Option<String>,
    pub needs_review: bool,
    pub review_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: i64,
    pub account_id: i64,
    pub account_name: String,
    pub external_id: String,
    pub date: Option<NaiveDate>,
    pub date_estimated: bool,
    pub amount_cents: i64,
    pub currency: String,
    pub concept: String,
    pub source_group: Option<String>,
    pub notes: Option<String>,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub kind: TxKind,
    /// "rule", "group_map", "cash_rule", "manual" o None.
    pub category_source: Option<String>,
    pub needs_review: bool,
    pub review_reason: Option<String>,
    pub transfer_link_id: Option<i64>,
    /// Sugerencia por concepto para el efectivo sin detalle ("Cash").
    pub suggested_category_id: Option<i64>,
    pub suggested_category_name: Option<String>,
}
