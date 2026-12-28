//! Reconhece um jogo com anti-cheat pelos arquivos dele. Serve para avisar antes de pôr o contador dentro do jogo.
use crate::model::{Game, Launch};
use std::{fs, path::Path};

/// Começo do nome de um arquivo ou pasta, em minúsculas, e a quem pertence.
const MARKS: [(&str, &str); 18] = [
    ("easyanticheat", "Easy Anti-Cheat"),
    ("eac_launcher", "Easy Anti-Cheat"),
    ("start_protected_game", "Easy Anti-Cheat"),
    ("battleye", "BattlEye"),
    ("beclient", "BattlEye"),
    ("beservice", "BattlEye"),
    ("eaanticheat", "EA AntiCheat"),
    ("anticheatexpert", "Anti-Cheat Expert"),
    ("ace-base", "Anti-Cheat Expert"),
    ("gameguard", "nProtect GameGuard"),
    ("gamemon.des", "nProtect GameGuard"),
    ("xigncode", "XIGNCODE3"),
    ("punkbuster", "PunkBuster"),
    ("pbsvc", "PunkBuster"),
    ("randgrid", "Ricochet"),
    ("vanguard", "Vanguard"),
    ("equ8", "EQU8"),
    ("mhyprot", "mhyprot"),
];

/// Jogos com o VAC, que não deixa arquivo na pasta: CS2, Dota 2, TF2, CS 1.6, CS Source, DoD Source, L4D, L4D2, GMod e
/// Rust.
const VAC: [u32; 10] = [730, 570, 440, 10, 240, 300, 500, 550, 4000, 252_490];
/// Os arquivos do anti-cheat ficam perto da raiz ou do executável.
const DEPTH: usize = 4;

/// O nome do anti-cheat. `None` quer dizer que nenhum conhecido foi achado, não que não exista.
pub fn find(game: &Game) -> Option<&'static str> {
    if game.steam_appid.is_some_and(|appid| VAC.contains(&appid)) {
        return Some("Valve Anti-Cheat");
    }
    let beside = match &game.launch {
        Launch::Exe { path, .. } => path.parent(),
        _ => None,
    };
    search(game.install_dir.as_deref().or(beside)?, DEPTH)
}

fn search(folder: &Path, depth: usize) -> Option<&'static str> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if let Some((_, owner)) = MARKS.iter().find(|(mark, _)| name.starts_with(mark)) {
            return Some(owner);
        }
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            folders.push(entry.path());
        }
    }
    if depth == 0 { None } else { folders.iter().find_map(|folder| search(folder, depth - 1)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Source;

    #[test]
    fn reconhece_pelos_arquivos_e_pela_lista() {
        let dir = tempfile::tempdir().unwrap();
        let launch = Launch::Exe { path: dir.path().join("jogo.exe"), args: String::new() };
        let mut game = Game::new("manual:1".into(), Source::Manual, "Jogo".into(), launch);
        fs::create_dir_all(dir.path().join("Engine/Binaries")).unwrap();
        assert_eq!(find(&game), None);
        fs::write(dir.path().join("Engine/Binaries/BEClient_x64.dll"), "").unwrap();
        assert_eq!(find(&game), Some("BattlEye"));
        game.steam_appid = Some(730);
        assert_eq!(find(&game), Some("Valve Anti-Cheat"));
    }
}
