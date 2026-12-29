//! Catálogo de recompilações: jogos de console que a comunidade refez como programas de PC.
//! Cada projeto é um arquivo em `assets/recomps`, com a receita da instalação; o `build.rs` junta e comprime todos em
//! um só. Somar um jogo é escrever um arquivo, sem mexer no código.
mod install;
mod programs;
mod recipe;
mod remove;
mod settings;
mod tune;

use crate::tuning::Tuning;
pub use install::root;
pub use recipe::{Effort, Recipe};
use serde::Deserialize;
use std::{io::Read, sync::LazyLock};

static PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/recomps.bin"));

static LIST: LazyLock<Vec<Recomp>> = LazyLock::new(|| unpack(PACKED).expect("o build.rs gravou e um teste abre"));

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recomp {
    /// O nome do arquivo, posto pelo `build.rs`.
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
    #[cfg(test)]
    /// Os textos de erro da receita, que também são traduzidos.
    pub(crate) fn problems(&self) -> impl Iterator<Item = &String> {
        let steps = self.install.iter().flat_map(|recipe| &recipe.steps);
        steps.flat_map(|step| match step {
            recipe::Step::Run { problems: Some(problems), .. } => problems.values().collect(),
            _ => Vec::new(),
        })
    }

    /// Tem prova de que alguém terminou o jogo.
    pub fn is_completable(&self) -> bool {
        self.proof.is_some()
    }
}

/// Todos os projetos: primeiro os que alguém já terminou.
pub fn all() -> &'static [Recomp] {
    &LIST
}

/// Os consoles que têm algum projeto, em ordem alfabética.
pub fn consoles() -> Vec<&'static str> {
    let mut consoles: Vec<_> = all().iter().map(|recomp| recomp.console.as_str()).collect();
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

fn unpack(packed: &[u8]) -> anyhow::Result<Vec<Recomp>> {
    let mut text = Vec::new();
    flate2::read::DeflateDecoder::new(packed).read_to_end(&mut text)?;
    let mut list: Vec<Recomp> = serde_json::from_slice(&text)?;
    list.sort_by_cached_key(|recomp| (!recomp.is_completable(), recomp.game.to_lowercase()));
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalogo_abre_e_esta_completo() {
        let list = unpack(PACKED).unwrap();
        println!("{} projetos em {} bytes", list.len(), PACKED.len());
        let mut games = HashSet::new();
        for recomp in &list {
            let game = &recomp.game;
            assert!(games.insert(game), "{game} aparece duas vezes");
            assert!(recomp.page.starts_with("https://"), "{game}");
            assert!(recomp.proof.as_ref().is_none_or(|proof| proof.starts_with("https://")), "{game}");
            assert!(!recomp.systems.is_empty(), "{game}");
            assert!(recomp.note.ends_with('.') && !recomp.needs.ends_with('.'), "{game}");
            assert_eq!(recomp.install.as_ref().and_then(Recipe::problem), None, "{game}");
            assert_eq!(recomp.tuning.as_ref().and_then(Tuning::problem), None, "{game}");
            if let Some(other) = &recomp.shares {
                let other = list.iter().find(|one| one.id == *other).unwrap();
                assert_eq!((&other.page, &other.install), (&recomp.page, &recomp.install), "{game}");
            }
            assert_eq!(recomp.checked.split('-').map(str::len).collect::<Vec<_>>(), [4, 2, 2], "{game}");
        }
    }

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
