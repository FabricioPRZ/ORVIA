use crate::{Database, DbError};
use rusqlite::OptionalExtension;

impl Database {
    pub fn fullscreen(&self) -> Result<bool, DbError> {
        let sql = "SELECT value FROM settings WHERE key = 'fullscreen'";
        let value: Option<String> = self.conn.query_row(sql, [], |r| r.get(0)).optional()?;
        Ok(value.as_deref() == Some("true"))
    }

    pub fn set_fullscreen(&self, on: bool) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES ('fullscreen', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [on.to_string()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_fullscreen() {
        let dir = std::env::temp_dir().join(format!("orvia-tv-{}", std::process::id()));
        let db = Database::open(&dir.join("orvia.db")).unwrap();
        assert!(!db.fullscreen().unwrap());
        db.set_fullscreen(true).unwrap();
        assert!(db.fullscreen().unwrap());
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }
}