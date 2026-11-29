//! Trade Republic con pytr como sidecar (riesgos aceptados por Diego el
//! 29-11-2026; ver diseño, sección 0.3). STUB hasta empaquetar el sidecar.
//!
//! El sidecar es pytr empaquetado con PyInstaller. Rust lo lanza y lee JSON.
//! **Solo lectura**: cualquier comando fuera de la lista se bloquea aquí,
//! antes de lanzar el proceso.

use chrono::NaiveDate;

use super::{BrokerConnector, RemoteAccount, RemoteTransaction};
use crate::{Error, Result};

/// Comandos de pytr permitidos. Órdenes, planes de ahorro y alarmas no.
pub const ALLOWED_COMMANDS: &[&str] = &["login", "export_transactions", "portfolio", "dl_docs"];

pub fn check_command(cmd: &str) -> Result<()> {
    if ALLOWED_COMMANDS.contains(&cmd) {
        Ok(())
    } else {
        Err(Error::Integration(format!("comando de pytr bloqueado (solo lectura): {cmd}")))
    }
}

#[derive(Debug, Default, Clone)]
pub struct TradeRepublicStub;

impl BrokerConnector for TradeRepublicStub {
    fn provider(&self) -> &'static str {
        "trade_republic"
    }
    fn account(&self) -> Result<RemoteAccount> {
        Err(Error::NotConfigured("Trade Republic (sidecar pytr)"))
    }
    fn transactions(&self, _since: Option<NaiveDate>) -> Result<Vec<RemoteTransaction>> {
        Err(Error::NotConfigured("Trade Republic (sidecar pytr)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloquea_comandos_de_operativa() {
        assert!(check_command("export_transactions").is_ok());
        for bad in ["order", "savingsplan", "price_alarm", "buy", ""] {
            assert!(check_command(bad).is_err(), "{bad}");
        }
    }
}
