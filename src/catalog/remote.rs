//! O catálogo publicado no GitHub.
use super::{Catalog, FILE, current, read};
use crate::{
    http,
    storage::{Storage, write_atomic},
    t,
};
use anyhow::{Context, Result};
use std::{fs, path::Path};

/// Um arquivo comum, que não gasta as consultas que o GitHub limita por hora.
const ADDRESS: &str = "https://raw.githubusercontent.com/abimaelmiranda/infinity-deps/main/catalog.json";

/// Baixa e guarda o catálogo publicado, se for mais novo que o de agora. `INFINITY_CATALOG` é outro endereço ou um
/// arquivo, para experimentar antes de publicar.
pub fn find(storage: &Storage) -> Result<Option<&'static Catalog>> {
    let address = std::env::var("INFINITY_CATALOG").unwrap_or_else(|_| ADDRESS.into());
    let data = if Path::new(&address).is_file() { fs::read(&address)? } else { http::bytes(&address)? };
    keep(storage, &data)
}

fn keep(storage: &Storage, data: &[u8]) -> Result<Option<&'static Catalog>> {
    let text = std::str::from_utf8(data).context(t!("o catálogo baixado está ilegível"))?;
    let catalog = read::read(text, Some(read::EMBEDDED))?;
    if catalog.number <= current().number {
        return Ok(None);
    }
    write_atomic(&storage.root.join(FILE), data)?;
    Ok(Some(Box::leak(Box::new(catalog))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_guarda_um_mais_novo() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        let file = dir.path().join(FILE);
        assert!(keep(&storage, read::EMBEDDED.as_bytes()).unwrap().is_none());
        assert!(keep(&storage, b"404: Not Found").is_err() && !file.exists());
        let number = current().number;
        let newer = read::EMBEDDED.replacen(&number.to_string(), &(number + 1).to_string(), 1);
        assert_eq!(keep(&storage, newer.as_bytes()).unwrap().unwrap().number, number + 1);
        assert_eq!(fs::read_to_string(file).unwrap(), newer);
    }

    #[test]
    #[ignore = "precisa de internet"]
    fn o_publicado_abre_neste_app() {
        let data = http::bytes(ADDRESS).unwrap();
        let problems = crate::catalog::check(std::str::from_utf8(&data).unwrap());
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}
