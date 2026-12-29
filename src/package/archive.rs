//! Abre os pacotes .zip e .7z e passa os arquivos para o lugar.
use crate::{language::translate, later, t};
use anyhow::{Context, Result};
use std::{
    fs::{self, File},
    io,
    path::{Component, Path, PathBuf},
};

/// Só nomes comuns: nada de raiz, disco ou "..", que sairiam da pasta de destino.
pub(crate) fn inside(dir: &Path, name: &str) -> Option<PathBuf> {
    let name = name.replace('\\', "/");
    let path = Path::new(&name);
    // Dois-pontos são de um disco ou de um conteúdo escondido no arquivo, coisas que um pacote não tem.
    let stays = path.components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    (stays && !name.contains(':')).then(|| dir.join(path))
}

pub(crate) fn unpack(archive: &Path, target: &Path, seven: bool) -> Result<()> {
    const BROKEN: &str = later!("o pacote baixado não abriu");
    fs::create_dir_all(target)?;
    if seven {
        sevenz_rust2::decompress_file_with_extract_fn(archive, target, |entry, reader, _| {
            let Some(path) = inside(target, entry.name()) else {
                return Err(sevenz_rust2::Error::Other(t!("nome de arquivo suspeito").into()));
            };
            if entry.is_directory() {
                fs::create_dir_all(path)?;
            } else {
                write_entry(&path, reader)?;
            }
            Ok(true)
        })
        .context(translate(BROKEN))?;
        return Ok(());
    }
    let mut zip = zip::ZipArchive::new(File::open(archive)?).context(translate(BROKEN))?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).context(translate(BROKEN))?;
        let path = inside(target, &entry.name().context(translate(BROKEN))?)
            .context(t!("o pacote tem um nome de arquivo suspeito"))?;
        // Pacotes montados no Windows às vezes marcam a pasta com a barra dele.
        if entry.is_dir() || entry.name().is_ok_and(|name| name.ends_with('\\')) {
            fs::create_dir_all(path)?;
        } else {
            write_entry(&path, &mut entry).context(translate(BROKEN))?;
        }
    }
    Ok(())
}

fn write_entry(path: &Path, reader: &mut (impl io::Read + ?Sized)) -> io::Result<()> {
    fs::create_dir_all(path.parent().expect("dentro do destino"))?;
    io::copy(reader, &mut File::create(path)?).map(|_| ())
}

/// Muitos pacotes trazem tudo dentro de uma pasta com a versão no nome.
pub(crate) fn single_folder(dir: PathBuf) -> PathBuf {
    let entries: Vec<_> = fs::read_dir(&dir).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    match &entries[..] {
        [only] if only.is_dir() => only.clone(),
        _ => dir,
    }
}

/// O mais curto ganha: "Dolphin.exe" vem antes de "DolphinTool.exe".
pub(crate) fn find_program(dir: &Path, prefix: &str) -> Option<PathBuf> {
    let names = fs::read_dir(dir).ok()?.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
    let programs = names.filter(|name| {
        let name = name.to_lowercase();
        name.starts_with(prefix) && name.ends_with(".exe")
    });
    programs.min_by_key(String::len).map(PathBuf::from)
}

/// Passa tudo para o destino, trocando o que já existe e deixando o resto.
pub(crate) fn move_over(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            move_over(&entry.path(), &target)?;
        } else {
            relocate(&entry.path(), &target)
                .with_context(|| t!("não foi possível salvar {path}", path = target.display()))?;
        }
    }
    Ok(())
}

/// A pasta de destino pode ser uma ligação para outro disco, e entre discos só dá para copiar.
fn relocate(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => fs::copy(from, to).map(drop),
        result => result,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn write(path: PathBuf, data: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    pub fn zip_with<T: AsRef<[u8]>>(files: &[(&str, T)]) -> Vec<u8> {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, data) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(data.as_ref()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn pacote_nao_escreve_fora_da_pasta() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        fs::write(&archive, zip_with(&[("../fora.txt", "x")])).unwrap();
        assert!(unpack(&archive, &dir.path().join("dentro"), false).is_err());
        assert!(!dir.path().join("fora.txt").exists());
        for name in ["C:\\x", "/x", "a/../../x", "\\\\servidor\\x", "a.txt:b"] {
            assert!(inside(dir.path(), name).is_none(), "{name}");
        }
    }

    #[test]
    fn abre_zip_com_a_barra_do_windows() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        fs::write(&archive, zip_with(&[("jogo\\pasta\\", ""), ("jogo\\pasta\\a.txt", "x")])).unwrap();
        let target = dir.path().join("aberto");
        unpack(&archive, &target, false).unwrap();
        assert_eq!(fs::read(single_folder(target).join("pasta/a.txt")).unwrap(), b"x");
    }

    /// O `tar` do Windows cria o 7z; no Linux, o `bsdtar`, que é o mesmo programa.
    #[test]
    fn abre_7z() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path().join("mGBA-1/mGBA.exe"), b"programa");
        let windows = std::env::var_os("SystemRoot");
        let tar = windows.map_or("bsdtar".into(), |root| Path::new(&root).join("System32/tar.exe"));
        let made = std::process::Command::new(tar)
            .current_dir(dir.path())
            .args(["--format", "7zip", "-cf", "a.7z", "mGBA-1"])
            .status();
        assert!(made.unwrap().success());
        let target = dir.path().join("aberto");
        unpack(&dir.path().join("a.7z"), &target, true).unwrap();
        let folder = single_folder(target);
        assert_eq!(find_program(&folder, "mgba"), Some("mGBA.exe".into()));
        assert_eq!(fs::read(folder.join("mGBA.exe")).unwrap(), b"programa");
    }
}
