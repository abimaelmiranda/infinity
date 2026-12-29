//! A conferência de um catálogo antes de publicar.
use super::read::{Entry, Raw, entry};
use crate::{emulators::System, recomps::Recomp, translate::Pack};
use serde_json::Value;
use std::collections::BTreeSet;

/// Tudo o que há de errado no catálogo.
pub fn check(text: &str) -> Vec<String> {
    let raw = match Raw::open(text) {
        Ok(raw) => raw,
        Err(error) => return vec![format!("{error:#}")],
    };
    let mut found = Found::default();
    let recomps = found.entries::<Recomp>(&raw.recomps);
    found.entries::<System>(&raw.emulators);
    found.entries::<Pack>(std::slice::from_ref(&raw.translator));
    for recomp in &recomps {
        let Some(id) = recomp.shares() else { continue };
        let other = recomps.iter().find(|one| one.id == *id);
        if !other.is_some_and(|other| other.page == recomp.page && other.install == recomp.install) {
            found.problems.push(format!("{}: `shares` precisa de um projeto igual", recomp.game));
        }
    }
    for language in ["en", "es"] {
        let Some(texts) = raw.texts.get(language) else {
            found.problems.push(format!("falta a tradução {language}"));
            continue;
        };
        for text in &found.texts {
            match texts.get(text) {
                None => found.problems.push(format!("{language}: falta {text:?}")),
                Some(translated) if placeholders(translated) != placeholders(text) => {
                    found.problems.push(format!("{language}: os valores de {text:?} mudaram"));
                }
                Some(_) => {}
            }
        }
        // Os textos de uma ficha que não abre aqui ainda são desconhecidos.
        if found.skipped.is_empty() {
            let extra = texts.keys().filter(|text| !found.texts.contains(*text) && !found.names.contains(*text));
            found.problems.extend(extra.map(|text| format!("{language}: sobra {text:?}")));
        }
    }
    let skipped = found.skipped.iter().map(|name| format!("{name}: pede um Infinity mais novo que este; use o dele"));
    found.problems.iter().cloned().chain(skipped).collect()
}

fn placeholders(text: &str) -> BTreeSet<&str> {
    text.split('{').skip(1).filter_map(|part| part.split_once('}')).map(|(name, _)| name).collect()
}

#[derive(Default)]
struct Found {
    problems: Vec<String>,
    texts: BTreeSet<String>,
    /// Um nome pode ter tradução, como "GameCube e Wii", mas quase nenhum precisa.
    names: BTreeSet<String>,
    skipped: Vec<String>,
}

impl Found {
    fn entries<T: Entry>(&mut self, values: &[Value]) -> Vec<T> {
        let mut entries: Vec<T> = Vec::new();
        for value in values {
            let id = value["id"].as_str().unwrap_or("tradutor");
            match entry::<T>(value) {
                Ok(Some(entry)) => {
                    if entries.iter().any(|other| other.name() == entry.name()) {
                        self.problems.push(format!("{id}: {} aparece duas vezes", entry.name()));
                    }
                    self.names.insert(entry.name().into());
                    self.texts.extend(entry.texts().into_iter().cloned());
                    entries.push(entry);
                }
                Ok(None) => self.skipped.push(id.into()),
                Err(error) => self.problems.push(format!("{id}: {error:#}")),
            }
        }
        entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::read::EMBEDDED;

    #[test]
    fn o_catalogo_do_app_esta_certo() {
        let problems = check(EMBEDDED);
        assert!(problems.is_empty(), "{} problemas:\n{}", problems.len(), problems.join("\n"));
    }

    #[test]
    fn aponta_o_que_esta_errado() {
        let mut value: Value = serde_json::from_str(EMBEDDED).unwrap();
        value["recomps"][0]["page"] = "http://a".into();
        value["texts"]["en"].as_object_mut().unwrap().insert("ninguém usa".into(), "a".into());
        let problems = check(&value.to_string());
        assert!(problems.iter().any(|problem| problem.contains("https")), "{problems:?}");
        assert!(problems.iter().any(|problem| problem.contains("ninguém usa")), "{problems:?}");
    }
}
