use crate::{Database, DbError};
use rusqlite::ErrorCode;
use std::{fs, path::Path};

impl Database {
    /// Devuelve `true` si la base estaba dañada y hubo que recuperarla.
    pub fn open_or_recover(path: &Path) -> Result<(Self, bool), DbError> {
        let backup = path.with_extension("db.bak");
        let (db, recovered) = match Self::open_checked(path) {
            Ok(db) => (db, false),
            Err(e) if is_corrupt(&e) => {
                fs::rename(path, path.with_extension("db.corrupt"))?;
                let journal = path.with_extension("db-journal");
                if journal.exists() {
                    fs::rename(journal, path.with_extension("db.corrupt-journal"))?;
                }
                if backup.exists() && Self::open_checked(&backup).is_ok() {
                    fs::copy(&backup, path)?;
                }
                (Self::open_checked(path)?, true)
            }
            // Permisos, disco o versión más nueva: no tocar los datos
            Err(e) => return Err(e),
        };
        db.backup_to(&backup)?;
        Ok((db, recovered))
    }

    fn open_checked(path: &Path) -> Result<Self, DbError> {
        let db = Self::open(path)?;
        let status: String = db.conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if status != "ok" {
            return Err(DbError::Corrupt);
        }
        Ok(db)
    }

    fn backup_to(&self, dest: &Path) -> Result<(), DbError> {
        let tmp = dest.with_extension("tmp");
        if tmp.exists() {
            fs::remove_file(&tmp)?;
        }
        self.conn.execute("VACUUM INTO ?1", [tmp.to_string_lossy().as_ref()])?;
        fs::rename(tmp, dest)?;
        Ok(())
    }
}

fn is_corrupt(error: &DbError) -> bool {
    match error {
        DbError::Corrupt => true,
        DbError::Sqlite(e) => matches!(
            e.sqlite_error_code(),
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orvia_core::{Preferences, Theme};

    #[test]
    fn restores_backup_when_corrupt() {
        let dir = std::env::temp_dir().join(format!("orvia-rec-{}", std::process::id()));
        let path = dir.join("orvia.db");

        let db = Database::open(&path).unwrap();
        db.save_preferences(&Preferences { theme: Theme::Minimal }).unwrap();
        drop(db);
        drop(Database::open_or_recover(&path).unwrap()); // crea el respaldo

        fs::write(&path, "no es sqlite ".repeat(100)).unwrap();
        let (db, recovered) = Database::open_or_recover(&path).unwrap();
        assert!(recovered);
        assert_eq!(db.preferences().unwrap().theme, Theme::Minimal);
        drop(db);
        fs::remove_dir_all(dir).unwrap();
    }
}