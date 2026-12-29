//! A opção "botão Guia foca na Steam", que cada conta guarda em `localconfig.vdf`.
use super::{client, local, vdf};
use crate::{language::translate, later, storage::write_atomic, t};
use anyhow::{Context, Result, bail};
use std::{
    fs,
    path::{Path, PathBuf},
};

const KEY: &str = "Controller_CheckGuideButton";

/// Alguma conta deste PC abre a Steam pelo botão. Sem a chave, é o padrão dela.
pub fn is_on() -> bool {
    let Some(root) = local::root() else { return false };
    configs(&root).iter().any(|path| fs::read_to_string(path).is_ok_and(|text| value(&text).as_deref() != Some("0")))
}

/// A Steam regrava o arquivo ao fechar; por isso ela fecha antes e volta depois.
pub fn set(on: bool) -> Result<()> {
    let root = local::root().context(translate(client::MISSING))?;
    let was_open = client::shut_down(&root)?;
    let result = configs(&root).iter().try_for_each(|path| {
        let text = fs::read_to_string(path).context(t!("não foi possível ler as preferências da Steam"))?;
        write_atomic(path, edit(&text, if on { "1" } else { "0" })?.as_bytes())
            .context(t!("não foi possível salvar as preferências da Steam"))
    });
    if was_open {
        client::start(&root, "")?;
    }
    result
}

fn configs(root: &Path) -> Vec<PathBuf> {
    let accounts = fs::read_dir(root.join("userdata")).into_iter().flatten().flatten();
    accounts.map(|entry| entry.path().join("config/localconfig.vdf")).filter(|path| path.is_file()).collect()
}

fn value(text: &str) -> Option<String> {
    Some(vdf::parse(text)?.get("UserLocalConfigStore")?.text(KEY)?.into())
}

/// Troca só essa linha e confere que o resto do arquivo continua igual.
fn edit(text: &str, on: &str) -> Result<String> {
    const BROKEN: &str = later!("as preferências da Steam estão em um formato desconhecido; nada foi alterado");
    let line = format!("\t\"{KEY}\"\t\t\"{on}\"\n");
    let quoted = format!("\"{KEY}\"").to_lowercase();
    let mut edited: String =
        text.split_inclusive('\n').filter(|line| !line.trim_start().to_lowercase().starts_with(&quoted)).collect();
    let start = edited.find("{\n").or_else(|| edited.find("{\r\n")).context(translate(BROKEN))?;
    let start = start + edited[start..].find('\n').context(translate(BROKEN))? + 1;
    edited.insert_str(start, &line);

    let rest = |text: &str| {
        let mut entries = vdf::parse(text)?.get("UserLocalConfigStore")?.entries().to_vec();
        entries.retain(|(name, _)| !name.eq_ignore_ascii_case(KEY));
        Some(entries)
    };
    let before = rest(text).context(translate(BROKEN))?;
    if rest(&edited) != Some(before) || value(&edited).as_deref() != Some(on) {
        bail!(translate(BROKEN));
    }
    Ok(edited)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "\"UserLocalConfigStore\"\n{\n\t\"Broadcast\"\n\t{\n\t\t\"Permissions\"\t\t\"1\"\n\t}\n\t\"Nome\"\t\t\"José \\\"x\\\"\"\n}\n";

    #[test]
    fn muda_so_a_opcao_do_botao() {
        assert_eq!(value(FILE), None);
        let off = edit(FILE, "0").unwrap();
        assert_eq!(value(&off).as_deref(), Some("0"));
        let on = edit(&off, "1").unwrap();
        assert_eq!(value(&on).as_deref(), Some("1"));
        assert_eq!(on.matches(KEY).count(), 1);
        assert_eq!(on.lines().count(), FILE.lines().count() + 1);
    }

    #[test]
    fn nao_mexe_em_arquivo_estranho() {
        assert!(edit("", "0").is_err());
        assert!(edit("\"Outro\"\n{\n}\n", "0").is_err());
        assert!(edit(&FILE[..FILE.len() - 3], "0").is_err(), "truncado");
    }
}
