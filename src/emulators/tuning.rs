//! O que dá para ajustar em cada emulador. As listas estão em `assets/emulators/ajustes`, com a versão em que foram
//! conferidas; o teste `lista_bate_com_a_versao_nova` compara com o código que o projeto publicou por último.
use super::System;
use crate::{
    t,
    tuning::{Tuner, Tuning},
};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::{path::Path, sync::OnceLock};

/// A lista de um emulador.
#[derive(Deserialize)]
pub struct List {
    /// Última versão em que a lista foi conferida.
    pub checked: String,
    /// Código em que os nomes aparecem; `{}` é a versão. Só o teste usa.
    #[cfg_attr(not(test), expect(dead_code, reason = "só o teste de manutenção lê"))]
    source: String,
    #[serde(flatten)]
    tuning: Tuning,
}

fn lists() -> &'static [(&'static str, List)] {
    static LISTS: OnceLock<Vec<(&'static str, List)>> = OnceLock::new();
    LISTS.get_or_init(|| {
        [
            ("ps2", include_str!("../../assets/emulators/ajustes/ps2.json")),
            ("psp", include_str!("../../assets/emulators/ajustes/psp.json")),
        ]
        .map(|(id, text)| (id, serde_json::from_str(text).expect("a lista vai dentro do programa e os testes a leem")))
        .into()
    })
}

impl System {
    pub fn tuning(&self) -> Option<&'static List> {
        lists().iter().find(|(id, _)| *id == self.id).map(|(_, list)| list)
    }

    pub fn tuner(&self, root: &Path) -> Result<Tuner> {
        let list = self.tuning().with_context(|| {
            t!("os ajustes do {emulator} ainda não estão disponíveis no Infinity", emulator = self.emulator)
        })?;
        list.tuning.open(self.dir(root))
    }
}

#[cfg(test)]
/// As listas de todos os emuladores.
pub(crate) fn all() -> impl Iterator<Item = &'static Tuning> {
    lists().iter().map(|(_, list)| &list.tuning)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{emulators::find, http};

    #[test]
    fn listas_bem_formadas() {
        for (id, list) in lists() {
            assert!(find(id).is_some());
            assert_eq!(list.tuning.problem(), None, "{id}");
        }
    }

    /// Falhou? O projeto renomeou ou tirou uma opção: acerte o JSON e a versão conferida.
    #[test]
    #[ignore = "precisa de internet"]
    fn lista_bate_com_a_versao_nova() {
        for (id, list) in lists() {
            let version = find(id).unwrap().latest().unwrap().version;
            let version = version.split(' ').next().unwrap();
            println!("{id}: conferida na {}, a mais nova é {version}", list.checked);
            let url = list.source.replace("{}", version);
            let source = http::agent().get(url).call().unwrap().body_mut().read_to_string().unwrap();
            let words: Vec<_> = source.split(|c: char| !c.is_alphanumeric() && c != '_').collect();
            let options = list.tuning.options.iter().map(|option| &option.key);
            let gone: Vec<_> = options.filter(|key| !words.contains(&key.as_str())).collect();
            assert!(gone.is_empty(), "{id}: não achei {gone:?} na {version}");
        }
    }
}
