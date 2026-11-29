//! Clave de la base de datos en el Credential Manager de Windows (DPAPI).
//!
//! Se genera al primer arranque (32 bytes aleatorios del sistema) y nunca se
//! escribe en disco en claro en la versión de release.

use std::path::Path;

const SERVICE: &str = "app.finanzas.personales";
const DB_KEY_USER: &str = "db-key";

fn new_key() -> Result<String, String> {
    let mut buf = [0u8; 32];
    getrandom::getrandom(&mut buf).map_err(|e| e.to_string())?;
    Ok(hex::encode(buf))
}

fn from_keyring() -> Result<String, String> {
    let entry = keyring::Entry::new(SERVICE, DB_KEY_USER).map_err(|e| e.to_string())?;
    match entry.get_password() {
        Ok(k) => Ok(k),
        Err(keyring::Error::NoEntry) => {
            let key = new_key()?;
            entry.set_password(&key).map_err(|e| e.to_string())?;
            // Comprueba que el almacén la ha guardado de verdad: si no, la BD
            // quedaría cifrada con una clave perdida.
            match entry.get_password() {
                Ok(k) if k == key => Ok(key),
                _ => Err("el almacén de credenciales no conserva la clave".into()),
            }
        }
        Err(e) => Err(format!("no se pudo leer la clave del almacén de credenciales: {e}")),
    }
}

pub fn db_key(_app_dir: &Path) -> Result<String, String> {
    match from_keyring() {
        Ok(k) => Ok(k),
        // Solo en desarrollo (Linux sin llavero de sesión, contenedores…):
        // clave en un fichero junto a la BD. No existe en el build de release.
        #[cfg(debug_assertions)]
        Err(e) => {
            eprintln!("AVISO (solo desarrollo): {e}. Se usa una clave en fichero.");
            let p = _app_dir.join("dev-db-key.txt");
            if let Ok(k) = std::fs::read_to_string(&p) {
                return Ok(k.trim().to_string());
            }
            let k = new_key()?;
            std::fs::write(&p, &k).map_err(|e| e.to_string())?;
            Ok(k)
        }
        #[cfg(not(debug_assertions))]
        Err(e) => Err(e),
    }
}
