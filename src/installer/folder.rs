//! Onde o Infinity pode ser instalado.
//!
//! Ao instalar, o Velopack apaga o que houver na pasta. Por isso ela é sempre só do Infinity: a pessoa escolhe onde, e o
//! nome vai no fim. Uma que já tenha outras coisas é recusada.
use super::{NAME, current};
use crate::{
    install,
    system::disks::{self, Disk},
    t,
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Os programas ocupam uns 60 MB; o resto é folga para capas e atualizações.
const NEEDED: u64 = 500 << 20;

/// Uma pasta sugerida.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub folder: PathBuf,
    /// Bytes livres no disco.
    pub free: u64,
    /// Já há um Infinity nela.
    pub installed: bool,
}

/// Onde ele já está instalado, para atualizar.
pub fn installed_place() -> Option<Place> {
    current().map(|folder| Place { free: disks::free_space(&folder).unwrap_or(0), folder, installed: true })
}

/// As sugestões, com a melhor primeiro. Se ele já está instalado, é só lá: outra pasta deixaria duas cópias.
pub fn places() -> Vec<Place> {
    installed_place().map_or_else(|| suggest(disks::list()), |place| vec![place])
}

/// Uma por disco do PC, do que tem mais espaço para o que tem menos.
fn suggest(disks: Vec<Disk>) -> Vec<Place> {
    let place = |disk: Disk| {
        let folder = disk.root.join(NAME);
        Place { free: disk.free, installed: install::is_installed(&folder), folder }
    };
    let mut places: Vec<Place> = disks.into_iter().filter(|disk| disk.fixed).map(place).collect();
    places.retain(|place| place.free >= NEEDED && is_ours(&place.folder));
    places.sort_by_key(|place| std::cmp::Reverse(place.free));
    places
}

/// A pasta do Infinity dentro da que a pessoa escolheu, já conferida.
pub fn choose(inside: &Path) -> Result<PathBuf> {
    let named = inside.file_name().is_some_and(|name| name.eq_ignore_ascii_case(NAME));
    let folder = if named { inside.to_path_buf() } else { inside.join(NAME) };
    check(&folder)?;
    Ok(folder)
}

/// Vazia, inexistente ou já do Infinity.
fn is_ours(folder: &Path) -> bool {
    match fs::read_dir(folder) {
        Ok(mut entries) => entries.next().is_none() || install::is_installed(folder),
        Err(_) => !folder.exists(),
    }
}

pub(super) fn check(folder: &Path) -> Result<()> {
    ensure!(is_ours(folder), t!("{path} já tem outras coisas; escolha outra pasta", path = folder.display()));
    let parent = folder.parent().context(t!("escolha uma pasta dentro do disco"))?;
    let free = disks::free_space(parent).unwrap_or(0);
    ensure!(free >= NEEDED, t!("não há espaço nesse disco; o Infinity precisa de 500 MB livres"));
    if !folder.exists() {
        // Só para saber se pode: quem cria de verdade é o Velopack.
        fs::create_dir(folder).with_context(|| t!("sem permissão para gravar em {path}", path = parent.display()))?;
        _ = fs::remove_dir(folder);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nunca_escolhe_uma_pasta_com_outras_coisas() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("jogo.exe"), "x").unwrap();
        let folder = dir.path().join("Infinity");
        assert_eq!(choose(dir.path()).unwrap(), folder, "o nome vai no fim");
        assert!(!folder.exists(), "conferir não deixa rastro");
        fs::create_dir(&folder).unwrap();
        assert_eq!(choose(&folder).unwrap(), folder, "e não se repete");
        fs::write(folder.join("save.dat"), "x").unwrap();
        assert!(choose(dir.path()).is_err());
        assert!(folder.join("save.dat").is_file());
        fs::create_dir(folder.join("current")).unwrap();
        fs::write(folder.join("current/infinity.exe"), "").unwrap();
        fs::write(folder.join("Update.exe"), "").unwrap();
        assert!(choose(dir.path()).is_ok(), "uma instalação do Infinity pode ser trocada");
        assert!(choose(&dir.path().join("sumiu")).is_err());
    }

    #[test]
    fn sugere_o_disco_do_pc_com_mais_espaco() {
        let dir = tempfile::tempdir().unwrap();
        let disk = |name: &str, free: u64, fixed| {
            let root = dir.path().join(name);
            fs::create_dir_all(&root).unwrap();
            Disk { name: name.into(), root, free: free << 30, fixed }
        };
        let list = vec![disk("C", 80, true), disk("D", 900, true), disk("E", 2000, false), disk("F", 0, true)];
        let found: Vec<_> = suggest(list).into_iter().map(|place| place.folder).collect();
        assert_eq!(found, [dir.path().join("D/Infinity"), dir.path().join("C/Infinity")]);
    }
}
