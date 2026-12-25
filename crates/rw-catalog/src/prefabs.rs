//! One catalog entry per prefab definition, with its parsed descriptor.

use serde::Serialize;

use crate::ppd::{self, Descriptor};
use crate::{Error, Game};

#[derive(Debug, Clone, Serialize)]
pub struct PrefabEntry {
    /// The token map items use: the unit name without `prefab.`.
    pub token: String,
    pub name: String,
    pub category: Option<String>,
    /// Archive that supplies the descriptor.
    pub archive: Option<String>,
    pub descriptor_path: String,
    pub model_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descriptor: Option<Descriptor>,
    /// Why there is no descriptor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Every `prefab_model` unit in `def/world`, sorted by unit name.
pub fn catalog(game: &mut Game) -> Result<Vec<PrefabEntry>, Error> {
    let units = game.definitions("def/world", "prefab")?;
    let mut out = Vec::new();
    for unit in units.values().filter(|u| u.kind == "prefab_model") {
        let descriptor_path = unit.get("prefab_desc").unwrap_or_default().to_string();
        let parsed = game
            .read(&descriptor_path)
            .and_then(|bytes| ppd::parse(&bytes));
        let (descriptor, error) = match parsed {
            Ok(d) => (Some(d), None),
            Err(e) => (None, Some(e.to_string())),
        };
        out.push(PrefabEntry {
            token: unit.short_name().to_string(),
            name: unit.get("name").unwrap_or_default().to_string(),
            category: unit.get("category").map(str::to_string),
            archive: game.source_of(&descriptor_path).map(str::to_string),
            model_path: unit.get("model_desc").unwrap_or_default().to_string(),
            descriptor_path,
            descriptor,
            error,
        });
    }
    Ok(out)
}
