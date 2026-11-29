use serde::{Deserialize, Serialize};

/// Reglas específicas del Excel de efectivo (sección 0.6 del diseño).
///
/// Confirmado por Diego (29-11-2026): grupo "Banco" = efectivo ingresado en
/// su cuenta de Banco Sabadell. Es un traspaso interno (no gasto) y se enlaza
/// con el ingreso correspondiente en Sabadell para no contarlo dos veces.
///
/// Confirmado también: "Banco" positivo = retirada de cajero (traspaso
/// interno). El banco se deduce del cargo que case, en cualquier banco.
///
/// [S] SUPOSICIÓN pendiente de confirmar:
///  - Grupo "Cash" = gasto en efectivo sin detalle.
///
/// Todo es configurable desde Ajustes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CashRules {
    /// Nombres de grupo que significan movimiento con el banco (normalizados).
    pub bank_group_names: Vec<String>,
    /// "Banco" negativo se trata como traspaso interno (confirmado).
    pub bank_negative_is_transfer: bool,
    /// "Banco" positivo (retirada de cajero) se trata como traspaso interno (confirmado).
    pub bank_positive_is_transfer: bool,
    /// Nombres de grupo que significan gasto en efectivo sin detalle.
    pub cash_group_names: Vec<String>,
    /// [S] "Cash" se trata como gasto en efectivo.
    pub cash_is_expense: bool,
    /// Categoría a la que va "Cash".
    pub cash_category_name: String,
    /// Texto que identifica la cuenta bancaria destino de los ingresos de efectivo (Sabadell).
    pub bank_link_account: String,
    /// Días de margen para enlazar el ingreso en el banco con el movimiento PSD2.
    pub transfer_link_days: i64,
}

impl Default for CashRules {
    fn default() -> Self {
        CashRules {
            bank_group_names: vec!["banco".into()],
            bank_negative_is_transfer: true,
            bank_positive_is_transfer: true,
            cash_group_names: vec!["cash".into()],
            cash_is_expense: true,
            cash_category_name: "Efectivo sin categorizar".into(),
            bank_link_account: "Sabadell".into(),
            transfer_link_days: 3,
        }
    }
}

/// Configuración del importador del Excel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExcelConfig {
    /// Hoja a leer. Si no existe se usa la primera.
    pub sheet_name: String,
    /// Fechas anteriores a este año van a "Revisar".
    pub min_year: i32,
}

impl Default for ExcelConfig {
    fn default() -> Self {
        ExcelConfig { sheet_name: "Hoja1".into(), min_year: 2000 }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AppSettings {
    pub cash_rules: CashRules,
    pub excel: ExcelConfig,
    /// Id del fichero de Drive elegido con el Picker (se rellena al configurar Google).
    pub drive_file_id: Option<String>,
}
