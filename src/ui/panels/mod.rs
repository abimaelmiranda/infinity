//! Painéis sobre a biblioteca. Aqui está o que cada um guarda; as linhas ficam em `rows`, e os botões, em `actions`.
pub mod accounts;
pub mod achievements;
mod actions;
pub mod add;
pub mod artwork;
pub mod commands;
pub mod details;
pub mod downloads;
pub mod edit;
pub mod emulators;
pub mod execution;
pub mod explorer;
pub mod install;
mod menus;
mod organization;
pub mod page;
mod pages;
mod power;
pub mod question;
pub mod recomps;
pub mod rows;
mod saves;
pub mod settings;
pub mod setup;
pub mod stack;
pub mod tuning;

use edit::Edit;
use explorer::Purpose;
use infinity::{
    files, manual,
    media::{self, Suggestion},
    model::{ArtKind, FilterKind},
    recomps::Recomp,
    saves::Backup,
    store::Place,
    tuning::Tuner,
};
use question::Question;
pub use rows::{Row, row, switch};
use std::path::PathBuf;

pub enum Panel {
    Menu {
        selected: usize,
    },
    Downloads {
        selected: usize,
    },
    DownloadAdd {
        selected: usize,
    },
    DownloadLink {
        value: String,
    },
    DownloadItem {
        gid: String,
        selected: usize,
    },
    DownloadPreferences {
        selected: usize,
    },
    LibraryTools {
        selected: usize,
    },
    LibraryFilter {
        kind: FilterKind,
        selected: usize,
    },
    Versions {
        id: String,
        selected: usize,
    },
    Collections {
        id: String,
        selected: usize,
    },
    /// Suspender, reiniciar e desligar.
    Power {
        selected: usize,
    },
    /// O que o contador mostra durante o jogo.
    Metrics {
        selected: usize,
    },
    Options {
        id: String,
        selected: usize,
    },
    /// As formas de pôr um jogo na biblioteca.
    AddMenu {
        selected: usize,
    },
    /// Imagens, nome e informações de um jogo.
    Execution {
        id: String,
        selected: usize,
    },
    Customize {
        id: String,
        selected: usize,
    },
    /// Todos os consoles.
    Emulators {
        selected: usize,
    },
    /// Um console com o emulador instalado ou sendo baixado.
    Emulator {
        system: &'static str,
        selected: usize,
    },
    /// Os jogos de console refeitos para PC.
    Recomps {
        selected: usize,
    },
    /// Os projetos de um console.
    RecompsOf {
        console: &'static str,
        selected: usize,
    },
    Recomp {
        recomp: &'static Recomp,
        selected: usize,
    },
    /// Os ajustes de um emulador ou de uma recompilação.
    Tuning {
        title: String,
        /// O que abre o resto das opções, no programa delas.
        launcher: Option<PathBuf>,
        tuner: Tuner,
        selected: usize,
    },
    Edit {
        id: String,
        field: Edit,
        /// O que está antes do cursor, onde entra o que se digita.
        value: String,
        after: String,
    },
    /// As informações de um jogo, para corrigir uma a uma.
    Facts {
        id: String,
        selected: usize,
    },
    /// As cópias do save de um jogo.
    Saves {
        id: String,
        list: Vec<Backup>,
        busy: bool,
        selected: usize,
    },
    Candidates {
        found: Vec<manual::Candidate>,
        selected: usize,
    },
    Add {
        path: PathBuf,
        title: String,
        matches: Vec<Suggestion>,
        searching: bool,
        selected: usize,
    },
    Steam {
        epoch: u64,
        code: Option<Vec<Vec<bool>>>,
        error: Option<String>,
    },
    Epic {
        busy: bool,
        error: Option<String>,
    },
    /// Primeiro o nome de usuário, depois a chave; `user` é o nome já escrito.
    Retro {
        user: Option<String>,
        value: String,
        busy: bool,
        error: Option<String>,
    },
    Confirm {
        what: Question,
        id: String,
        selected: usize,
    },
    /// `needed` é o espaço que a página da loja pede, quando ela informa.
    Install {
        id: String,
        places: Vec<Place>,
        needed: Option<u64>,
        selected: usize,
    },
    /// Navegador de arquivos. `trail` vazio é a lista de discos e pastas do usuário.
    Files {
        purpose: Purpose,
        trail: Vec<PathBuf>,
        entries: Vec<files::Entry>,
        loading: bool,
        error: Option<String>,
        selected: usize,
    },
    /// Carrossel em tela cheia; o primeiro quadro é "escolher um arquivo".
    Artwork {
        id: String,
        kind: ArtKind,
        epoch: u64,
        found: Vec<media::Image>,
        searching: bool,
        selected: usize,
    },
    /// Tela cheia com tudo sobre um jogo. `size` chega depois, com o espaço que ele ocupa.
    Page {
        id: String,
        selected: usize,
        size: Option<u64>,
    },
    /// Tela cheia; a lista fica em `Launcher::achievements`.
    Achievements {
        id: String,
        selected: usize,
    },
    /// Que jogo do site das conquistas é este.
    Identify {
        id: String,
        title: String,
        matches: Vec<achievements::Candidate>,
        searching: bool,
        selected: usize,
    },
    /// Tela cheia com as ofertas de um jogo; ele fica em `Launcher::shop`.
    Product {
        id: String,
        selected: usize,
    },
    Details {
        id: String,
        found: Vec<media::Details>,
        searching: bool,
        selected: usize,
    },
    /// Chave da API do SteamGridDB.
    Key {
        value: String,
        busy: bool,
        error: Option<String>,
    },
    /// Páginas da web prontas e a que está aberta.
    Pages {
        selected: usize,
    },
    /// Endereço ou busca, para abrir como página.
    Address {
        value: String,
    },
    /// Tela cheia com a página aberta, que fica em `Launcher::web`.
    Web,
    /// Tela cheia: o assistente do primeiro início.
    Setup {
        step: setup::Step,
        selected: usize,
    },
    /// Tela cheia: seções à esquerda, opções da seção à direita.
    Settings {
        section: usize,
        inside: bool,
        selected: usize,
    },
}

/// Um passo do cursor em um campo de texto.
#[derive(Clone, Copy, PartialEq)]
pub enum Caret {
    Left,
    Right,
    Start,
    End,
    Delete,
}

fn take_first(text: &mut String) -> Option<char> {
    (!text.is_empty()).then(|| text.remove(0))
}

impl Panel {
    /// Ocupa a tela inteira em vez da gaveta lateral.
    pub fn is_screen(&self) -> bool {
        matches!(
            self,
            Panel::Settings { .. }
                | Panel::Setup { .. }
                | Panel::Artwork { .. }
                | Panel::Page { .. }
                | Panel::Achievements { .. }
                | Panel::Product { .. }
                | Panel::Web
        )
    }

    pub fn text_mut(&mut self) -> Option<&mut String> {
        match self {
            Panel::Edit { value, .. } | Panel::DownloadLink { value } => Some(value),
            Panel::Add { title, .. } | Panel::Identify { title, .. } => Some(title),
            Panel::Key { value, .. } | Panel::Retro { value, .. } | Panel::Address { value } => Some(value),
            _ => None,
        }
    }

    /// Move o cursor do campo aberto ou apaga o que vem depois dele. Falso se o campo só escreve no fim.
    pub fn move_caret(&mut self, step: Caret) -> bool {
        let Panel::Edit { value, after, .. } = self else { return false };
        match step {
            Caret::Left => {
                if let Some(letter) = value.pop() {
                    after.insert(0, letter);
                }
            }
            Caret::Right => value.extend(take_first(after)),
            Caret::Start => *after = std::mem::take(value) + after,
            Caret::End => value.push_str(&std::mem::take(after)),
            Caret::Delete => _ = take_first(after),
        }
        true
    }

    pub fn selected_mut(&mut self) -> Option<&mut usize> {
        match self {
            Panel::Menu { selected }
            | Panel::Downloads { selected }
            | Panel::DownloadAdd { selected }
            | Panel::DownloadItem { selected, .. }
            | Panel::DownloadPreferences { selected }
            | Panel::LibraryTools { selected }
            | Panel::LibraryFilter { selected, .. }
            | Panel::Versions { selected, .. }
            | Panel::Collections { selected, .. }
            | Panel::Power { selected }
            | Panel::Metrics { selected }
            | Panel::Options { selected, .. }
            | Panel::AddMenu { selected }
            | Panel::Pages { selected }
            | Panel::Execution { selected, .. }
            | Panel::Customize { selected, .. }
            | Panel::Facts { selected, .. }
            | Panel::Saves { selected, .. }
            | Panel::Emulators { selected }
            | Panel::Emulator { selected, .. }
            | Panel::Recomps { selected }
            | Panel::RecompsOf { selected, .. }
            | Panel::Recomp { selected, .. }
            | Panel::Tuning { selected, .. }
            | Panel::Candidates { selected, .. }
            | Panel::Add { selected, .. }
            | Panel::Confirm { selected, .. }
            | Panel::Install { selected, .. }
            | Panel::Files { selected, .. }
            | Panel::Artwork { selected, .. }
            | Panel::Page { selected, .. }
            | Panel::Achievements { selected, .. }
            | Panel::Identify { selected, .. }
            | Panel::Product { selected, .. }
            | Panel::Setup { selected, .. }
            | Panel::Details { selected, .. } => Some(selected),
            Panel::Settings { section, inside, selected } => Some(if *inside { selected } else { section }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_anda_e_apaga_letras_com_acento() {
        let mut panel =
            Panel::Edit { id: String::new(), field: Edit::Title, value: "ação".into(), after: String::new() };
        let parts = |panel: &Panel| match panel {
            Panel::Edit { value, after, .. } => format!("{value}|{after}"),
            _ => String::new(),
        };
        let steps = [
            (Caret::Left, "açã|o"),
            (Caret::Left, "aç|ão"),
            (Caret::Delete, "aç|o"),
            (Caret::Right, "aço|"),
            (Caret::Right, "aço|"),
            (Caret::Delete, "aço|"),
            (Caret::Start, "|aço"),
            (Caret::Left, "|aço"),
            (Caret::End, "aço|"),
        ];
        for (step, expected) in steps {
            assert!(panel.move_caret(step));
            assert_eq!(parts(&panel), expected);
        }
        assert!(!Panel::Address { value: "a".into() }.move_caret(Caret::Left));
    }
}
