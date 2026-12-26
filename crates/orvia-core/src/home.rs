use crate::catalog;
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
    /// Crear una red Wi-Fi propia cuando la TV se queda sin conexión.
    pub own_network: bool,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Widget {
    Clock,
    Weather,
    Note,
    Photos,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct City {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

impl Default for Home {
    fn default() -> Self {
        let apps = ["netflix", "youtube", "disney", "prime", "hbomax", "spotify"];
        Self {
            apps: apps
                .iter()
                .filter_map(|id| catalog().iter().find(|e| e.id == *id))
                .filter_map(|e| {
                    Some(App {
                        id: e.id.clone(),
                        name: e.name.clone(),
                        target: Target::Web(e.url.clone()?),
                    })
                })
                .collect(),
            widgets: vec![Widget::Clock],
            city: None,
            note: String::new(),
            own_network: true,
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
                Target::Program(_) => {}
            }
        }
        let widgets: HashSet<_> = self.widgets.iter().collect();
        if widgets.len() != self.widgets.len() {
            return Err("hay widgets repetidos");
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
        assert_eq!(home.apps.len(), 6);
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
}
