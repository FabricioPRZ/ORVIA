use crate::{Database, DbError};
use orvia_core::Platform;

impl Database {
    pub fn open_in(platform: &dyn Platform) -> Result<(Self, bool), DbError> {
        let dir = platform.data_dir()?;
        let (db, recovered) = Self::open_or_recover(&dir.join("orvia.db"))?;
        db.import_legacy(&dir.join("preferences.json"))?;
        Ok((db, recovered))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orvia_core::Theme;
    use std::{fs, io, path::PathBuf};

    struct Fake(PathBuf);

    impl Platform for Fake {
        fn data_dir(&self) -> io::Result<PathBuf> {
            Ok(self.0.clone())
        }
        fn log_dir(&self) -> io::Result<PathBuf> {
            Ok(self.0.join("logs"))
        }
    }

    #[test]
    fn starts_without_tauri() {
        let fake = Fake(std::env::temp_dir().join(format!("orvia-start-{}", std::process::id())));
        fs::create_dir_all(&fake.0).unwrap();
        fs::write(fake.0.join("preferences.json"), r#"{"theme":"minimal"}"#).unwrap();

        let (db, recovered) = Database::open_in(&fake).unwrap();
        assert!(!recovered);
        assert_eq!(db.preferences().unwrap().theme, Theme::Minimal);
        drop(db);
        fs::remove_dir_all(&fake.0).unwrap();
    }
}