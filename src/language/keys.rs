//! Confere as traduções com o que o código usa: nada faltando, nada sobrando e os mesmos valores em cada texto.
use super::Language;
use crate::recomps;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        match entry.path() {
            path if path.is_dir() => sources(&path, found),
            path if path.extension().is_some_and(|extension| extension == "rs") => found.push(path),
            _ => {}
        }
    }
}

/// O conteúdo de um texto do Rust, que começa logo depois das aspas.
fn literal(code: &str) -> String {
    let mut text = String::new();
    let mut chars = code.chars().peekable();
    while let Some(char) = chars.next().filter(|char| *char != '"') {
        match char {
            '\\' => match chars.next() {
                Some('n') => text.push('\n'),
                Some('\n') => while chars.next_if(|char| char.is_whitespace()).is_some() {},
                Some(other) => text.push(other),
                None => break,
            },
            char => text.push(char),
        }
    }
    text
}

/// Os textos marcados no código, fora desta pasta e dos testes.
fn used() -> BTreeSet<String> {
    let mut files = Vec::new();
    sources(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut files);
    let mut keys = BTreeSet::new();
    for file in files.iter().filter(|file| !file.components().any(|part| part.as_os_str() == "language")) {
        let code = fs::read_to_string(file).unwrap().replace("\r\n", "\n");
        let code = code.split("#[cfg(test)]").next().unwrap();
        for mark in ["t!(", "later!("] {
            for (at, _) in code.match_indices(mark) {
                // `assert!(` também termina em `t!(`.
                let is_ours = !code[..at].ends_with(|char: char| char.is_alphanumeric() || char == '_');
                if let Some(text) = code[at + mark.len()..].trim_start().strip_prefix('"').filter(|_| is_ours) {
                    keys.insert(literal(text));
                }
            }
        }
    }
    let catalogue = recomps::all().iter().flat_map(|recomp| [&recomp.note, &recomp.needs]);
    keys.extend(catalogue.cloned());
    keys.extend(recomps::all().iter().flat_map(recomps::Recomp::problems).cloned());
    tuning(&mut keys);
    keys
}

/// Os textos das listas de ajustes dos emuladores, que também vêm de arquivos.
fn tuning(keys: &mut BTreeSet<String>) {
    let folder = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/emulators/ajustes"));
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let list: serde_json::Value = serde_json::from_str(&fs::read_to_string(entry.path()).unwrap()).unwrap();
        for option in list["options"].as_array().unwrap() {
            let choices = option["choices"].as_array().unwrap().iter().map(|choice| &choice[1]);
            let texts = [&option["label"], &option["about"]].into_iter().chain(choices);
            keys.extend(texts.map(|text| text.as_str().unwrap().to_string()));
        }
    }
}

fn values(text: &str) -> BTreeSet<&str> {
    text.split('{').skip(1).filter_map(|part| part.split_once('}')).map(|(name, _)| name).collect()
}

#[test]
fn traducoes_estao_completas() {
    let used = used();
    let mut problems = Vec::new();
    for language in [Language::English, Language::Spanish] {
        let texts = language.texts().unwrap();
        assert!(!texts.is_empty(), "{}: o arquivo tem um erro ou está vazio", language.label());
        let name = language.label();
        for key in &used {
            match texts.get(key.as_str()) {
                None => problems.push(format!("{name}: falta {key:?}")),
                Some(text) if values(text) != values(key) => problems.push(format!("{name}: valores de {key:?}")),
                Some(_) => {}
            }
        }
        problems.extend(texts.keys().filter(|key| !used.contains(**key)).map(|key| format!("{name}: sobra {key:?}")));
    }
    assert!(problems.is_empty(), "{} problemas:\n{}", problems.len(), problems.join("\n"));
}
