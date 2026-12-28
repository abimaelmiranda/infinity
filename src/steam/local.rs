//! O que dá para saber sem internet: jogos instalados, tempo jogado e capas em cache.
use super::vdf::{self, Vdf};
use crate::{model::Art, system::launchers};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

/// Redistribuíveis: aparece como "instalado", mas não é jogo.
const STEAMWORKS_COMMON: u32 = 228980;
const FULLY_INSTALLED: u64 = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub appid: u32,
    pub name: String,
    pub dir: PathBuf,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Played {
    pub minutes: u64,
    pub last: u64,
}

/// Pasta da Steam. `INFINITY_STEAM` aponta para outra, para testar sem mexer na de verdade.
pub fn root() -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("INFINITY_STEAM") {
        return Some(Path::new(&root).components().collect());
    }
    launchers::steam()
}

fn read(path: &Path) -> Option<Vdf> {
    vdf::parse(&String::from_utf8_lossy(&fs::read(path).ok()?))
}

/// Bibliotecas da Steam com o número que o cliente usa para cada uma.
pub fn libraries(root: &Path) -> Vec<(u32, PathBuf)> {
    let mut list: Vec<(u32, PathBuf)> = Vec::new();
    if let Some(file) = read(&root.join("steamapps/libraryfolders.vdf")) {
        for (index, folder) in file.get("libraryfolders").map_or(&[][..], Vdf::entries) {
            if let (Ok(index), Some(path)) = (index.parse(), folder.text("path")) {
                list.push((index, PathBuf::from(path)));
            }
        }
    }
    if list.is_empty() {
        list.push((0, root.to_path_buf()));
    }
    list
}

pub(super) struct Manifest {
    /// Pasta `steamapps` onde ele está.
    pub apps: PathBuf,
    pub appid: u32,
    pub state: Vdf,
}

impl Manifest {
    pub fn is_installed(&self) -> bool {
        self.state.number("StateFlags") & FULLY_INSTALLED != 0
    }
}

/// O jogo ocupa lugar neste PC, instalado ou pela metade. Olha só se o manifesto existe, porque
/// a Steam o reescreve e uma leitura no meio disso falharia.
pub fn is_present(root: &Path, appid: u32) -> bool {
    let name = format!("steamapps/appmanifest_{appid}.acf");
    root.join(&name).exists() || libraries(root).iter().any(|(_, path)| path.join(&name).exists())
}

pub(super) fn manifests(root: &Path) -> Vec<Manifest> {
    let mut list: Vec<Manifest> = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    folders.extend(libraries(root).into_iter().map(|(_, path)| path));
    for folder in folders {
        let apps = folder.join("steamapps");
        // Um HD externo desconectado simplesmente não contribui com jogos.
        for entry in fs::read_dir(&apps).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let Some(file) = read(&entry.path()) else { continue };
            let Some(state) = file.get("AppState") else { continue };
            let appid = state.number("appid") as u32;
            if appid != 0 && appid != STEAMWORKS_COMMON && list.iter().all(|other| other.appid != appid) {
                list.push(Manifest { apps: apps.clone(), appid, state: state.clone() });
            }
        }
    }
    list
}

pub fn installed(root: &Path) -> Vec<Installed> {
    manifests(root)
        .into_iter()
        .filter(Manifest::is_installed)
        .filter_map(|manifest| {
            let dir = manifest.apps.join("common").join(manifest.state.text("installdir")?);
            Some(Installed { appid: manifest.appid, name: manifest.state.text("name")?.into(), dir })
        })
        .collect()
}

/// Pasta de dados do usuário que usou a Steam por último neste PC.
fn last_user(root: &Path) -> Option<PathBuf> {
    fs::read_dir(root.join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter_map(|path| Some((fs::metadata(path.join("config/localconfig.vdf")).ok()?.modified().ok()?, path)))
        .max()
        .map(|(_, path)| path)
}

/// Número curto da conta desse usuário, usado nos nomes de arquivo da Steam.
pub fn account(root: &Path) -> Option<u32> {
    last_user(root)?.file_name()?.to_str()?.parse().ok()
}

/// Tempo jogado do usuário que usou a Steam por último neste PC.
pub fn played(root: &Path) -> HashMap<u32, Played> {
    let Some(file) = last_user(root).and_then(|user| read(&user.join("config/localconfig.vdf"))) else {
        return HashMap::new();
    };
    let apps = file.path(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]);
    apps.map_or(&[][..], Vdf::entries)
        .iter()
        .filter_map(|(id, app)| {
            let played = Played { minutes: app.number("Playtime"), last: app.number("LastPlayed") };
            (played != Played::default()).then_some((id.parse().ok()?, played))
        })
        .collect()
}

/// Capas que a própria Steam já baixou. Os arquivos ficam na pasta do app ou em
/// uma subpasta com hash, dependendo da idade do jogo.
pub fn cached_art(root: &Path, appid: u32) -> Art {
    let dir = root.join("appcache/librarycache").join(appid.to_string());
    let mut art = Art::default();
    let mut folders = vec![dir.clone()];
    folders.extend(fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    for folder in folders {
        let find = |name: &str| Some(folder.join(name)).filter(|path| path.is_file());
        art.cover = art.cover.or_else(|| find("library_600x900.jpg")).or_else(|| find("library_capsule.jpg"));
        art.hero = art.hero.or_else(|| find("library_hero.jpg"));
        art.logo = art.logo.or_else(|| find("logo.png"));
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn descobre_jogos_em_varias_bibliotecas() {
        let dir = tempfile::tempdir().unwrap();
        let (root, other) = (dir.path().join("steam"), dir.path().join("outra"));
        let escaped = other.display().to_string().replace('\\', "\\\\");
        write(
            root.join("steamapps/libraryfolders.vdf"),
            &format!(
                "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{escaped}\" }} \"1\" {{ \"path\" \"Q:\\\\nao-existe\" }} }}"
            ),
        );
        let manifest = |id: u32, flags: u32| {
            format!(
                "\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"Jogo {id}\" \"StateFlags\" \"{flags}\" \"installdir\" \"J{id}\" }}"
            )
        };
        write(root.join("steamapps/appmanifest_228980.acf"), &manifest(228980, 4));
        write(root.join("steamapps/appmanifest_1.acf"), &manifest(1, 6));
        write(other.join("steamapps/appmanifest_2.acf"), &manifest(2, 4));
        write(other.join("steamapps/appmanifest_3.acf"), &manifest(3, 1026));
        let mut ids: Vec<_> = installed(&root).into_iter().map(|game| game.appid).collect();
        ids.sort();
        assert_eq!(ids, [1, 2], "ignora redistribuível e download pela metade");
        assert_eq!(libraries(&root).iter().map(|(index, _)| *index).collect::<Vec<_>>(), [0, 1]);
        assert!(is_present(&root, 3) && is_present(&root, 1) && !is_present(&root, 99));
    }

    #[test]
    fn le_tempo_jogado() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path().join("userdata/1/config/localconfig.vdf"),
            r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" {
                "7" { "cloud" { "x" "y" } } "480" { "LastPlayed" "1674359760" "Playtime" "199" } } } } } }"#,
        );
        let played = played(dir.path());
        assert_eq!(played.len(), 1);
        assert_eq!(played[&480], Played { minutes: 199, last: 1674359760 });
    }

    #[test]
    fn acha_arte_na_subpasta_com_hash() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path().join("appcache/librarycache/9/abc/library_capsule.jpg"), "x");
        write(dir.path().join("appcache/librarycache/9/logo.png"), "x");
        let art = cached_art(dir.path(), 9);
        assert!(art.cover.is_some() && art.logo.is_some() && art.hero.is_none());
    }
}
