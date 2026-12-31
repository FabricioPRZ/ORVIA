use crate::{Database, DbError, profile::key};
use orvia_core::Home;

impl Database {
    /// Lo que se ve en la TV con el perfil en uso.
    pub fn home(&self) -> Result<Home, DbError> {
        self.home_of(self.profiles()?.active)
    }

    pub fn home_of(&self, profile: u64) -> Result<Home, DbError> {
        Ok(self.read(&key("home", profile))?.unwrap_or_default())
    }

    pub fn save_home(&self, home: &Home) -> Result<(), DbError> {
        self.write(&key("home", self.profiles()?.active), home)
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
