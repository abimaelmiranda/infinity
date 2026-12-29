//! O que dá para ajustar em cada emulador. As listas vêm do catálogo, com a versão em que foram conferidas; o
//! teste `lista_bate_com_a_versao_nova` compara com o código que o projeto publicou por último.
use super::System;
use crate::{
    t,
    tuning::{Tuner, Tuning},
};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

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

impl List {
    pub(super) fn problem(&self) -> Option<String> {
        self.tuning.problem()
    }

    pub(super) fn texts(&self) -> impl Iterator<Item = &String> {
        self.tuning.texts()
    }
}

impl System {
    pub fn tuning(&self) -> Option<&List> {
        self.tuning.as_ref()
    }

    pub fn tuner(&'static self, root: &Path) -> Result<Tuner> {
        let list = self.tuning().with_context(|| {
            t!("os ajustes do {emulator} ainda não estão disponíveis no Infinity", emulator = self.emulator)
        })?;
        list.tuning.open(self.dir(root))
    }
}

#[cfg(test)]
mod tests {

    use crate::{emulators::all, http};

    /// Falhou? O projeto renomeou ou tirou uma opção: acerte a ficha e a versão conferida.
    #[test]
    #[ignore = "precisa de internet"]
    fn lista_bate_com_a_versao_nova() {
        for (system, list) in all().iter().filter_map(|system| Some((system, system.tuning()?))) {
            let id = &system.id;
            let version = system.latest().unwrap().version;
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
