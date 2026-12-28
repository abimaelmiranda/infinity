//! Traz os dados de onde o app já os guardou: a pasta do usuário, com o nome atual ou o antigo, PlayRust.
use super::vault_name;
use crate::{
    folders,
    model::Library,
    system::{self, vault},
    t,
};
use anyhow::{Result, bail};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Nome da pasta e o do app no cofre, do mais novo para o mais velho.
const PLACES: [(&str, &str); 2] = [("Infinity", "infinity"), ("PlayRust", "playrust")];

/// Muda a pasta inteira de lugar, com as chaves do cofre, se ainda não há dados no lugar novo. Se falhar, a antiga
/// continua inteira.
pub fn bring(users: &Path, new: &Path) -> Result<()> {
    if new.exists() {
        return Ok(());
    }
    let Some((old, app)) = PLACES.iter().map(|(name, app)| (users.join(name), *app)).find(|(old, _)| old.is_dir())
    else {
        return Ok(());
    };
    if !system::is_first(&format!("{app}@{}", old.display())) {
        bail!(t!("feche o Infinity que já está aberto, para este trazer os seus jogos"));
    }
    let secrets = secrets(&old);
    for name in &secrets {
        if let Some(key) = vault::read(&vault_name(app, name, &old))? {
            vault::write(&vault_name("infinity", name, new), &key)?;
        }
    }
    folders::relocate(&old, new)?;
    for name in &secrets {
        // Só sobraria uma chave que não abre mais nada.
        _ = vault::delete(&vault_name(app, name, &old));
    }
    Ok(())
}

/// Nomes das sessões guardadas em uma pasta de dados.
pub fn secrets(root: &Path) -> Vec<String> {
    let files = fs::read_dir(root.join("sessions")).into_iter().flatten().flatten();
    let paths = files.map(|file| file.path()).filter(|path| path.extension().is_some_and(|kind| kind == "enc"));
    paths.filter_map(|path| Some(path.file_stem()?.to_str()?.to_string())).collect()
}

/// A biblioteca guarda o caminho inteiro das imagens; se a pasta de dados mudou, as dela são achadas no lugar novo.
pub fn relocate(mut library: Library, root: &Path) -> Library {
    for game in &mut library.games {
        for path in [&mut game.art.cover, &mut game.art.square, &mut game.art.hero, &mut game.art.logo] {
            if let Some(here) = path.as_deref().and_then(|path| moved(path, root)) {
                *path = Some(here);
            }
        }
    }
    library
}

/// O mesmo arquivo dentro desta pasta de dados, quando o caminho é de outra.
fn moved(path: &Path, root: &Path) -> Option<PathBuf> {
    if path.starts_with(root) {
        return None;
    }
    let parts: Vec<_> = path.iter().collect();
    let art = parts.iter().rposition(|part| *part == "art")?;
    let here = root.join(parts[art..].iter().collect::<PathBuf>());
    here.is_file().then_some(here)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{steam, storage::Storage};

    #[test]
    fn traz_biblioteca_capas_e_logins() {
        for (name, app) in PLACES {
            let dir = tempfile::tempdir().unwrap();
            let (old, new) = (dir.path().join(name), dir.path().join("app").join("dados"));
            let before = Storage::at(old.clone()).unwrap();
            let mut game = steam::game(1, "Jogo".into());
            game.art.cover = Some(old.join("art").join("1").join("capa.jpg"));
            game.art.hero = Some(r"C:\Steam\fundo.jpg".into());
            fs::create_dir_all(old.join("art").join("1")).unwrap();
            fs::write(old.join("art").join("1").join("capa.jpg"), "capa").unwrap();
            before.save_library(&Library { games: vec![game] }).unwrap();
            before.save_secret("steam", &"sessão").unwrap();
            // A chave com o nome que aquele app usava.
            let key = vault::read(&before.vault_name("steam")).unwrap().unwrap();
            vault::delete(&before.vault_name("steam")).unwrap();
            vault::write(&vault_name(app, "steam", &old), &key).unwrap();

            bring(dir.path(), &new).unwrap();
            bring(dir.path(), &new).unwrap();
            let after = Storage::at(new.clone()).unwrap();
            let library = after.load_library().unwrap();
            let cover = library.games[0].art.cover.as_ref().unwrap();
            assert!(!old.exists() && cover.starts_with(&new) && cover.is_file());
            assert_eq!(library.games[0].art.hero.as_deref(), Some(Path::new(r"C:\Steam\fundo.jpg")));
            assert_eq!(after.load_secret::<String>("steam").unwrap().unwrap(), "sessão");
            assert!(vault::read(&vault_name(app, "steam", &old)).unwrap().is_none());
            after.forget_secrets();
        }
    }
}
