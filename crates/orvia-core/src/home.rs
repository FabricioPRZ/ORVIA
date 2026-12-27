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
    pub clocks: Vec<ClockCity>,
    pub tasks: Vec<Task>,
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
    Calendar,
    Forecast,
    Sun,
    Clocks,
    Tasks,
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
            WidgetKind::Calendar => (0.0, 0.6),
            WidgetKind::Forecast => (0.5, 0.0),
            WidgetKind::Sun => (0.5, 0.45),
            WidgetKind::Clocks => (0.5, 1.0),
            WidgetKind::Tasks => (1.0, 0.8),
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

/// Ciudad del widget de relojes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClockCity {
    pub name: String,
    /// Zona IANA, como `America/Mexico_City`.
    pub zone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub text: String,
    pub done: bool,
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

    /// Página abierta desde el teléfono sin añadirla a la fila: su id es `url:` y la dirección.
    pub fn from_link(id: &str) -> Option<Self> {
        let url = id.strip_prefix("url:").filter(|url| web_ok(url))?;
        let name = match CatalogEntry::of_page(url) {
            Some(entry) => entry.name.clone(),
            None => host(url)?.chars().take(40).collect(),
        };
        Some(Self { id: id.into(), name, target: Target::Web(url.into()) })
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
            clocks: Vec::new(),
            tasks: Vec::new(),
            own_network: true,
            block_ads: true,
            ambient: true,
        }
    }
}

fn text_ok(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= max && !text.chars().any(char::is_control)
}

fn web_ok(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or(url.strip_prefix("http://"));
    rest.is_some_and(|r| text_ok(r, 500) && !r.contains(char::is_whitespace))
}

/// Servidor de una dirección, sin `www.`, usuario ni puerto.
pub(crate) fn host(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1.split(['/', '?', '#']).next()?;
    let host = rest.rsplit('@').next()?.split(':').next()?;
    Some(host.strip_prefix("www.").unwrap_or(host)).filter(|h| !h.is_empty())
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
                Target::Web(url) if !web_ok(url) => {
                    return Err("la dirección debe empezar por http:// o https://");
                }
                Target::Program(id) if !text_ok(id, 200) => return Err("programa no válido"),
                Target::Section(id) if id != "cine" => return Err("pantalla no válida"),
                _ => {}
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
        let zone_ok = |z: &str| {
            (1..=64).contains(&z.len()) && z.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_+-".contains(&b))
        };
        if self.clocks.len() > 4 || !self.clocks.iter().all(|c| text_ok(&c.name, 80) && zone_ok(&c.zone)) {
            return Err("caben 4 ciudades como máximo");
        }
        if self.tasks.len() > 12 || !self.tasks.iter().all(|t| text_ok(&t.text, 80)) {
            return Err("la lista admite 12 cosas, de hasta 80 letras");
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
    fn opens_links_without_adding_them() {
        let app = App::from_link("url:https://www.youtube.com/watch?v=1").unwrap();
        assert_eq!((app.name.as_str(), app.target), ("YouTube", Target::Web("https://www.youtube.com/watch?v=1".into())));
        assert_eq!(App::from_link("url:http://yo@ejemplo.com:80/a").unwrap().name, "ejemplo.com");
        for id in ["youtube", "url:file:///etc/passwd", "url:javascript:alert(1)", "url:https://a b", "url:https:///x"] {
            assert!(App::from_link(id).is_none(), "{id}");
        }
    }

    #[test]
    fn validates_lists() {
        let task = Task { text: "Pan".into(), done: false };
        let clock = |zone: &str| ClockCity { name: "Madrid".into(), zone: zone.into() };
        let good = Home { tasks: vec![task.clone()], clocks: vec![clock("Europe/Madrid")], ..Home::default() };
        good.validate().unwrap();
        assert!(Home { tasks: vec![task; 13], ..Home::default() }.validate().is_err());
        assert!(Home { clocks: vec![clock("a b")], ..Home::default() }.validate().is_err());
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
