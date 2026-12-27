//! Lo que suena en el navegador, por MPRIS: el canal con el que el escritorio muestra y maneja la
//! música de cualquier programa. No toca la página, así que sirve en el navegador tal cual.
use crate::browser::{Media, Playing};
use base64::{Engine, engine::general_purpose::STANDARD};
use dbus::{
    arg::{PropMap, prop_cast},
    blocking::{Connection, Proxy, stdintf::org_freedesktop_dbus::Properties},
};
use std::{fs, time::Duration};

const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const LIMIT: Duration = Duration::from_millis(800);

pub struct Player {
    bus: Connection,
    /// Portada ya convertida y el archivo del que salió.
    art: (String, String),
}

impl Player {
    pub fn new() -> Option<Self> {
        Some(Self { bus: Connection::new_session().ok()?, art: Default::default() })
    }

    /// Reproductor del navegador con ese número de proceso.
    fn of(&self, pid: &str) -> Option<Proxy<'_, &Connection>> {
        let bus = Proxy::new("org.freedesktop.DBus", "/", LIMIT, &self.bus);
        let (names,): (Vec<String>,) = bus.method_call("org.freedesktop.DBus", "ListNames", ()).ok()?;
        let end = format!(".instance{pid}");
        let name = names.into_iter().find(|n| n.starts_with("org.mpris.MediaPlayer2.") && n.ends_with(&end))?;
        Some(Proxy::new(name, "/org/mpris/MediaPlayer2", LIMIT, &self.bus))
    }

    pub fn playing(&mut self, pid: &str) -> Option<Playing> {
        let all = self.of(pid)?.get_all(PLAYER).ok()?;
        let meta: &PropMap = prop_cast(&all, "Metadata")?;
        let text = |key| prop_cast::<String>(meta, key).cloned().unwrap_or_default();
        let title = text("xesam:title");
        if title.is_empty() {
            return None;
        }
        let artist = prop_cast::<Vec<String>>(meta, "xesam:artist").map(|a| a.join(", ")).unwrap_or_default();
        let artwork = self.artwork(text("mpris:artUrl"));
        let playing = prop_cast::<String>(&all, "PlaybackStatus").is_some_and(|s| s == "Playing");
        Some(Playing { title, artist, artwork, playing })
    }

    /// El navegador deja la portada en un archivo temporal, que ni la TV ni el teléfono pueden leer.
    fn artwork(&mut self, url: String) -> String {
        if url != self.art.0 {
            let image = url.strip_prefix("file://").and_then(|path| fs::read(path).ok()).filter(|b| !b.is_empty());
            let Some(image) = image else { return String::new() };
            let kind = if image.starts_with(b"\xff\xd8") { "jpeg" } else { "png" };
            self.art = (url, format!("data:image/{kind};base64,{}", STANDARD.encode(image)));
        }
        self.art.1.clone()
    }

    /// Falso si no hay nada que manejar.
    pub fn control(&self, pid: &str, action: Media) -> bool {
        let method = match action {
            Media::Toggle => "PlayPause",
            Media::Pause => "Pause",
            Media::Next => "Next",
            Media::Previous => "Previous",
        };
        self.of(pid).is_some_and(|p| p.method_call::<(), _, _, _>(PLAYER, method, ()).is_ok())
    }
}
