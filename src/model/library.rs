//! Todos os jogos, e como o que uma loja ou pasta informa se junta ao que já estava aqui.
use super::{ArtKind, Game, Launch, Source};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Library {
    pub games: Vec<Game>,
}

impl Library {
    pub fn get(&self, id: &str) -> Option<&Game> {
        self.games.iter().find(|game| game.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Game> {
        self.games.iter_mut().find(|game| game.id == id)
    }

    /// Junta os jogos achados na pasta de um console. O que sumiu dela continua aqui, como não instalado.
    pub fn merge_roms(&mut self, system: &str, found: Vec<Game>) -> usize {
        for game in &mut self.games {
            if matches!(&game.launch, Launch::Rom { system: own, .. } if own == system) {
                game.installed = found.iter().any(|other| other.id == game.id);
            }
        }
        let new: Vec<Game> = found.into_iter().filter(|game| self.get(&game.id).is_none()).collect();
        let count = new.len();
        self.games.extend(new);
        count
    }

    /// Junta o que a loja informou com o que já existia. `incoming` traz sempre
    /// todos os jogos instalados daquela loja, então quem não veio não está instalado.
    /// Nada é apagado: favoritos, ocultos, arte e tempo jogado são preservados.
    pub fn merge(&mut self, source: Source, incoming: Vec<Game>) {
        for game in self.games.iter_mut().filter(|game| game.source == source) {
            if !incoming.iter().any(|other| other.id == game.id) {
                game.installed = false;
                game.install_dir = None;
            }
        }
        for mut new in incoming {
            // A Epic às vezes repete o nome no lugar da descrição; vazia, ela é buscada em outra fonte.
            let repeats = |description: &str| description == new.title;
            let empty = repeats(&new.description);
            if let Some(old) = self.get_mut(&new.id)
                && !old.custom_details
                && !old.description.is_empty()
                && repeats(&old.description)
            {
                old.description.clear();
                old.details_at = 0;
            }
            if empty {
                new.description.clear();
            }
            let Some(old) = self.get_mut(&new.id) else {
                self.games.push(new);
                continue;
            };
            if !old.custom_title && !new.title.is_empty() {
                old.title = new.title;
            }
            old.launch = new.launch;
            old.installed = new.installed;
            old.install_dir = new.install_dir;
            old.playtime_secs = old.playtime_secs.max(new.playtime_secs);
            old.last_played = old.last_played.max(new.last_played);
            let same = old.original.as_ref() == Some(&new.description);
            if !new.description.is_empty() && !old.custom_details && !same && old.description != new.description {
                old.description = new.description;
                old.original = None;
            }
            if !new.developer.is_empty() && !old.custom_details {
                old.developer = new.developer;
            }
            for kind in [ArtKind::Cover, ArtKind::Hero, ArtKind::Logo] {
                if !old.art.has(kind) {
                    *old.art.file_mut(kind) = new.art.file(kind).clone();
                }
            }
            if !new.art.cover_urls.is_empty() {
                old.art.cover_urls = new.art.cover_urls;
            }
            if !new.art.hero_urls.is_empty() {
                old.art.hero_urls = new.art.hero_urls;
            }
            if !new.art.logo_urls.is_empty() {
                old.art.logo_urls = new.art.logo_urls;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str, installed: bool) -> Game {
        Game {
            installed,
            playtime_secs: 10,
            last_played: 5,
            ..Game::new(
                id.into(),
                Source::Steam,
                id.into(),
                Launch::Store { run: String::new(), install: String::new() },
            )
        }
    }

    #[test]
    fn merge_preserva_escolhas_do_usuario() {
        let mut library = Library { games: vec![game("a", true), game("b", true)] };
        library.games[0].favorite = true;
        library.games[0].title = "Meu nome".into();
        library.games[0].custom_title = true;
        library.games[0].playtime_secs = 99;
        library.merge(Source::Steam, vec![game("a", true), game("c", false)]);
        let a = library.get("a").unwrap();
        assert!(a.favorite && a.installed);
        assert_eq!(a.title, "Meu nome");
        assert_eq!(a.playtime_secs, 99);
        assert!(!library.get("b").unwrap().installed, "b saiu do disco, mas segue na biblioteca");
        assert!(library.get("c").is_some());
    }

    #[test]
    fn descricao_que_so_repete_o_nome_e_descartada() {
        let mut game = crate::steam::game(1, "Sifu".into());
        game.description = "Sifu".into();
        let mut library = Library { games: vec![Game { details_at: 5, ..game.clone() }] };
        library.merge(Source::Steam, vec![game.clone()]);
        assert!(library.games[0].description.is_empty() && library.games[0].details_at == 0, "será buscada de novo");
        library.games[0].description = "Um jogo de kung fu".into();
        library.merge(Source::Steam, vec![game]);
        assert_eq!(library.games[0].description, "Um jogo de kung fu");
    }

    #[test]
    fn merge_nao_toca_em_outra_loja() {
        let mut manual = game("m", true);
        manual.source = Source::Manual;
        let mut library = Library { games: vec![manual] };
        library.merge(Source::Steam, vec![]);
        assert!(library.games[0].installed);
    }
}
