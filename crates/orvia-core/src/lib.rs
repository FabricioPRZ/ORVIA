mod catalog;
mod home;
mod platform;
mod profile;

pub use catalog::{CatalogEntry, Kind, catalog};
pub use home::{
    App, City, ClockCity, Countdown, Effect, Home, LEAGUES, Scene, Shape, Size, Style, Target, Task, Team, Widget,
    WidgetKind, text_ok,
};
pub use profile::{Profile, Profiles, Recent};
pub use platform::Platform;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Midnight,
    Minimal,
    #[serde(rename = "liquid-glass")]
    LiquidGlass,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: Theme,
}
