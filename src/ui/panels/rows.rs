//! O texto de cada linha dos painéis.
use crate::ui::{
    Launcher,
    panels::{Panel, question::Question, tuning::tuning_rows},
    view::text::bytes,
};
use infinity::{files, system::power::Power, t};

pub struct Row {
    pub label: String,
    pub detail: String,
    pub switch: Option<bool>,
    pub color: Option<u32>,
}

pub fn row(label: impl Into<String>, detail: impl Into<String>) -> Row {
    Row { label: label.into(), detail: detail.into(), switch: None, color: None }
}

pub fn switch(label: &str, on: bool) -> Row {
    Row { label: label.into(), detail: String::new(), switch: Some(on), color: None }
}

impl Launcher {
    pub fn rows(&self, panel: &Panel) -> Vec<Row> {
        if let Some((commands, _)) = self.commands(panel) {
            return commands.into_iter().map(|(_, row)| row).collect();
        }
        match panel {
            Panel::Candidates { found, .. } => found
                .iter()
                .map(|candidate| row(candidate.title.clone(), candidate.path.display().to_string()))
                .collect(),
            Panel::Add { matches, .. } => matches
                .iter()
                .map(|found| row(found.name.clone(), found.source))
                .chain([row(t!("Usar o nome como está"), t!("sem escolher"))])
                .collect(),
            Panel::Identify { matches, .. } => matches.iter().map(|found| row(found.name.clone(), "")).collect(),
            Panel::Achievements { .. } => {
                self.achievements.list.iter().map(|item| row(item.title.clone(), "")).collect()
            }
            Panel::Tuning { tuner, launcher, .. } => tuning_rows(tuner, launcher.is_some()),
            Panel::Product { id, .. } => {
                let offers = self.shop.product(id).map(|product| product.offers.as_slice()).unwrap_or_default();
                offers.iter().map(|offer| row(offer.source.label(), offer.sale.label())).collect()
            }
            Panel::Confirm { what, id, .. } => {
                let installed = self.library.get(id).is_some_and(|game| game.installed);
                let label = match what {
                    Question::Files if !installed => {
                        return vec![row(t!("Continuar baixando"), ""), row(t!("Cancelar instalação"), "")];
                    }
                    Question::Update => return vec![row(t!("Depois"), ""), row(t!("Reabrir agora"), "")],
                    Question::Game => t!("Remover"),
                    Question::Files => t!("Desinstalar"),
                    Question::Power(Power::Restart) => t!("Reiniciar"),
                    Question::Power(_) => t!("Desligar"),
                    Question::Restore(_) => t!("Voltar a esta cópia"),
                    Question::Inject(_) => t!("Usar assim mesmo"),
                    Question::AddHeat => t!("Instalar"),
                    Question::Tool(_) => t!("Baixar"),
                    Question::Reports => t!("Juntar em um arquivo"),
                    Question::RemoveHeat(_) => t!("Remover"),
                    Question::GridKey | Question::Pages => t!("Apagar"),
                    Question::Recomp(_) => t!("Desinstalar"),
                    Question::Steam | Question::Epic | Question::Retro => t!("Desconectar"),
                };
                vec![row(t!("Cancelar"), ""), row(label, "")]
            }
            Panel::Install { id, places, needed, .. } => {
                self.install_choices(id, places, *needed).into_iter().map(|(_, row)| row).collect()
            }
            Panel::Files { purpose, trail, entries, .. } => {
                let here = purpose.accepts_folder(trail).then(|| row(purpose.folder_label(), ""));
                let entries = entries.iter().map(|entry| {
                    let detail = match entry.kind {
                        files::Kind::Folder => "›".into(),
                        files::Kind::Drive(free) => t!("{space} livres", space = bytes(free)),
                        files::Kind::File(size) => bytes(size),
                    };
                    row(entry.name.clone(), detail)
                });
                here.into_iter().chain(purpose.reset_label().map(|label| row(label, ""))).chain(entries).collect()
            }
            Panel::Artwork { found, .. } => [row(t!("Escolher um arquivo"), "")]
                .into_iter()
                .chain(found.iter().map(|image| row(image.source, "")))
                .collect(),
            Panel::Details { found, .. } => found
                .iter()
                .map(|details| row(details.name.clone(), format!("{} {}", details.source, details.released)))
                .collect(),
            _ => Vec::new(),
        }
    }
}
