//! Interfaces de las integraciones externas.
//!
//! Las implementaciones reales (Google Drive, Enable Banking, Trade Republic
//! con pytr) quedan como *stubs* hasta que Diego cree las cuentas. La app
//! funciona igual con las implementaciones de ejemplo de [`crate::sample`].

pub mod enable_banking;
pub mod google;
pub mod trade_republic;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::Result;

/// Metadatos de un fichero de Drive para detectar cambios sin descargarlo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DriveFileMeta {
    pub id: String,
    pub name: String,
    pub modified_time: String,
    pub md5_checksum: Option<String>,
}

impl DriveFileMeta {
    pub fn fingerprint(&self) -> String {
        format!("{}|{}", self.modified_time, self.md5_checksum.as_deref().unwrap_or(""))
    }
}

/// Fuente del Excel de efectivo. Devuelve los bytes **en memoria**: nunca se
/// escribe el .xlsx en disco.
pub trait DriveFileSource {
    fn metadata(&self, file_id: &str) -> Result<DriveFileMeta>;
    fn download(&self, file_id: &str) -> Result<Vec<u8>>;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RemoteAccount {
    /// Identificador del proveedor (uid de Enable Banking, etc.).
    pub reference: String,
    /// Nombre visible: debe contener el banco ("Sabadell", "Santander").
    pub name: String,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RemoteTransaction {
    /// Id estable del proveedor (o hash si no lo hay).
    pub id: String,
    pub date: NaiveDate,
    pub amount_cents: i64,
    pub currency: String,
    pub description: String,
    pub counterparty: Option<String>,
}

/// Banco vía PSD2 (Sabadell y Santander por Enable Banking).
pub trait BankConnector {
    fn provider(&self) -> &'static str;
    fn accounts(&self) -> Result<Vec<RemoteAccount>>;
    fn transactions(&self, account: &RemoteAccount, since: Option<NaiveDate>) -> Result<Vec<RemoteTransaction>>;
}

/// Bróker (Trade Republic vía pytr, solo lectura).
pub trait BrokerConnector {
    fn provider(&self) -> &'static str;
    fn account(&self) -> Result<RemoteAccount>;
    fn transactions(&self, since: Option<NaiveDate>) -> Result<Vec<RemoteTransaction>>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationStatus {
    pub id: String,
    pub name: String,
    pub configured: bool,
    pub last_sync: Option<String>,
    pub last_error: Option<String>,
    /// Qué falta para activarla, en español.
    pub pending: Option<String>,
}
