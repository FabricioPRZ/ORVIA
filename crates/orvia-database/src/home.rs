use crate::{Database, DbError};
use orvia_core::Home;
use rusqlite::OptionalExtension;

impl Database {
    pub fn home(&self) -> Result<Home, DbError> {
        let sql = "SELECT value FROM settings WHERE key = 'home'";
        let value: Option<String> = self.conn.query_row(sql, [], |r| r.get(0)).optional()?;
        // Un valor ilegible vuelve al inicio por defecto en vez de impedir el arranque
        Ok(value.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default())
    }

    pub fn save_home(&self, home: &Home) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES ('home', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [serde_json::to_string(home)?],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_home() {
        let dir = std::env::temp_dir().join(format!("orvia-home-{}", std::process::id()));
        let db = Database::open(&dir.join("orvia.db")).unwrap();
        assert_eq!(db.home().unwrap(), Home::default());
        let home = Home { note: "Sacar la basura".into(), apps: vec![], ..Home::default() };
        db.save_home(&home).unwrap();
        assert_eq!(db.home().unwrap(), home);
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
