use crate::{Database, DbError};
use orvia_core::{Profiles, Recent};
use rusqlite::OptionalExtension;
use serde::{Serialize, de::DeserializeOwned};

const MAX_RECENTS: usize = 8;

/// Nombre con el que un perfil guarda un valor. El primero conserva los nombres de siempre.
pub(crate) fn key(name: &str, profile: u64) -> String {
    if profile == 0 { name.into() } else { format!("{name}:{profile}") }
}

impl Database {
    /// Un valor ilegible cuenta como si no existiera, en vez de impedir el arranque.
    pub(crate) fn read<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, DbError> {
        let sql = "SELECT value FROM settings WHERE key = ?1";
        let value: Option<String> = self.conn.query_row(sql, [key], |r| r.get(0)).optional()?;
        Ok(value.and_then(|v| serde_json::from_str(&v).ok()))
    }

    pub(crate) fn write(&self, key: &str, value: &impl Serialize) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, &serde_json::to_string(value)?],
        )?;
        Ok(())
    }

    pub fn profiles(&self) -> Result<Profiles, DbError> {
        let saved: Option<Profiles> = self.read("profiles")?;
        Ok(saved.filter(|p| p.list.iter().any(|x| x.id == p.active)).unwrap_or_default())
    }

    pub fn save_profiles(&self, profiles: &Profiles) -> Result<(), DbError> {
        self.write("profiles", profiles)
    }

    /// Borra lo guardado por un perfil.
    pub fn forget_profile(&self, id: u64) -> Result<(), DbError> {
        let sql = "DELETE FROM settings WHERE key IN (?1, ?2)";
        self.conn.execute(sql, [key("home", id), key("recents", id)])?;
        Ok(())
    }

    /// Lo último abierto por el perfil en uso, primero lo más nuevo.
    pub fn recents(&self) -> Result<Vec<Recent>, DbError> {
        Ok(self.read(&key("recents", self.profiles()?.active))?.unwrap_or_default())
    }

    pub fn add_recent(&self, recent: Recent) -> Result<(), DbError> {
        let mut list = self.recents()?;
        list.retain(|r| r.id != recent.id);
        list.insert(0, recent);
        list.truncate(MAX_RECENTS);
        self.write(&key("recents", self.profiles()?.active), &list)
    }

    pub fn clear_recents(&self) -> Result<(), DbError> {
        self.write(&key("recents", self.profiles()?.active), &Vec::<Recent>::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orvia_core::{Home, Profile};

    #[test]
    fn each_profile_keeps_its_own() {
        let dir = std::env::temp_dir().join(format!("orvia-profiles-{}", std::process::id()));
        let db = Database::open(&dir.join("orvia.db")).unwrap();
        let recent = |id: &str| Recent { id: id.into(), name: id.into() };
        db.save_home(&Home { note: "mía".into(), ..Home::default() }).unwrap();
        for id in ["a", "b", "a"] {
            db.add_recent(recent(id)).unwrap();
        }
        assert_eq!(db.recents().unwrap(), [recent("a"), recent("b")]);

        let mut profiles = db.profiles().unwrap();
        profiles.list.push(Profile { id: 7, name: "Ana".into() });
        profiles.active = 7;
        db.save_profiles(&profiles).unwrap();
        assert_eq!(db.home().unwrap(), Home::default());
        assert!(db.recents().unwrap().is_empty());
        db.save_home(&Home { note: "de Ana".into(), ..Home::default() }).unwrap();
        db.forget_profile(7).unwrap();
        assert_eq!(db.home().unwrap().note, "");
        profiles.active = 0;
        db.save_profiles(&profiles).unwrap();
        assert_eq!(db.home().unwrap().note, "mía");
        profiles.active = 99; // un perfil que ya no existe
        db.save_profiles(&profiles).unwrap();
        assert_eq!(db.profiles().unwrap(), Profiles::default());
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
