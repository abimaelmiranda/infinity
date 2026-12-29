//! Recompilações: jogos de console que a comunidade refez como programas de PC.
//! Cada projeto é uma ficha do catálogo, com a receita da instalação. Somar um jogo não mexe no código.
mod install;
mod programs;
mod recipe;
mod remove;
mod settings;
mod tune;

use crate::{
    catalog::{self, Waiting},
    tuning::Tuning,
};
pub use install::root;
pub use recipe::{Effort, Recipe};
use serde::Deserialize;

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recomp {
    /// O nome do arquivo da ficha.
    pub id: String,
    pub game: String,
    /// O nome na biblioteca, quando é outro.
    title: Option<String>,
    pub console: String,
    pub project: String,
    /// Página oficial, de onde se baixa.
    pub page: String,
    /// Onde está dito que alguém foi do começo ao fim. Sem isso, o projeto só "entra no jogo".
    pub proof: Option<String>,
    pub note: String,
    /// O que a pessoa traz da própria cópia do jogo. Completa a frase "Precisa de…".
    pub needs: String,
    pub systems: Vec<Platform>,
    /// `None` quando só dá para instalar pela página.
    pub install: Option<Recipe>,
    /// O que dá para ajustar por aqui, sem abrir as janelas do projeto.
    pub(crate) tuning: Option<Tuning>,
    /// O projeto que já traz este jogo no mesmo programa.
    shares: Option<String>,
    /// Dia em que estas informações foram conferidas, como 2026-12-28.
    pub checked: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Linux,
}

impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Platform::Windows => "Windows",
            Platform::Linux => "Linux",
        }
    }
}

impl Recomp {
    /// Os textos de erro da receita, que também são traduzidos.
    fn problems(&self) -> impl Iterator<Item = &String> {
        let steps = self.install.iter().flat_map(|recipe| &recipe.steps);
        steps.flat_map(|step| match step {
            recipe::Step::Run { problems: Some(problems), .. } => problems.values().collect(),
            _ => Vec::new(),
        })
    }

    /// O projeto que traz este jogo no mesmo programa.
    pub(crate) fn shares(&self) -> Option<&String> {
        self.shares.as_ref()
    }

    /// Tem prova de que alguém terminou o jogo.
    pub fn is_completable(&self) -> bool {
        self.proof.is_some()
    }
}

/// Todos os projetos: primeiro os que alguém já terminou.
pub fn all() -> &'static [Recomp] {
    &catalog::current().recomps
}

/// Os consoles que têm algum projeto, em ordem alfabética.
pub fn consoles() -> Vec<&'static str> {
    let waiting = catalog::current().waiting.iter().filter_map(|one| one.console.as_deref());
    let mut consoles: Vec<_> = all().iter().map(|recomp| recomp.console.as_str()).chain(waiting).collect();
    consoles.sort_unstable();
    consoles.dedup();
    consoles
}

/// Os projetos de um console, na ordem de `all`.
pub fn of(console: &str) -> impl Iterator<Item = &'static Recomp> {
    all().iter().filter(move |recomp| recomp.console == console)
}

/// Os projetos que são este jogo da biblioteca: mais de um quando o mesmo programa traz vários.
pub fn in_library(id: &str) -> impl Iterator<Item = &'static Recomp> {
    all().iter().filter(move |recomp| recomp.game_id() == id)
}

/// Os jogos de um console que só um Infinity mais novo sabe instalar.
pub fn waiting(console: &str) -> impl Iterator<Item = &'static Waiting> {
    catalog::current().waiting.iter().filter(move |one| one.console.as_deref() == Some(console))
}

impl catalog::Entry for Recomp {
    fn name(&self) -> &str {
        &self.game
    }

    fn problem(&self) -> Option<String> {
        let is_page = |address: &String| address.starts_with("https://");
        match () {
            _ if !is_page(&self.page) || !self.proof.iter().all(is_page) => Some("um endereço não é https".into()),
            _ if self.systems.is_empty() => Some("falta dizer em que sistema funciona".into()),
            _ if !self.note.ends_with('.') || self.needs.ends_with('.') => {
                Some("`note` termina com ponto e `needs`, sem".into())
            }
            _ if self.checked.split('-').map(str::len).ne([4, 2, 2]) => Some("`checked` é como 2026-12-28".into()),
            _ if self.shares.is_some() && self.tuning.is_some() => Some("os ajustes ficam em quem ele divide".into()),
            _ => {
                let recipe = self.install.as_ref().and_then(Recipe::problem).map(String::from);
                recipe.or_else(|| self.tuning.as_ref()?.problem())
            }
        }
    }

    fn texts(&self) -> Vec<&String> {
        let options = self.tuning.iter().flat_map(Tuning::texts);
        [&self.note, &self.needs].into_iter().chain(self.problems()).chain(options).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_projeto_aparece_em_um_console() {
        let consoles = consoles();
        assert!(consoles.contains(&"PlayStation 2"));
        assert_eq!(consoles.iter().map(|console| of(console).count()).sum::<usize>(), all().len());
    }

    #[test]
    fn os_jogaveis_vem_primeiro() {
        assert!(all().first().unwrap().is_completable());
        assert!(all().is_sorted_by_key(|recomp| !recomp.is_completable()));
    }
}
