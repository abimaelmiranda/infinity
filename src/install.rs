//! O app instalado pelo Velopack: onde ele mora, e o que fazer ao ser instalado e removido.
//!
//! A pasta tem `current`, com os programas, trocada inteira a cada atualização, e `dados`, que é da pessoa.
use crate::{folders, storage::Storage, system::startup};
use std::{
    fs,
    path::{Path, PathBuf},
};
use velopack::VelopackApp;

/// Pasta dos dados, ao lado da dos programas.
const DATA: &str = "dados";
const PROGRAMS: &str = "current";
const UPDATER: &str = "Update.exe";

/// Onde o app guarda os dados quando está instalado ou é a versão portátil; `None` para um executável solto.
pub fn data() -> Option<PathBuf> {
    root(&std::env::current_exe().ok()?).map(|root| root.join(DATA))
}

fn root(exe: &Path) -> Option<PathBuf> {
    let programs = exe.parent()?;
    let root = programs.parent()?;
    (programs.file_name()? == PROGRAMS && root.join(UPDATER).is_file()).then(|| root.to_path_buf())
}

/// Precisa ser a primeira coisa do `main`: o instalador abre o app só para isto, e então o Velopack o encerra.
pub fn answer_installer() {
    if let Some(data) = data() {
        match std::env::args().nth(1).as_deref() {
            Some("--veloapp-install") => keep_data(&data),
            Some("--veloapp-uninstall") => leave(data, dirs::document_dir()),
            _ => {}
        }
    }
    VelopackApp::build().run();
}

/// Instalar por cima começa uma pasta nova. A antiga fica ao lado, com um sufixo no nome, e é apagada logo depois daqui.
fn keep_data(data: &Path) {
    let Some(old) = replaced(data).filter(|_| !data.exists()) else { return };
    // Ligar em vez de mover: se a instalação falhar adiante, a pasta antiga volta e precisa estar inteira.
    if folders::mirror(&old, data).is_err() {
        _ = fs::remove_dir_all(data);
        _ = fs::rename(&old, data);
    }
}

/// Os dados da instalação que está sendo trocada.
fn replaced(data: &Path) -> Option<PathBuf> {
    let root = data.parent()?;
    let prefix = format!("{}.", root.file_name()?.to_str()?);
    let siblings = fs::read_dir(root.parent()?).ok()?.flatten();
    let old = siblings.filter(|entry| entry.file_name().to_str().is_some_and(|name| name.starts_with(&prefix)));
    // Mais de uma só se outra instalação foi interrompida: vale a mais nova.
    old.map(|entry| entry.path().join(DATA))
        .filter(|path| path.is_dir())
        .max_by_key(|path| fs::metadata(path).and_then(|info| info.modified()).ok())
}

/// A pasta inteira some em seguida. Vai junto o que o app deixou no sistema, e ficam as cópias dos saves.
fn leave(data: PathBuf, documents: Option<PathBuf>) {
    if startup::enabled() {
        _ = startup::set(false);
    }
    let saves = data.join("saves");
    if let Some(documents) = documents.filter(|_| saves.is_dir()) {
        _ = folders::mirror(&saves, &documents.join("Infinity").join("saves"));
    }
    Storage { root: data }.forget_secrets();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_a_pasta_do_velopack_conta_como_instalada() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(PROGRAMS).join("infinity.exe");
        assert_eq!(root(&exe), None);
        fs::write(dir.path().join(UPDATER), "").unwrap();
        assert_eq!(root(&exe).as_deref(), Some(dir.path()));
        assert_eq!(root(&dir.path().join("release").join("infinity.exe")), None);
    }

    #[test]
    fn instalar_por_cima_mantem_os_dados() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("Infinity.a1B2").join(DATA), dir.path().join("Infinity").join(DATA));
        fs::create_dir_all(dir.path().join("Infinity Outro").join(DATA)).unwrap();
        fs::create_dir_all(new.parent().unwrap()).unwrap();
        keep_data(&new);
        assert!(!new.exists(), "a primeira instalação não tem o que trazer");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("library.json"), "jogos").unwrap();
        keep_data(&new);
        assert!(old.join("library.json").is_file(), "a antiga continua inteira até o fim");
        fs::remove_dir_all(old.parent().unwrap()).unwrap();
        assert_eq!(fs::read_to_string(new.join("library.json")).unwrap(), "jogos");
    }

    #[test]
    fn ao_sair_ficam_so_os_saves() {
        let dir = tempfile::tempdir().unwrap();
        let (data, documents) = (dir.path().join(DATA), dir.path().join("Documentos"));
        let storage = Storage::at(data.clone()).unwrap();
        storage.save_secret("steam", &"sessão").unwrap();
        fs::create_dir_all(data.join("saves/jogo")).unwrap();
        fs::write(data.join("saves/jogo/1.zip"), "save").unwrap();
        leave(data, Some(documents.clone()));
        assert!(!storage.has_secret("steam"));
        assert!(documents.join("Infinity/saves/jogo/1.zip").is_file());
    }
}
