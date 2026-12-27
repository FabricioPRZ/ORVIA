use crate::{CatalogEntry, catalog};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Lo que se ve en la TV y se edita desde el teléfono.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub apps: Vec<App>,
    pub widgets: Vec<Widget>,
    pub city: Option<City>,
    pub note: String,
    pub countdown: Option<Countdown>,
    /// Crear una red Wi-Fi propia cuando la TV se queda sin conexión.
    pub own_network: bool,
    /// Bloquear anuncios y las ventanas que se abren solas. Algunas páginas no reproducen con esto.
    pub block_ads: bool,
    /// Mostrar fotos y la hora a pantalla completa cuando nadie usa el inicio.
    pub ambient: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct App {
    pub id: String,
    pub name: String,
    pub target: Target,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Web(String),
    /// Identificador de un programa instalado; nunca una ruta ni un comando.
    Program(String),
    /// Pantalla de ORVIA: de momento solo `cine`.
    Section(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetKind {
    Clock,
    Weather,
    Note,
    Photos,
    Music,
    Countdown,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

/// `x` e `y` van de 0 a 1 dentro del espacio libre: 0 toca un borde y 1 el contrario,
/// así un widget nunca se sale de la pantalla sea cual sea su tamaño.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedWidget")]
pub struct Widget {
    pub kind: WidgetKind,
    pub x: f64,
    pub y: f64,
    pub size: Size,
    pub glass: bool,
}

/// La v0.2 guardaba solo el nombre.
#[derive(Deserialize)]
#[serde(untagged)]
enum SavedWidget {
    Name(WidgetKind),
    Placed { kind: WidgetKind, x: f64, y: f64, size: Size, glass: bool },
}

impl From<SavedWidget> for Widget {
    fn from(saved: SavedWidget) -> Self {
        match saved {
            SavedWidget::Name(kind) => kind.into(),
            SavedWidget::Placed { kind, x, y, size, glass } => Self { kind, x, y, size, glass },
        }
    }
}

impl From<WidgetKind> for Widget {
    fn from(kind: WidgetKind) -> Self {
        let (x, y) = match kind {
            WidgetKind::Clock => (1.0, 0.0),
            WidgetKind::Weather => (1.0, 0.34),
            WidgetKind::Note => (1.0, 0.56),
            WidgetKind::Photos => (1.0, 1.0),
            WidgetKind::Music => (0.0, 1.0),
            WidgetKind::Countdown => (0.0, 0.5),
        };
        Self { kind, x, y, size: Size::default(), glass: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Countdown {
    pub name: String,
    /// AAAA-MM-DD
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct City {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

impl App {
    pub fn from_catalog(entry: &CatalogEntry) -> Option<Self> {
        let target = match (&entry.section, &entry.url, &entry.flatpak) {
            (Some(section), ..) => Target::Section(section.clone()),
            (_, Some(url), _) => Target::Web(url.clone()),
            (.., Some(id)) => Target::Program(id.clone()),
            _ => return None,
        };
        Some(Self { id: entry.id.clone(), name: entry.name.clone(), target })
    }
}

impl Default for Home {
    fn default() -> Self {
        let apps = ["cine", "netflix", "youtube", "disney", "prime", "hbomax", "spotify"];
        Self {
            apps: apps
                .iter()
                .filter_map(|id| catalog().iter().find(|e| e.id == *id))
                .filter_map(App::from_catalog)
                .collect(),
            widgets: vec![WidgetKind::Clock.into(), WidgetKind::Weather.into(), WidgetKind::Music.into()],
            city: None,
            note: String::new(),
            countdown: None,
            own_network: true,
            block_ads: true,
            ambient: true,
        }
    }
}

fn text_ok(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= max && !text.chars().any(char::is_control)
}

impl Home {
    /// Los datos llegan de la red local sin vinculación: se validan antes de guardar.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.apps.len() > 24 {
            return Err("caben 24 apps como máximo");
        }
        let ids: HashSet<_> = self.apps.iter().map(|a| &a.id).collect();
        if ids.len() != self.apps.len() {
            return Err("hay apps repetidas");
        }
        for app in &self.apps {
            if !text_ok(&app.id, 200) || !text_ok(&app.name, 40) {
                return Err("nombre de app no válido");
            }
            match &app.target {
                Target::Web(url) => {
                    let host = url.strip_prefix("https://").or(url.strip_prefix("http://"));
                    if !host.is_some_and(|h| text_ok(h, 500) && !h.contains(char::is_whitespace)) {
                        return Err("la dirección debe empezar por http:// o https://");
                    }
                }
                Target::Program(id) if !text_ok(id, 200) => return Err("programa no válido"),
                Target::Section(id) if id != "cine" => return Err("pantalla no válida"),
                Target::Program(_) | Target::Section(_) => {}
            }
        }
        let widgets: HashSet<_> = self.widgets.iter().map(|w| w.kind).collect();
        if widgets.len() != self.widgets.len() {
            return Err("hay widgets repetidos");
        }
        let inside = |v: f64| (0.0..=1.0).contains(&v);
        if !self.widgets.iter().all(|w| inside(w.x) && inside(w.y)) {
            return Err("posición de widget no válida");
        }
        if let Some(c) = &self.countdown {
            let digits = |(i, b): (usize, u8)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() };
            if !text_ok(&c.name, 60) || c.date.len() != 10 || !c.date.bytes().enumerate().all(digits) {
                return Err("cuenta atrás no válida");
            }
        }
        if self.note.chars().count() > 300 {
            return Err("la nota admite 300 caracteres");
        }
        match &self.city {
            Some(c)
                if !text_ok(&c.name, 80)
                    || !(-90.0..=90.0).contains(&c.latitude)
                    || !(-180.0..=180.0).contains(&c.longitude) =>
            {
                Err("ciudad no válida")
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(target: Target) -> Home {
        let app = App { id: "x".into(), name: "X".into(), target };
        Home { apps: vec![app], ..Home::default() }
    }

    #[test]
    fn default_is_valid_and_round_trips() {
        let home = Home::default();
        assert_eq!(home.apps.len(), 7);
        home.validate().unwrap();
        let json = serde_json::to_string(&home).unwrap();
        assert_eq!(serde_json::from_str::<Home>(&json).unwrap(), home);
    }

    #[test]
    fn rejects_unsafe_addresses_and_duplicates() {
        for url in ["file:///etc/passwd", "javascript:alert(1)", "--flag", "https://", "https://a b"] {
            assert!(with(Target::Web(url.into())).validate().is_err(), "{url}");
        }
        with(Target::Web("http://192.168.1.5:8096".into())).validate().unwrap();
        let mut home = Home::default();
        home.apps.push(home.apps[0].clone());
        assert!(home.validate().is_err());
    }

    #[test]
    fn reads_widgets_saved_by_older_versions() {
        let home: Home = serde_json::from_str(r#"{"widgets":["clock","photos"]}"#).unwrap();
        assert_eq!(home.widgets, [WidgetKind::Clock.into(), WidgetKind::Photos.into()]);
        let mut home = Home::default();
        home.widgets[0].x = 1.5;
        assert!(home.validate().is_err());
    }
}
