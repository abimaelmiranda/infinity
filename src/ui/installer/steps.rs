//! O que cada passo do instalador diz e oferece.
use super::Installer;
use crate::ui::{
    panels::{Row, row},
    view::text::{bytes, middle},
};
use infinity::{files, installer::Place, t};
use std::path::PathBuf;

/// Letras de um caminho que cabem em uma linha.
const PATH: usize = 44;

#[derive(Clone, PartialEq)]
pub enum Step {
    License,
    Folder,
    /// Procurando outra pasta; vazio, está na lista de discos.
    Browse(Vec<PathBuf>),
    Working,
    Done,
    /// Esperando a janela do app.
    Opening,
}

impl Step {
    /// Em que traço do rodapé o passo está, de um total de `MARKS`.
    pub fn mark(&self) -> usize {
        match self {
            Step::License => 0,
            Step::Folder | Step::Browse(_) => 1,
            Step::Working => 2,
            Step::Done | Step::Opening => 3,
        }
    }
}

pub const MARKS: usize = 4;

/// O que cada linha faz.
#[derive(Clone)]
pub(super) enum Choice {
    Accept,
    Quit,
    Install(PathBuf),
    Browse,
    /// A pasta em que o navegador está.
    Here(PathBuf),
    Enter(PathBuf),
    Open,
}

impl Installer {
    pub fn title(&self) -> &'static str {
        match self.step {
            Step::License => t!("Instalar o Infinity"),
            Step::Folder if self.updates() => t!("Atualizar o Infinity"),
            Step::Folder => t!("Onde instalar"),
            Step::Browse(_) => t!("Escolha a pasta"),
            Step::Working => t!("Instalando"),
            Step::Done => t!("Tudo pronto"),
            Step::Opening => t!("Abrindo"),
        }
    }

    pub fn description(&self) -> String {
        match &self.step {
            Step::License => {
                t!("Livre e de código aberto, com a licença MIT: use, mude e compartilhe, sem garantias.").into()
            }
            Step::Folder if self.updates() => t!("O Infinity já está neste PC. Seus jogos e ajustes continuam.").into(),
            Step::Folder => t!("O programa e os seus dados ficam juntos nessa pasta, e em mais nenhuma.").into(),
            Step::Browse(trail) => match trail.last() {
                Some(folder) => middle(&folder.display().to_string(), 70),
                None => t!("O Infinity cria uma pasta só dele dentro da que você escolher.").into(),
            },
            Step::Working | Step::Done | Step::Opening => middle(&self.folder.display().to_string(), 70),
        }
    }

    /// Há uma versão instalada, que esta vai trocar.
    pub fn updates(&self) -> bool {
        self.places.iter().flatten().any(|place| place.installed)
    }

    pub fn rows(&self) -> Vec<Row> {
        self.choices().into_iter().map(|(_, row)| row).collect()
    }

    pub(super) fn choices(&self) -> Vec<(Choice, Row)> {
        match &self.step {
            Step::License => {
                vec![(Choice::Accept, row(t!("Aceitar e continuar"), "")), (Choice::Quit, row(t!("Sair"), ""))]
            }
            Step::Folder => self.folder_choices(),
            Step::Browse(trail) => {
                let here = trail.last().map(|folder| (Choice::Here(folder.clone()), row(t!("Instalar aqui"), "")));
                let entries = self.entries.iter().map(|entry| {
                    let detail = match entry.kind {
                        files::Kind::Drive(free) => t!("{space} livres", space = bytes(free)),
                        _ => "›".into(),
                    };
                    (Choice::Enter(entry.path.clone()), row(middle(&entry.name, PATH), detail))
                });
                here.into_iter().chain(entries).collect()
            }
            Step::Working | Step::Opening => Vec::new(),
            Step::Done => {
                vec![(Choice::Open, row(t!("Abrir o Infinity"), "")), (Choice::Quit, row(t!("Fechar"), ""))]
            }
        }
    }

    fn folder_choices(&self) -> Vec<(Choice, Row)> {
        let place = |place: &Place| {
            let path = middle(&place.folder.display().to_string(), PATH);
            let label = if place.installed { t!("Atualizar em {path}", path) } else { t!("Instalar em {path}", path) };
            (Choice::Install(place.folder.clone()), row(label, t!("{space} livres", space = bytes(place.free))))
        };
        let mut list: Vec<_> = self.places.iter().flatten().map(place).collect();
        // Com uma versão instalada, outra pasta deixaria duas; e, sem a licença antes, é daqui que se sai.
        list.push(match self.updates() {
            true => (Choice::Quit, row(t!("Sair"), "")),
            false => (Choice::Browse, row(t!("Escolher outra pasta"), "")),
        });
        list
    }
}
