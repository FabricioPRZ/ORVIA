mod display;
mod home;
mod profile;
mod recovery;
mod startup;

use orvia_core::Preferences;
use rusqlite::{Connection, OptionalExtension};
use std::{fs, io, path::Path};

// Solo se añaden al final; una migración publicada no se edita.
const MIGRATIONS: &[&str] =
    &["CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;"];

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("error de SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("error de archivo: {0}")]
    Io(#[from] io::Error),
    #[error("error de JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("la base de datos es de una versión más nueva ({0})")]
    NewerSchema(u32),
    #[error("la base de datos está dañada")]
    Corrupt,
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut conn = Connection::open(path)?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    fn theme_value(&self) -> Result<Option<String>, DbError> {
        let sql = "SELECT value FROM settings WHERE key = 'theme'";
        Ok(self.conn.query_row(sql, [], |r| r.get(0)).optional()?)
    }

    pub fn preferences(&self) -> Result<Preferences, DbError> {
        let theme = self
            .theme_value()?
            .and_then(|v| serde_json::from_value(v.into()).ok())
            .unwrap_or_default();
        Ok(Preferences { theme })
    }

    pub fn save_preferences(&self, prefs: &Preferences) -> Result<(), DbError> {
        let theme = serde_json::to_value(prefs.theme)?;
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES ('theme', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [theme.as_str()],
        )?;
        Ok(())
    }

    /// Importa el preferences.json de la v0.1.0 si la base aún no tiene tema.
    pub fn import_legacy(&self, json: &Path) -> Result<(), DbError> {
        if self.theme_value()?.is_some() || !json.exists() {
            return Ok(());
        }
        // Un JSON corrupto se ignora; el archivo se conserva como respaldo
        if let Ok(prefs) = serde_json::from_slice(&fs::read(json)?) {
            self.save_preferences(&prefs)?;
        }
        Ok(())
    }
}

fn migrate(conn: &mut Connection) -> Result<(), DbError> {
    let version: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version as usize > MIGRATIONS.len() {
        return Err(DbError::NewerSchema(version));
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as u32 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use orvia_core::Theme;

    #[test]
    fn imports_once_and_persists() {
        let dir = std::env::temp_dir().join(format!("orvia-db-{}", std::process::id()));
        let db_path = dir.join("orvia.db");
        let json = dir.join("preferences.json");

        let db = Database::open(&db_path).unwrap();
        fs::write(&json, r#"{"theme":"minimal"}"#).unwrap();
        db.import_legacy(&json).unwrap();
        assert_eq!(db.preferences().unwrap().theme, Theme::Minimal);

        db.save_preferences(&Preferences { theme: Theme::Midnight }).unwrap();
        db.import_legacy(&json).unwrap(); // no debe pisar lo guardado
        drop(db);

        let db = Database::open(&db_path).unwrap();
        assert_eq!(db.preferences().unwrap().theme, Theme::Midnight);
        drop(db); // Windows no borra archivos abiertos
        fs::remove_dir_all(dir).unwrap();
    }
}