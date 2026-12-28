//! Dos caminhos da lista aos arquivos do disco, e de volta.
use crate::{
    model::{Game, Launch},
    storage::Storage,
    system::compat,
    t,
};
use anyhow::{Result, bail};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};

/// A pasta que a pessoa escolheu, no jeito de escrever da lista.
pub const CHOSEN: &str = "<chosen>";
/// Mais que isso não é save: a pasta escolhida ou a da lista está errada.
const LIMIT: u64 = 1 << 30;
const DEPTH: usize = 12;
/// Pastas onde fica o executável, dentro da do jogo.
const INNER: [&str; 7] = ["bin", "binaries", "win64", "win32", "wingdk", "x64", "x86"];

/// Pastas onde cada jogo tem a sua.
const SHARED: [&str; 3] = ["my games", "saved games", "packages"];

pub struct Found {
    /// Como fica na cópia: o nome da pasta conhecida e o resto, como `winDocuments/My Games/a.sav`.
    pub name: String,
    pub path: PathBuf,
}

/// As pastas conhecidas da lista, neste PC e para este jogo.
pub struct Roots {
    named: Vec<(&'static str, PathBuf)>,
    /// A pasta do jogo e as de dentro dela até o executável: a lista conta a partir de qualquer uma.
    bases: Vec<PathBuf>,
}

impl Roots {
    pub fn of(storage: &Storage, game: &Game) -> Self {
        let mut named = compat::folders(&game.id, &storage.root);
        let folder = game.install_dir.clone().or_else(|| match &game.launch {
            Launch::Exe { path, .. } => path.parent().map(Path::to_path_buf),
            _ => None,
        });
        let bases = folder.map(bases).unwrap_or_default();
        named.extend(bases.last().map(|top| ("base", top.clone())));
        named.extend(game.save_dir.clone().map(|dir| ("chosen", dir)));
        Self { named, bases }
    }

    pub fn find(&self, patterns: &[String]) -> Result<Vec<Found>> {
        let mut paths = BTreeSet::new();
        let mut size = 0;
        for start in patterns.iter().flat_map(|pattern| self.expand(pattern)) {
            collect(&start, 0, &mut size, &mut paths)?;
        }
        Ok(paths.into_iter().filter_map(|path| self.found(path)).collect())
    }

    /// `None` fora das pastas conhecidas.
    pub fn found(&self, path: PathBuf) -> Option<Found> {
        Some(Found { name: self.name(&path)?, path })
    }

    /// Arquivos e pastas que existem e seguem este caminho da lista.
    fn expand(&self, pattern: &str) -> Vec<PathBuf> {
        if pattern == CHOSEN {
            return self.root("chosen").map(Path::to_path_buf).into_iter().collect();
        }
        let pattern = pattern.replace("<root>/<game>", "<base>");
        let Some((place, rest)) = pattern.strip_prefix('<').and_then(|text| text.split_once('>')) else {
            return Vec::new();
        };
        let mut parts: Vec<&str> = rest.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
        for part in &mut parts {
            // O número da conta muda de pessoa para pessoa.
            if ["<storeUserId>", "<osUserName>", "<storeGameId>"].contains(part) {
                *part = "*";
            }
        }
        // Uma pasta conhecida inteira levaria muito mais que o save.
        let whole = parts.iter().all(|part| ["*", "**", "*.*"].contains(part));
        if whole || parts.iter().any(|part| *part == ".." || part.contains('<')) {
            return Vec::new();
        }
        let starts = if place == "base" {
            self.bases.clone()
        } else {
            self.root(place).map(Path::to_path_buf).into_iter().collect()
        };
        starts.iter().flat_map(|start| glob(start, &parts)).filter(|path| !self.is_broad(path)).collect()
    }

    /// Tem mais que o save de um jogo: o disco, a pasta do jogo, a da pessoa e as que todos os jogos dividem.
    pub fn is_broad(&self, folder: &Path) -> bool {
        let known = self.named.iter().filter(|(name, _)| *name != "chosen").any(|(_, root)| root.starts_with(folder));
        let shared =
            folder.file_name().is_none_or(|name| SHARED.iter().any(|shared| name.eq_ignore_ascii_case(shared)));
        known
            || shared
            || (folder.is_dir()
                && folder.parent().is_some_and(|parent| Some(parent) == self.root("home") && !hidden(folder)))
    }

    fn root(&self, wanted: &str) -> Option<&Path> {
        self.named.iter().find(|(name, _)| *name == wanted).map(|(_, path)| path.as_path())
    }

    /// Pela pasta mais específica: `Documentos` também está dentro da pasta da pessoa.
    fn name(&self, path: &Path) -> Option<String> {
        let inside = self.named.iter().filter(|(_, root)| path.starts_with(root));
        let (name, root) = inside.max_by_key(|(_, root)| root.components().count())?;
        let rest = path.strip_prefix(root).ok()?;
        let parts: Option<Vec<&str>> = rest.components().map(|part| part.as_os_str().to_str()).collect();
        Some(format!("{name}/{}", parts?.join("/")))
    }

    /// Onde um arquivo da cópia fica neste PC. `None` se a pasta não existe mais ou o nome tenta sair dela.
    pub fn path(&self, name: &str) -> Option<PathBuf> {
        let (root, rest) = name.split_once('/')?;
        let inside = Path::new(rest).components().all(|part| matches!(part, Component::Normal(_)));
        (inside && !rest.is_empty()).then(|| self.root(root).map(|root| root.join(rest))).flatten()
    }
}

/// Da pasta do executável para fora, até a do jogo.
fn bases(folder: PathBuf) -> Vec<PathBuf> {
    let mut list = vec![folder];
    loop {
        let folder = &list[list.len() - 1];
        let name = folder.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let Some(parent) = folder.parent().filter(|_| INNER.contains(&name.as_str())) else { break };
        // Na Unreal o caminho é `Jogo/Projeto/Binaries/Win64`, e a lista conta a partir de `Jogo`.
        let outer = parent.parent().filter(|outer| name == "binaries" && outer.parent().is_some());
        let next = [Some(parent), outer].into_iter().flatten().map(Path::to_path_buf).collect::<Vec<_>>();
        let last = outer.is_some();
        list.extend(next);
        if last {
            break;
        }
    }
    list
}

fn glob(start: &Path, parts: &[&str]) -> Vec<PathBuf> {
    let Some((part, rest)) = parts.split_first() else { return vec![start.to_path_buf()] };
    if *part == "**" {
        // Nenhuma pasta ou qualquer quantidade delas.
        let mut found = glob(start, rest);
        found.extend(entries(start).filter(|path| is_folder(path)).flat_map(|path| {
            if path.components().count() - start.components().count() > DEPTH { Vec::new() } else { glob(&path, parts) }
        }));
        return found;
    }
    // Procurado mesmo sem `*`, para vir com as maiúsculas do disco: a lista nem sempre as acerta.
    entries(start)
        .filter(|path| path.file_name().is_some_and(|name| fits(&name.to_string_lossy(), part)))
        .flat_map(|path| glob(&path, rest))
        .collect()
}

fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path())
}

/// Na pasta da pessoa, só as que começam com ponto são de um programa.
fn hidden(folder: &Path) -> bool {
    folder.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'))
}

/// Atalhos ficam de fora: levariam a outra parte do disco, ou dariam voltas sem fim.
fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|data| data.is_dir())
}

/// `*` vale por qualquer texto e `?` por uma letra. O Windows não diferencia maiúsculas, nem o Proton.
fn fits(name: &str, pattern: &str) -> bool {
    fn step(name: &[char], pattern: &[char]) -> bool {
        match (pattern.split_first(), name.split_first()) {
            (None, None) => true,
            (Some(('*', rest)), _) => (0..=name.len()).any(|skip| step(&name[skip..], rest)),
            (Some(('?', rest)), Some((_, name))) => step(name, rest),
            (Some((letter, rest)), Some((same, name))) if letter == same => step(name, rest),
            _ => false,
        }
    }
    let letters = |text: &str| text.to_lowercase().chars().collect::<Vec<_>>();
    // "*.*" é qualquer nome, como sempre foi no Windows.
    pattern == "*.*" || step(&letters(name), &letters(pattern))
}

fn collect(path: &Path, depth: usize, size: &mut u64, found: &mut BTreeSet<PathBuf>) -> Result<()> {
    let Ok(data) = fs::symlink_metadata(path) else { return Ok(()) };
    if data.is_dir() && depth <= DEPTH {
        for entry in entries(path) {
            collect(&entry, depth + 1, size, found)?;
        }
    } else if data.is_file() && found.insert(path.to_path_buf()) {
        *size += data.len();
        if *size > LIMIT {
            bail!(t!("a pasta do save tem mais de 1 GB: escolha só a dele, em Opções do jogo > Saves"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots(home: &Path, game: &Path) -> Roots {
        let bases = bases(game.to_path_buf());
        let named = vec![
            ("home", home.to_path_buf()),
            ("winDocuments", home.join("Documentos")),
            ("base", bases.last().unwrap().clone()),
        ];
        Roots { named, bases }
    }

    #[test]
    fn acha_os_arquivos_e_da_nomes_que_valem_em_outro_pc() {
        let dir = tempfile::tempdir().unwrap();
        let (home, game) = (dir.path().join("ana"), dir.path().join("Jogos/Nave/Projeto/Binaries/Win64"));
        let write = |path: PathBuf| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        };
        write(game.join("nave.exe"));
        write(dir.path().join("Jogos/Nave/Projeto/Saved/Slot/1.SAV"));
        write(home.join("Documentos/Nave/765/a.sav"));
        write(home.join("Documentos/Nave/765/fundo/b.sav"));
        write(home.join("Documentos/Nave/765/leia.txt"));
        let roots = roots(&home, &game);
        let names = |patterns: &[&str]| {
            let patterns: Vec<String> = patterns.iter().map(|text| text.to_string()).collect();
            roots.find(&patterns).unwrap().into_iter().map(|found| found.name).collect::<Vec<_>>()
        };
        assert_eq!(names(&["<base>/Projeto/Saved/*/?.sav"]), ["base/Projeto/Saved/Slot/1.SAV"]);
        assert_eq!(
            names(&["<winDocuments>/nave/<storeUserId>/**/*.sav", "<home>/Documentos/Nave/765/a.sav"]),
            ["winDocuments/Nave/765/a.sav", "winDocuments/Nave/765/fundo/b.sav"]
        );
        // A pasta inteira da pessoa ou do jogo nunca é um save.
        for wide in ["<home>", "<home>/", "<base>/*", "<base>/**/*.*", "<winDocuments>/../x", "<root>/userdata", "/etc"]
        {
            assert!(names(&[wide]).is_empty(), "{wide}");
        }
        assert_eq!(roots.path("winDocuments/Nave/a.sav"), Some(home.join("Documentos/Nave/a.sav")));
        for bad in ["winDocuments/../a", "winDocuments/", "chosen/a", "nada"] {
            assert_eq!(roots.path(bad), None, "{bad}");
        }
    }

    #[test]
    fn pasta_com_mais_que_o_save_nao_serve() {
        let dir = tempfile::tempdir().unwrap();
        let (home, game) = (dir.path().join("ana"), dir.path().join("Jogos/Nave"));
        for folder in ["Documentos/My Games/Nave", "Downloads", ".nave"] {
            fs::create_dir_all(home.join(folder)).unwrap();
        }
        fs::create_dir_all(game.join("saves")).unwrap();
        let roots = roots(&home, &game);
        let broad =
            [&home, &game, &home.join("Documentos"), &home.join("Downloads"), &home.join("Documentos/My Games")];
        assert!(broad.into_iter().all(|folder| roots.is_broad(folder)) && roots.is_broad(dir.path()));
        let narrow = [game.join("saves"), home.join("Documentos/My Games/Nave"), home.join(".nave")];
        assert!(!narrow.iter().any(|folder| roots.is_broad(folder)));
        assert!(roots.find(&["<winDocuments>/My Games".into()]).unwrap().is_empty());
    }

    #[test]
    fn sobe_ate_a_pasta_do_jogo() {
        let list = |path| bases(PathBuf::from(path));
        assert_eq!(list("/j/Nave"), ["/j/Nave"].map(PathBuf::from));
        assert_eq!(list("/j/Nave/bin/x64"), ["/j/Nave/bin/x64", "/j/Nave/bin", "/j/Nave"].map(PathBuf::from));
        assert_eq!(list("/j/Nave/P/Binaries/Win64").last(), Some(&PathBuf::from("/j/Nave")));
    }
}
