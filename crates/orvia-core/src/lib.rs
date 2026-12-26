mod catalog;
mod home;
mod platform;

pub use catalog::{CatalogEntry, catalog};
pub use home::{App, City, Home, Target, Widget};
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
