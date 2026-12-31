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
    pub style: Style,
    pub effect: Effect,
    pub teams: Vec<Team>,
    /// Temas del widget de noticias, tal como se buscan.
    pub topics: Vec<String>,
    pub scenes: Vec<Scene>,
    /// Escena puesta: su fondo, sus widgets y su efecto se ven en lugar de los propios.
    pub scene: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    /// Color de acento, `#rrggbb`; vacío, cada app usa el de su marca.
    pub accent: String,
    pub icons: Size,
    pub shape: Shape,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Round,
    Soft,
    Square,
}

/// Movimiento sobre el fondo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    #[default]
    None,
    Snow,
    Rain,
    Lights,
    Stars,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Team {
    /// Una de [`LEAGUES`], como `soccer/mex.1`.
    pub league: String,
    pub id: String,
    pub name: String,
}

/// Aspecto y app que se ponen con un toque.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: u64,
    pub name: String,
    pub widgets: Vec<Widget>,
    #[serde(default)]
    pub effect: Effect,
    /// Fondo incluido que usa mientras no tenga una foto propia.
    #[serde(default)]
    pub wallpaper: Option<String>,
    /// App que se abre al ponerla.
    #[serde(default)]
    pub app: Option<String>,
}

/// Ligas entre las que se eligen equipos: dirección, nombre y deporte.
pub const LEAGUES: &[(&str, &str, &str)] = &[
    ("soccer/mex.1", "Liga MX", "Fútbol"),
    ("soccer/mex.w.1", "Liga MX Femenil", "Fútbol"),
    ("soccer/esp.1", "LaLiga (España)", "Fútbol"),
    ("soccer/eng.1", "Premier League (Inglaterra)", "Fútbol"),
    ("soccer/ita.1", "Serie A (Italia)", "Fútbol"),
    ("soccer/ger.1", "Bundesliga (Alemania)", "Fútbol"),
    ("soccer/fra.1", "Ligue 1 (Francia)", "Fútbol"),
    ("soccer/usa.1", "MLS (Estados Unidos)", "Fútbol"),
    ("soccer/arg.1", "Primera (Argentina)", "Fútbol"),
    ("soccer/bra.1", "Brasileirão (Brasil)", "Fútbol"),
    ("soccer/col.1", "Primera A (Colombia)", "Fútbol"),
    ("soccer/uefa.champions", "Champions League", "Fútbol"),
    ("football/nfl", "NFL", "Futbol americano"),
    ("basketball/nba", "NBA", "Básquetbol"),
    ("basketball/wnba", "WNBA", "Básquetbol"),
    ("baseball/mlb", "MLB", "Béisbol"),
    ("hockey/nhl", "NHL", "Hockey"),
];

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
    News,
    Sports,
    Quote,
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
            WidgetKind::News => (0.0, 1.0),
            WidgetKind::Sports => (1.0, 1.0),
            WidgetKind::Quote => (0.5, 0.5),
        };
        Self { kind, x, y, size: Size::default(), glass: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Countdown {
    pub name: String,
    /// AAAA-MM-DD
    pub date: String,
    /// HH:MM
    #[serde(default = "midnight")]
    pub time: String,
    /// Lo que se lee al llegar a cero; vacío, el nombre.
    #[serde(default)]
    pub message: String,
    /// Último minuto a pantalla completa, con fuegos artificiales al llegar a cero.
    #[serde(default)]
    pub show: bool,
}

fn midnight() -> String {
    "00:00".into()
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

impl Scene {
    fn included() -> Vec<Self> {
        let widget = |kind, x, y, size, glass| Widget { kind, x, y, size, glass };
        let scene = |id, name: &str, wallpaper: &str, effect, app: Option<&str>, widgets| Self {
            id,
            name: name.into(),
            widgets,
            effect,
            wallpaper: Some(wallpaper.into()),
            app: app.map(Into::into),
        };
        use {Size::*, WidgetKind::*};
        vec![
            scene(1, "Películas", "noche", Effect::Stars, Some("cine"), vec![widget(Clock, 1.0, 0.0, Medium, false)]),
            scene(2, "Fiesta", "aurora", Effect::Lights, Some("spotify"), vec![
                widget(Clock, 1.0, 0.0, Medium, false),
                widget(Music, 0.5, 0.6, Large, true),
            ]),
            scene(3, "Relajarse", "bosque", Effect::Rain, None, vec![
                widget(Clock, 0.5, 0.35, Large, false),
                widget(Quote, 0.5, 1.0, Medium, true),
            ]),
        ]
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
            style: Style::default(),
            effect: Effect::None,
            teams: Vec::new(),
            topics: Vec::new(),
            scenes: Scene::included(),
            scene: None,
        }
    }
}

fn widgets_ok(widgets: &[Widget]) -> Result<(), &'static str> {
    let kinds: HashSet<_> = widgets.iter().map(|w| w.kind).collect();
    if kinds.len() != widgets.len() {
        return Err("hay widgets repetidos");
    }
    let inside = |v: f64| (0.0..=1.0).contains(&v);
    if !widgets.iter().all(|w| inside(w.x) && inside(w.y)) {
        return Err("posición de widget no válida");
    }
    Ok(())
}

/// Dígitos donde el modelo lleva `0` y lo mismo que el modelo en lo demás.
fn shaped(text: &str, model: &str) -> bool {
    text.len() == model.len()
        && text.bytes().zip(model.bytes()).all(|(t, m)| if m == b'0' { t.is_ascii_digit() } else { t == m })
}

pub fn text_ok(text: &str, max: usize) -> bool {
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
        widgets_ok(&self.widgets)?;
        if let Some(c) = &self.countdown {
            let time = shaped(&c.time, "00:00") && c.time.as_str() < "24" && &c.time[3..] < "60";
            let message = c.message.is_empty() || text_ok(&c.message, 60);
            if !text_ok(&c.name, 60) || !shaped(&c.date, "0000-00-00") || !time || !message {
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
        let accent = self.style.accent.strip_prefix('#');
        if !self.style.accent.is_empty()
            && !accent.is_some_and(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("color no válido");
        }
        let team_ok = |t: &Team| {
            LEAGUES.iter().any(|l| l.0 == t.league)
                && (1..=10).contains(&t.id.len())
                && t.id.bytes().all(|b| b.is_ascii_digit())
                && text_ok(&t.name, 60)
        };
        if self.teams.len() > 8 || !self.teams.iter().all(team_ok) {
            return Err("caben 8 equipos como máximo");
        }
        if self.topics.len() > 8 || !self.topics.iter().all(|t| text_ok(t, 60)) {
            return Err("caben 8 temas, de hasta 60 letras");
        }
        let scenes: HashSet<_> = self.scenes.iter().map(|s| s.id).collect();
        if self.scenes.len() > 8 || scenes.len() != self.scenes.len() {
            return Err("caben 8 escenas como máximo");
        }
        for scene in &self.scenes {
            let short = |t: &Option<String>| t.as_ref().is_none_or(|t| text_ok(t, 200));
            if !text_ok(&scene.name, 30) || !short(&scene.app) || !short(&scene.wallpaper) {
                return Err("escena no válida");
            }
            widgets_ok(&scene.widgets)?;
        }
        if self.scene.is_some_and(|id| !scenes.contains(&id)) {
            return Err("esa escena ya no existe");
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
    fn validates_style_teams_and_scenes() {
        let home = Home::default;
        let team = |league: &str, id: &str| Team { league: league.into(), id: id.into(), name: "América".into() };
        let accent = |c: &str| Home { style: Style { accent: c.into(), ..Style::default() }, ..home() };
        accent("#1fb8a6").validate().unwrap();
        assert!(accent("red;}").validate().is_err() && accent("#12345é").validate().is_err());
        Home { teams: vec![team("soccer/mex.1", "227")], topics: vec!["cine".into()], ..home() }.validate().unwrap();
        assert!(Home { teams: vec![team("../x", "227")], ..home() }.validate().is_err());
        assert!(Home { teams: vec![team("football/nfl", "1/2")], ..home() }.validate().is_err());
        Home { scene: Some(2), ..home() }.validate().unwrap();
        assert!(Home { scene: Some(9), ..home() }.validate().is_err());
    }

    #[test]
    fn validates_countdown_and_reads_the_old_one() {
        let read = |json: &str| Home { countdown: serde_json::from_str(json).unwrap(), ..Home::default() };
        let old = read(r#"{"name":"Vacaciones","date":"2027-01-15"}"#);
        old.validate().unwrap();
        let c = old.countdown.unwrap();
        assert_eq!((c.time.as_str(), c.show), ("00:00", false));
        for time in ["24:00", "12:60", "1:00", "é0:0"] {
            let bad = Countdown { time: time.into(), ..c.clone() };
            assert!(Home { countdown: Some(bad), ..Home::default() }.validate().is_err(), "{time}");
        }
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
