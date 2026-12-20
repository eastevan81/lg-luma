//! The last app list (names, brands and where their logos are), saved on the TV next to the
//! preferences. After a restart Home shows the favourites from it at once; the fresh list from
//! the TV replaces it quietly when it arrives.

use crate::{app_artwork::Source, model::App};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Deserialize, Serialize, PartialEq)]
struct Cached {
    id: String,
    title: String,
    brand: String,
    category: String,
    icon: Option<Source>,
}

/// `preferences.apps.json` beside `preferences.json`, so Delete all data removes it too.
pub fn path(preferences: &Path) -> PathBuf {
    preferences.with_extension("apps.json")
}

pub fn load(path: &Path) -> Vec<App> {
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    let cached: Vec<Cached> = serde_json::from_slice(&bytes).unwrap_or_default();
    cached
        .into_iter()
        .filter(|app| crate::model::valid_app_id(&app.id))
        .map(|app| App {
            id: app.id,
            title: app.title,
            brand: app.brand,
            category: app.category,
            icon: app.icon,
            mark: "",
        })
        .collect()
}

/// Saves the list when it changed; custom tiles come from the preferences and are left out.
pub fn save(path: &Path, apps: &[App]) {
    let cached: Vec<Cached> = apps
        .iter()
        .filter(|app| !app.id.starts_with(crate::model::CUSTOM_TILE_PREFIX))
        .map(|app| Cached {
            id: app.id.clone(),
            title: app.title.clone(),
            brand: app.brand.clone(),
            category: app.category.clone(),
            icon: app.icon.clone(),
        })
        .collect();
    let Ok(bytes) = serde_json::to_vec(&cached) else {
        return;
    };
    if std::fs::read(path).is_ok_and(|old| old == bytes) {
        return;
    }
    if let Err(error) = crate::storage::write_atomic(path, &bytes) {
        eprintln!("Luma app cache: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_list_survives_a_restart_without_custom_tiles() {
        let directory = std::env::temp_dir().join(format!("luma-app-cache-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let preferences = directory.join("preferences.json");
        let path = path(&preferences);
        assert_eq!(path.file_name().unwrap(), "preferences.apps.json");
        assert!(load(&path).is_empty());
        let apps = vec![
            App::new("netflix", "Netflix"),
            App::new(&format!("{}1", crate::model::CUSTOM_TILE_PREFIX), "Lights"),
        ];
        save(&path, &apps);
        let loaded = load(&path);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "netflix");
        assert_eq!(loaded[0].title, "Netflix");
        assert_eq!(loaded[0].brand, apps[0].brand);
        std::fs::write(&path, b"not json").unwrap();
        assert!(load(&path).is_empty());
        let _ = std::fs::remove_dir_all(&directory);
    }
}
