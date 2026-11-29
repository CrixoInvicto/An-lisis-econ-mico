//! Núcleo de la app de finanzas personales.
//!
//! Todo lo que no depende de la interfaz vive aquí para poder probarlo sin
//! WebView: base de datos cifrada (SQLCipher), importador del Excel de
//! efectivo, categorización por reglas, objetivos y consultas del dashboard.

pub mod categorize;
pub mod config;
pub mod dashboard;
pub mod db;
pub mod error;
pub mod excel;
pub mod goals;
pub mod integrations;
pub mod model;
pub mod sample;
pub mod sync;
pub mod text;
pub mod transfers;

pub use error::{Error, Result};
