//! Jogos instalados pelo Epic Games Launcher, lidos dos manifestos `.item`.
use super::Identity;
use crate::{model::Game, system::launchers};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Manifest {
    display_name: String,
    app_name: String,
    catalog_namespace: String,
    catalog_item_id: String,
    install_location: PathBuf,
    #[serde(default)]
    launch_executable: String,
    #[serde(default)]
    app_categories: Vec<String>,
    #[serde(default, rename = "bIsIncompleteInstall")]
    incomplete: bool,
}

pub fn installed() -> Vec<Game> {
    launchers::epic_data().map_or_else(Vec::new, |data| read(&data.join("Manifests")))
}

fn read(dir: &Path) -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().extension().is_none_or(|ext| !ext.eq_ignore_ascii_case("item")) {
            continue;
        }
        let Some(manifest) =
            fs::read(entry.path()).ok().and_then(|data| serde_json::from_slice::<Manifest>(&data).ok())
        else {
            continue;
        };
        // DLC e plugins da Unreal também têm manifesto, mas não têm o que executar.
        let is_game = !manifest.launch_executable.is_empty()
            && (manifest.app_categories.is_empty() || manifest.app_categories.iter().any(|c| c == "games"));
        if manifest.incomplete || !is_game || !manifest.install_location.is_dir() {
            continue;
        }
        let identity =
            Identity { namespace: manifest.catalog_namespace, item: manifest.catalog_item_id, app: manifest.app_name };
        let mut game = super::game(&identity, manifest.display_name);
        game.installed = true;
        game.install_dir = Some(manifest.install_location);
        if !games.iter().any(|other| other.id == game.id) {
            games.push(game);
        }
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn le_manifestos_e_ignora_dlc() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, exe: &str, incomplete: bool, categories: &[&str]| {
            let manifest = json!({
                "DisplayName": name, "AppName": name, "CatalogNamespace": "n", "CatalogItemId": "c",
                "InstallLocation": dir.path(), "LaunchExecutable": exe,
                "AppCategories": categories, "bIsIncompleteInstall": incomplete, "FormatVersion": 0,
            });
            fs::write(dir.path().join(format!("{name}.item")), manifest.to_string()).unwrap();
        };
        write("jogo", "a.exe", false, &["public", "games", "applications"]);
        write("dlc", "", false, &["public", "games"]);
        write("engine", "ue.exe", false, &["plugins"]);
        write("baixando", "a.exe", true, &["games"]);
        fs::write(dir.path().join("quebrado.item"), "{").unwrap();
        let games = read(dir.path());
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, "epic:jogo");
        assert!(games[0].installed);
    }
}
