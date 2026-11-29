//! Google: inicio de sesión OAuth ("Desktop app" con PKCE) y lectura del
//! .xlsx con la Drive API (`files.get?alt=media`), scope `drive.file` + Picker.
//!
//! STUB: hasta que exista el proyecto de Google Cloud y el cliente OAuth,
//! todas las llamadas devuelven `NotConfigured`. El refresh token irá al
//! Credential Manager de Windows, nunca a la BD ni a disco en claro.

use super::{DriveFileMeta, DriveFileSource};
use crate::{Error, Result};

/// Scope mínimo: la app solo ve el fichero elegido con el Picker.
pub const DRIVE_SCOPE: &str = "https://www.googleapis.com/auth/drive.file";

pub trait GoogleAuth {
    fn is_signed_in(&self) -> bool;
    /// Abre el navegador con el consentimiento y espera el redirect en loopback.
    fn sign_in(&self) -> Result<()>;
    fn sign_out(&self) -> Result<()>;
    fn access_token(&self) -> Result<String>;
}

#[derive(Debug, Default, Clone)]
pub struct GoogleStub;

impl GoogleAuth for GoogleStub {
    fn is_signed_in(&self) -> bool {
        false
    }
    fn sign_in(&self) -> Result<()> {
        Err(Error::NotConfigured("El inicio de sesión con Google"))
    }
    fn sign_out(&self) -> Result<()> {
        Ok(())
    }
    fn access_token(&self) -> Result<String> {
        Err(Error::NotConfigured("El inicio de sesión con Google"))
    }
}

/// Lector de Drive pendiente de implementar con `reqwest`:
/// - metadata: `GET /drive/v3/files/{id}?fields=id,name,modifiedTime,md5Checksum`
/// - download: `GET /drive/v3/files/{id}?alt=media` → bytes en memoria.
#[derive(Debug, Default, Clone)]
pub struct DriveStub;

impl DriveFileSource for DriveStub {
    fn metadata(&self, _file_id: &str) -> Result<DriveFileMeta> {
        Err(Error::NotConfigured("Google Drive"))
    }
    fn download(&self, _file_id: &str) -> Result<Vec<u8>> {
        Err(Error::NotConfigured("Google Drive"))
    }
}
