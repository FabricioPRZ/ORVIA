use serde::{Deserialize, Serialize};

/// Quien usa la TV: cada perfil tiene sus apps, su fondo y sus widgets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// El 0 es el de siempre: guarda lo que había antes de que existieran los perfiles.
    pub id: u64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profiles {
    pub active: u64,
    pub list: Vec<Profile>,
}

impl Default for Profiles {
    fn default() -> Self {
        Self { active: 0, list: vec![Profile { id: 0, name: "Principal".into() }] }
    }
}

/// Algo abierto hace poco. El `id` es el de su app, o `url:` y la dirección.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub id: String,
    pub name: String,
}
