use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// Una entrada es un acceso web (`url`) o un programa de Flathub (`flatpak`).
/// `icon` es el trazo SVG (24×24) de Simple Icons, licencia CC0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub url: Option<String>,
    pub flatpak: Option<String>,
    pub about: Option<String>,
    pub icon: Option<String>,
}

pub fn catalog() -> &'static [CatalogEntry] {
    static CATALOG: LazyLock<Vec<CatalogEntry>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("catalog.json")).expect("catalog.json es válido")
    });
    &CATALOG
}
