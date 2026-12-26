use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

const FILE_NAME: &str = "preferences.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Midnight,
    Minimal,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: Theme,
}

pub fn load(dir: &Path) -> io::Result<Preferences> {
    match fs::read(dir.join(FILE_NAME)) {
        // Un JSON corrupto no debe impedir que la app arranque
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(e) => Err(e),
    }
}

pub fn save(dir: &Path, prefs: &Preferences) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    // Escribir y renombrar evita dejar el archivo a medias
    let tmp = dir.join("preferences.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(prefs)?)?;
    fs::rename(tmp, dir.join(FILE_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_loads_and_recovers() {
        let dir = std::env::temp_dir().join(format!("orvia-test-{}", std::process::id()));
        save(&dir, &Preferences { theme: Theme::Minimal }).unwrap();
        assert_eq!(load(&dir).unwrap().theme, Theme::Minimal);

        fs::write(dir.join(FILE_NAME), "no es json").unwrap();
        assert_eq!(load(&dir).unwrap().theme, Theme::Midnight);
        fs::remove_dir_all(dir).unwrap();
    }
}