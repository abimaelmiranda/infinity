//! Pastas inteiras: repetir em outro lugar e mudar de lugar.
use crate::t;
use anyhow::{Context, Result};
use std::{fs, path::Path};

/// Repete a pasta em outro lugar. No mesmo disco os arquivos são ligados, e não copiados: é na hora, não ocupa mais
/// espaço, e apagar um dos lados não afeta o outro.
pub fn mirror(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).with_context(|| t!("não foi possível criar {path}", path = to.display()))?;
    for entry in fs::read_dir(from).with_context(|| t!("não foi possível ler {path}", path = from.display()))? {
        let entry = entry?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type()?.is_dir() {
            mirror(&source, &target)?;
            continue;
        }
        // O que já existe pode ser este mesmo arquivo, ligado antes: copiar por cima o esvaziaria.
        _ = fs::remove_file(&target);
        if fs::hard_link(&source, &target).is_err() {
            fs::copy(&source, &target)
                .with_context(|| t!("não foi possível copiar {path}", path = source.display()))?;
        }
    }
    Ok(())
}

/// Muda a pasta de lugar, também para outro disco. Se falhar, a de origem continua inteira e a de destino não existe.
pub fn relocate(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let partial = to.with_extension("parte");
    // Sobra de uma tentativa interrompida.
    _ = fs::remove_dir_all(&partial);
    let copied = mirror(from, &partial).and_then(|()| Ok(fs::rename(&partial, to)?));
    if copied.is_err() {
        _ = fs::remove_dir_all(&partial);
        return copied.with_context(|| t!("não foi possível mover {path}", path = from.display()));
    }
    // Tudo já está no lugar novo: um resto preso por outro programa não é motivo para falhar.
    _ = fs::remove_dir_all(from);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copia_sobrevive_ao_original() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("antes"), dir.path().join("fundo/depois"));
        fs::create_dir_all(from.join("art/1")).unwrap();
        fs::write(from.join("art/1/capa.jpg"), "capa").unwrap();
        mirror(&from, &to).unwrap();
        fs::write(from.join("art/1/capa.jpg"), "nova").unwrap();
        // Repetir por cima do que já existe também vale.
        mirror(&from, &to).unwrap();
        fs::remove_dir_all(&from).unwrap();
        assert_eq!(fs::read_to_string(to.join("art/1/capa.jpg")).unwrap(), "nova");
    }

    #[test]
    fn muda_de_lugar_ou_deixa_como_estava() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("antes"), dir.path().join("fundo/depois"));
        assert!(relocate(&from, &to).is_err() && !to.exists());
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("a"), "a").unwrap();
        relocate(&from, &to).unwrap();
        assert!(!from.exists() && to.join("a").is_file());
    }
}
