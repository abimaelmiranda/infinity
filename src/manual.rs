//! Jogos fora das lojas: escolher um executável ou varrer uma pasta.
use crate::{
    model::{Game, Launch, Source},
    storage::Storage,
    system::{RUNNABLE, disks},
    t,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAX_DEPTH: usize = 4;
/// Programas auxiliares que acompanham jogos e nunca são o jogo.
const NOISE: [&str; 22] = [
    "emuladores",
    "recomps",
    "unins",
    "setup",
    "install",
    "redist",
    "vcredist",
    "vc_red",
    "dxweb",
    "directx",
    "dotnet",
    "crash",
    "report",
    "update",
    "helper",
    "quicksfv",
    "testapp",
    "cefsharp",
    "subprocess",
    "unitycrash",
    "easyanticheat",
    "touchup",
];

pub fn is_runnable(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| RUNNABLE.iter().any(|known| known.eq_ignore_ascii_case(ext)))
}

pub fn game(path: PathBuf, title: String) -> Game {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    let install_dir = watch_dir(&path);
    let launch = Launch::Exe { path, args: String::new() };
    Game {
        installed: true,
        install_dir,
        added: crate::model::now(),
        custom_title: true,
        ..Game::new(format!("manual:{nanos}"), Source::Manual, title, launch)
    }
}

/// Troca somente o arquivo de início e a pasta usada para acompanhar o jogo.
pub fn change_entrypoint(game: &mut Game, path: PathBuf) -> bool {
    if game.source != Source::Manual || !is_runnable(&path) || !path.is_file() {
        return false;
    }
    let Launch::Exe { path: current, .. } = &mut game.launch else { return false };
    game.install_dir = watch_dir(&path);
    game.installed = true;
    *current = path;
    true
}

/// Pasta cujos processos contam como "o jogo está aberto". Pastas genéricas ficam de
/// fora, senão qualquer programa dentro delas contaria como tempo jogado.
fn watch_dir(path: &Path) -> Option<PathBuf> {
    let extension = path.extension()?.to_str()?.to_lowercase();
    if extension == "lnk" || extension == "url" {
        return None;
    }
    let dir = path.parent()?;
    let shared = [
        "windows",
        "system32",
        "program files",
        "program files (x86)",
        "desktop",
        "downloads",
        "documents",
        "games",
        "jogos",
    ];
    let name = dir.file_name()?.to_str()?.to_lowercase();
    (!shared.contains(&name.as_str())).then(|| dir.to_path_buf())
}

/// "GTA - The Original Trilogy\Launcher.exe" vira "GTA - The Original Trilogy".
pub fn guess_title(path: &Path) -> String {
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or(t!("Jogo"));
    let generic = ["launcher", "game", "start", "play", "main", "run", "client", "app", "bin"];
    // A trilogia clássica do GTA usa siglas que nenhuma loja reconhece.
    match stem.to_lowercase().replace(['-', '_', ' '], "").as_str() {
        "gta3" | "gtaiii" => return "Grand Theft Auto III".into(),
        "gtavc" => return "Grand Theft Auto: Vice City".into(),
        "gtasa" => return "Grand Theft Auto: San Andreas".into(),
        _ => {}
    }
    let folder = path.parent().and_then(|dir| dir.file_name()).and_then(|name| name.to_str());
    let raw = match folder {
        Some(folder) if generic.contains(&stem.to_lowercase().as_str()) => folder,
        _ => stem,
    };
    prettify(raw)
}

fn prettify(raw: &str) -> String {
    let cut = raw.split(['[', '(']).next().filter(|part| !part.trim().is_empty()).unwrap_or(raw);
    let mut text = String::new();
    let mut previous = ' ';
    for c in cut.replace(['_', '.'], " ").chars() {
        // "HollowKnight" → "Hollow Knight"
        if c.is_uppercase() && previous.is_lowercase() {
            text.push(' ');
        }
        text.push(c);
        previous = c;
    }
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|word| {
            !["win64", "win32", "x64", "x86", "shipping", "-win64-shipping"].contains(&word.to_lowercase().as_str())
        })
        .collect();
    let text = words.join(" ");
    let text = text.trim_end_matches("-Win64-Shipping").trim();
    if text.is_empty() { raw.into() } else { text.into() }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub path: PathBuf,
    pub title: String,
    pub size: u64,
}

/// Executáveis que parecem jogos, os mais prováveis primeiro. Entre vários no mesmo
/// diretório fica só o maior.
pub fn scan(root: &Path) -> Vec<Candidate> {
    let mut found = Vec::new();
    walk(root, 0, &mut found);
    found.sort_by(|a: &Candidate, b| a.path.parent().cmp(&b.path.parent()).then(b.size.cmp(&a.size)));
    found.dedup_by(|next, kept| next.path.parent() == kept.path.parent());
    found.sort_by_key(|candidate| (candidate.path.components().count(), std::cmp::Reverse(candidate.size)));
    found
}

/// Uma pasta nossa dentro da primeira pasta de jogos do PC ou, sem nenhuma, junto dos dados do app.
pub fn shelf(storage: &Storage, name: &str) -> PathBuf {
    usual_folders().into_iter().next().unwrap_or_else(|| storage.root.clone()).join(name)
}

/// Pastas "Games" e "Jogos" na raiz de cada disco.
pub fn usual_folders() -> Vec<PathBuf> {
    let folders = disks::list().into_iter().flat_map(|disk| ["Games", "Jogos"].map(|name| disk.root.join(name)));
    folders.filter(|path| path.is_dir()).collect()
}

fn walk(dir: &Path, depth: usize, found: &mut Vec<Candidate>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if NOISE.iter().any(|noise| name.contains(noise)) || name.starts_with(['_', '.', '$']) {
            continue;
        }
        // `is_dir` é falso para junções e links, o que evita ciclos.
        if kind.is_dir() && depth < MAX_DEPTH {
            walk(&path, depth + 1, found);
        } else if kind.is_file() && name.ends_with(".exe") {
            let size = entry.metadata().map_or(0, |meta| meta.len());
            found.push(Candidate { title: guess_title(&path), path, size });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titulos() {
        let title = |path: &str| guess_title(Path::new(path));
        assert_eq!(title("D:/Games/GTA - The Original Trilogy/Launcher.exe"), "GTA - The Original Trilogy");
        assert_eq!(title("D:/x/HollowKnight.exe"), "Hollow Knight");
        assert_eq!(title("D:/x/Stray-Win64-Shipping.exe"), "Stray");
        assert_eq!(title("D:/x/gta-sa.exe"), "Grand Theft Auto: San Andreas");
        assert_eq!(title("D:/Celeste [FitGirl]/game.exe"), "Celeste");
    }

    #[test]
    fn varredura_ignora_instaladores() {
        let dir = tempfile::tempdir().unwrap();
        let write = |path: &str, size: usize| {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, vec![0; size]).unwrap();
        };
        write("Jogo/jogo.exe", 100);
        write("Jogo/menor.exe", 10);
        write("Jogo/unins000.exe", 900);
        write("Jogo/_Redist/vcredist.exe", 900);
        write("Jogo/leia.txt", 1);
        let found = scan(dir.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "jogo");
    }

    #[test]
    fn troca_arquivo_sem_perder_dados_do_jogo() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("game.exe");
        let folder = dir.path().join("outro local");
        fs::create_dir(&folder).unwrap();
        let script = folder.join(if cfg!(windows) { "Start.CMD" } else { "start.sh" });
        fs::write(&script, "").unwrap();
        let mut game = game(old, "Meu jogo".into());
        game.favorite = true;
        game.playtime_secs = 42;
        let id = game.id.clone();
        if let Launch::Exe { args, .. } = &mut game.launch {
            *args = "--test".into();
        }
        assert!(!change_entrypoint(&mut game, folder.join("missing.exe")));
        assert!(change_entrypoint(&mut game, script.clone()));
        assert_eq!(game.id, id);
        assert_eq!(game.title, "Meu jogo");
        assert!(game.favorite && game.installed);
        assert_eq!(game.playtime_secs, 42);
        assert_eq!(game.install_dir, Some(folder));
        assert!(matches!(game.launch, Launch::Exe { path, args } if path == script && args == "--test"));
    }

    #[test]
    fn pasta_generica_nao_e_vigiada() {
        assert!(watch_dir(Path::new("C:/Users/x/Downloads/a.exe")).is_none());
        assert!(watch_dir(Path::new("/a.exe")).is_none());
        assert!(watch_dir(Path::new("D:/Games/Celeste/a.exe")).is_some());
    }
}
