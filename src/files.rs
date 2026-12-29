//! Pastas e arquivos para o navegador interno.
use crate::{
    model::fold,
    system::{self, disks},
    t,
};
use anyhow::{Result, anyhow};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Folder,
    /// Tamanho em bytes.
    File(u64),
    /// Espaço livre em bytes.
    Drive(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
}

/// Ponto de partida: pastas do usuário e discos.
pub fn places() -> Vec<Entry> {
    let user = [
        (t!("Área de Trabalho"), dirs::desktop_dir()),
        (t!("Downloads"), dirs::download_dir()),
        (t!("Imagens"), dirs::picture_dir()),
        (t!("Documentos"), dirs::document_dir()),
    ];
    let folders = user.into_iter().filter_map(|(name, path)| {
        Some(Entry { name: name.into(), path: path.filter(|path| path.is_dir())?, kind: Kind::Folder })
    });
    let drives = disks::list();
    let drives =
        drives.into_iter().map(|disk| Entry { name: disk.name, path: disk.root, kind: Kind::Drive(disk.free) });
    folders.chain(drives).collect()
}

/// Soma dos arquivos de uma pasta, sem seguir atalhos para fora dela. `None` quando ela não abre.
pub fn folder_size(folder: &Path) -> Option<u64> {
    let mut total = 0;
    let mut pending: Vec<fs::ReadDir> = vec![fs::read_dir(folder).ok()?];
    while let Some(entries) = pending.pop() {
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                pending.extend(fs::read_dir(entry.path()));
            } else if kind.is_file() {
                total += entry.metadata().map_or(0, |data| data.len());
            }
        }
    }
    Some(total)
}

/// Pastas e depois arquivos com uma dessas extensões, em ordem alfabética. Sem extensões, só pastas.
pub fn list(dir: &Path, extensions: &[&str]) -> Result<Vec<Entry>> {
    let entries = fs::read_dir(dir).map_err(|error| match error.kind() {
        std::io::ErrorKind::PermissionDenied => {
            anyhow!(t!("o {system} não permitiu abrir essa pasta", system = system::NAME))
        }
        std::io::ErrorKind::NotFound => anyhow!(t!("essa pasta não existe mais")),
        _ => anyhow!(t!("não foi possível ler essa pasta")),
    })?;
    let mut found: Vec<Entry> = entries
        .flatten()
        .filter_map(|entry| {
            // Segue atalhos de pasta; `entry.metadata` não seguiria.
            let path = entry.path();
            let own = entry.metadata().ok()?;
            if disks::is_hidden(&path, &own) {
                return None;
            }
            let target = fs::metadata(&path).ok()?;
            let kind = if target.is_dir() {
                Kind::Folder
            } else {
                let extension = path.extension()?.to_str()?;
                extensions.iter().find(|known| known.eq_ignore_ascii_case(extension))?;
                Kind::File(target.len())
            };
            Some(Entry { name: entry.file_name().to_string_lossy().into_owned(), path, kind })
        })
        .collect();
    found.sort_by_cached_key(|entry| (entry.kind != Kind::Folder, fold(&entry.name)));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lista_pastas_antes_e_filtra_extensao() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("Zelda")).unwrap();
        for name in ["b.EXE", "a.exe", "leia.txt", "sem-extensao"] {
            fs::write(dir.path().join(name), "x").unwrap();
        }
        let names = |extensions: &[&str]| -> Vec<String> {
            list(dir.path(), extensions).unwrap().into_iter().map(|entry| entry.name).collect()
        };
        assert_eq!(names(&["exe"]), ["Zelda", "a.exe", "b.EXE"]);
        assert_eq!(names(&[]), ["Zelda"]);
        assert!(list(&dir.path().join("nada"), &[]).is_err());
    }

    #[test]
    fn soma_as_subpastas() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("a/b")).unwrap();
        fs::write(dir.path().join("um"), [0; 10]).unwrap();
        fs::write(dir.path().join("a/b/dois"), [0; 32]).unwrap();
        assert_eq!(folder_size(dir.path()), Some(42));
        assert_eq!(folder_size(&dir.path().join("nada")), None);
    }

    #[test]
    fn discos_aparecem() {
        assert!(places().iter().any(|entry| matches!(entry.kind, Kind::Drive(free) if free > 0)));
    }
}
