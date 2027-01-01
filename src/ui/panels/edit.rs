//! Correção à mão do título, dos argumentos e das informações de um jogo.
use crate::ui::{
    Launcher, Msg,
    panels::{
        Panel,
        commands::{Command, Commands},
        execution::ExecutionField,
        explorer::Purpose,
        row,
    },
    view::text::shorten,
};
use infinity::{
    manual,
    media::{self, Details},
    model::{Game, Launch, Source, now},
    t,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Edit {
    Title,
    Collections,
    Args,
    Execution(ExecutionField),
    Fact(Fact),
}

/// Uma das informações mostradas na tela do jogo.
#[derive(Clone, Copy, PartialEq)]
pub enum Fact {
    Description,
    Genres,
    Developer,
    Publisher,
    Released,
}

impl Fact {
    const ALL: [Self; 5] = [Self::Description, Self::Genres, Self::Developer, Self::Publisher, Self::Released];

    pub fn label(self) -> &'static str {
        match self {
            Self::Description => t!("Descrição"),
            Self::Genres => t!("Gênero"),
            Self::Developer => t!("Desenvolvedora"),
            Self::Publisher => t!("Publicadora"),
            Self::Released => t!("Lançamento"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Genres => t!("Separe por vírgulas, como em Ação, RPG."),
            Self::Released => t!("Escreva como quiser, com o ano em quatro números."),
            _ => t!("Vazio, o campo some da tela do jogo."),
        }
    }

    fn of(self, game: &mut Game) -> &mut String {
        match self {
            Self::Description => &mut game.description,
            Self::Genres => &mut game.genres,
            Self::Developer => &mut game.developer,
            Self::Publisher => &mut game.publisher,
            Self::Released => &mut game.released,
        }
    }
}

impl Launcher {
    pub(super) fn open_entrypoint(&mut self, id: String) {
        let Some(game) = self.library.get(&id) else { return };
        let Launch::Exe { path, .. } = &game.launch else { return };
        if game.source != Source::Manual {
            return;
        }
        let path = path.clone();
        self.change_folder(Purpose::Entrypoint(id), &path);
    }

    pub(super) fn choose_entrypoint(&mut self, id: &str, path: std::path::PathBuf) {
        if self
            .library
            .games
            .iter()
            .any(|game| game.id != id && matches!(&game.launch, Launch::Exe { path: other, .. } if *other == path))
        {
            return self.notify_user(t!("Esse jogo já está na biblioteca"));
        }
        let Some(game) = self.library.get_mut(id) else { return };
        if !manual::change_entrypoint(game, path) {
            return self.notify_user(t!("Não foi possível trocar o arquivo de início"));
        }
        self.dirty = true;
        self.panels.pop();
        self.notify_user(t!("Arquivo de início atualizado"));
    }

    pub(super) fn facts_commands(&self, id: &str) -> Commands {
        let Some(mut game) = self.library.get(id).cloned() else { return Vec::new() };
        let mut list = vec![(Command::Edit(Edit::Title), row(t!("Nome"), shorten(&game.title, 60)))];
        list.push((Command::Collections, row(t!("Coleções"), game.collections.join(", "))));
        list.extend(
            Fact::ALL
                .into_iter()
                .map(|fact| (Command::Edit(Edit::Fact(fact)), row(fact.label(), shorten(fact.of(&mut game), 60)))),
        );
        if game.custom_details {
            list.push((Command::RestoreFacts, row(t!("Desfazer as mudanças"), t!("menos o nome"))));
        }
        list
    }

    pub(super) fn open_edit(&mut self, id: String, field: Edit) {
        let Some(game) = self.library.get_mut(&id) else { return };
        let value = match (field, &game.launch) {
            (Edit::Args, Launch::Exe { args, .. }) => args.clone(),
            (Edit::Execution(field), _) => field.value(&game.execution),
            (Edit::Fact(fact), _) => fact.of(game).clone(),
            (Edit::Collections, _) => game.collections.join(", "),
            _ => game.title.clone(),
        };
        self.panels.push(Panel::Edit { id, field, value, after: String::new() });
    }

    pub(super) fn confirm_edit(&mut self) {
        let Some(Panel::Edit { id, field, value, after }) = self.panels.last() else { return };
        let (id, field, value) = (id.clone(), *field, format!("{value}{after}").trim().to_string());
        if let Edit::Execution(field) = field {
            let Some(game) = self.library.get_mut(&id) else { return };
            if let Err(error) = field.apply(&mut game.execution, value) {
                return self.notify_user(error.to_string());
            }
            self.dirty = true;
            self.panels.pop();
            return;
        }
        match field {
            // Costuma-se corrigir mais de uma: volta para a lista.
            Edit::Title | Edit::Collections | Edit::Fact(_) => _ = self.panels.pop(),
            Edit::Args | Edit::Execution(_) => _ = self.panels.pop(),
        }
        self.apply_edit(&id, field, value);
    }

    fn apply_edit(&mut self, id: &str, field: Edit, value: String) {
        let Some(game) = self.library.get_mut(id) else { return };
        match field {
            Edit::Title if value.is_empty() => return,
            Edit::Title => {
                game.title = value;
                game.custom_title = true;
            }
            Edit::Collections => game.set_collections(&value),
            Edit::Args => {
                if let Launch::Exe { args, .. } = &mut game.launch {
                    *args = value;
                }
            }
            Edit::Execution(_) => return,
            Edit::Fact(fact) => {
                if *fact.of(game) == value {
                    return;
                }
                if fact == Fact::Description {
                    // Escrita à mão, fica como está em qualquer idioma.
                    game.original = Some(value.clone());
                }
                *fact.of(game) = value;
                game.custom_details = true;
                // Um campo esvaziado de propósito não é preenchido pela busca automática.
                game.details_at = now();
            }
        }
        self.dirty = true;
        self.reorder(None);
    }

    /// Busca de novo o que as fontes dizem. Nada se perde se elas não responderem.
    pub(super) fn restore_facts(&mut self, id: &str) {
        let Some(game) = self.library.get(id).cloned() else { return };
        self.notify_user(t!("Buscando as informações originais"));
        let settings = self.settings.clone();
        self.background(move |_, tx| {
            let result = media::automatic(&game, &settings).map_err(|problem| problem.to_string());
            _ = tx.send_blocking(Msg::FactsRestored(game.id, result));
        });
    }

    pub fn facts_restored(&mut self, id: &str, result: Result<Option<Details>, String>) {
        let Some(game) = self.library.get_mut(id) else { return };
        let text = match result {
            Err(problem) => t!("Não foi possível buscar: {problem}", problem),
            Ok(None) if game.source == Source::Manual => {
                t!("Nenhuma informação encontrada para esse nome; as suas foram mantidas").into()
            }
            Ok(found) => {
                let text = match found {
                    Some(details) => {
                        details.apply(game, true);
                        t!("Informações originais de {title}", title = game.title)
                    }
                    None => t!("A próxima sincronização traz as informações da loja").into(),
                };
                game.custom_details = false;
                self.dirty = true;
                // A linha de desfazer, que estava em foco, saiu da lista.
                if let Some(Panel::Facts { selected, .. }) = self.panels.last_mut() {
                    *selected = 0;
                }
                text
            }
        };
        self.notify_user(text);
        self.translate_descriptions();
    }
}
