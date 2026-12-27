use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// Una entrada es un acceso web (`url`), un programa de Flathub (`flatpak`)
/// o una pantalla de ORVIA (`section`).
/// `icon` es el trazo SVG (24×24) de Simple Icons, licencia CC0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub url: Option<String>,
    pub flatpak: Option<String>,
    /// Pantalla propia de ORVIA.
    pub section: Option<String>,
    pub kind: Option<Kind>,
    /// Color de marca al enfocarla; sin él, blanco.
    pub color: Option<String>,
    pub about: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Sigue sonando al volver al inicio.
    Music,
    /// Películas y series gratis y con licencia: aparecen en Cine.
    Free,
}

pub fn catalog() -> &'static [CatalogEntry] {
    static CATALOG: LazyLock<Vec<CatalogEntry>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("catalog.json")).expect("catalog.json es válido")
    });
    &CATALOG
}
