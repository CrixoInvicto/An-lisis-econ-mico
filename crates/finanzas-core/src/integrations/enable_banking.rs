//! Sabadell y Santander por PSD2 con Enable Banking (modo restringido, uso
//! personal). STUB hasta que Diego cree la app en Enable Banking.
//!
//! Notas para la implementación real (ver diseño, sección 2.1):
//! - Autenticación de la app con JWT firmado con la clave privada RSA, que se
//!   guardará cifrada en el Credential Manager. Nunca en el repositorio.
//! - Redsys: una sola sesión activa por usuario y TPP; reautorizar con SCA
//!   cada 90-180 días.

use chrono::NaiveDate;

use super::{BankConnector, RemoteAccount, RemoteTransaction};
use crate::{Error, Result};

pub const BANKS: &[&str] = &["Banco Sabadell", "Banco Santander"];

#[derive(Debug, Default, Clone)]
pub struct EnableBankingStub;

impl BankConnector for EnableBankingStub {
    fn provider(&self) -> &'static str {
        "enable_banking"
    }
    fn accounts(&self) -> Result<Vec<RemoteAccount>> {
        Err(Error::NotConfigured("Enable Banking (Sabadell y Santander)"))
    }
    fn transactions(&self, _a: &RemoteAccount, _since: Option<NaiveDate>) -> Result<Vec<RemoteTransaction>> {
        Err(Error::NotConfigured("Enable Banking (Sabadell y Santander)"))
    }
}
