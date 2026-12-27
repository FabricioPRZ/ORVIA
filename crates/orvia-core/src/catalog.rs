use crate::home::host;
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
    /// Dirección de su buscador; lo buscado va al final.
    pub search: Option<String>,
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

impl CatalogEntry {
    /// Servicio al que pertenece una página.
    pub fn of_page(url: &str) -> Option<&'static Self> {
        // Enlace corto que da el botón Compartir
        let host = host(url).map(|h| if h == "youtu.be" { "youtube.com" } else { h })?;
        catalog().iter().find(|e| e.url.as_deref().and_then(self::host) == Some(host))
    }
}

pub fn catalog() -> &'static [CatalogEntry] {
    static CATALOG: LazyLock<Vec<CatalogEntry>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("catalog.json")).expect("catalog.json es válido")
    });
    &CATALOG
}
