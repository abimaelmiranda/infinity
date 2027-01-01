//! Coleções, filtros e versões de um jogo na biblioteca.
use super::{Game, Launch, Library, Source, fold};
use crate::t;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterKind {
    Collection,
    Genre,
    Platform,
    Status,
}

impl FilterKind {
    pub const ALL: [Self; 4] = [Self::Collection, Self::Genre, Self::Platform, Self::Status];

    pub fn label(self) -> &'static str {
        match self {
            Self::Collection => t!("Coleção"),
            Self::Genre => t!("Gênero"),
            Self::Platform => t!("Plataforma"),
            Self::Status => t!("Situação"),
        }
    }

    fn values(self, game: &Game) -> Vec<(String, String)> {
        match self {
            Self::Collection => game.collections.iter().map(|name| (fold(name), name.clone())).collect(),
            Self::Genre => game
                .genres
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(|name| (fold(name), name.to_string()))
                .collect(),
            Self::Platform => {
                let key = match &game.launch {
                    Launch::Rom { system, .. } => format!("rom:{system}"),
                    _ => match game.source {
                        Source::Steam => "steam".into(),
                        Source::Epic => "epic".into(),
                        Source::Manual => "pc".into(),
                    },
                };
                vec![(key, game.origin().into())]
            }
            Self::Status => vec![(
                if game.installed { "installed" } else { "uninstalled" }.into(),
                if game.installed { t!("Instalados") } else { t!("Não instalados") }.into(),
            )],
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryFilter {
    pub collection: String,
    pub genre: String,
    pub platform: String,
    pub status: String,
}

impl LibraryFilter {
    pub fn value(&self, kind: FilterKind) -> &str {
        match kind {
            FilterKind::Collection => &self.collection,
            FilterKind::Genre => &self.genre,
            FilterKind::Platform => &self.platform,
            FilterKind::Status => &self.status,
        }
    }

    pub fn set(&mut self, kind: FilterKind, value: String) {
        *match kind {
            FilterKind::Collection => &mut self.collection,
            FilterKind::Genre => &mut self.genre,
            FilterKind::Platform => &mut self.platform,
            FilterKind::Status => &mut self.status,
        } = value;
    }

    pub fn count(&self) -> usize {
        FilterKind::ALL.iter().filter(|kind| !self.value(**kind).is_empty()).count()
    }

    pub fn accepts(&self, game: &Game) -> bool {
        FilterKind::ALL.iter().all(|kind| {
            let value = self.value(*kind);
            value.is_empty() || kind.values(game).iter().any(|(key, _)| key == value)
        })
    }
}

impl Game {
    pub fn set_collections(&mut self, text: &str) {
        let mut unique = BTreeMap::new();
        for name in text.split(',').map(str::trim).filter(|name| !name.is_empty()) {
            unique.entry(fold(name)).or_insert_with(|| name.to_string());
        }
        self.collections = unique.into_values().collect();
    }
}

impl Library {
    pub fn filter_choices(&self, kind: FilterKind) -> Vec<(String, String)> {
        let mut choices = BTreeMap::new();
        for game in self.games.iter().filter(|game| !game.hidden) {
            for (key, label) in kind.values(game) {
                choices.entry(key).or_insert(label);
            }
        }
        let mut choices: Vec<_> = choices.into_iter().collect();
        choices.sort_by_cached_key(|(_, label)| fold(label));
        choices
    }

    /// Só une uma ficha Steam com uma Epic quando o título é igual e os identificadores conhecidos concordam.
    pub fn versions(&self, id: &str) -> Vec<&Game> {
        let Some(game) = self.get(id) else { return Vec::new() };
        let key = crate::shop::matching::key(&game.title);
        let candidates: Vec<_> = self
            .games
            .iter()
            .filter(|other| !other.hidden && crate::shop::matching::key(&other.title) == key && is_store(other))
            .collect();
        if candidates.len() == 2
            && same_release(candidates[0], candidates[1])
            && candidates.iter().any(|other| other.id == id)
        {
            candidates
        } else {
            vec![game]
        }
    }

    pub fn prefer(&mut self, id: &str) -> bool {
        let ids: Vec<_> = self.versions(id).iter().map(|game| game.id.clone()).collect();
        if ids.len() != 2 {
            return false;
        }
        for member in &mut self.games {
            if ids.contains(&member.id) {
                member.preferred_release = member.id == id;
            }
        }
        true
    }

    pub fn group_versions<'a>(&self, games: Vec<&'a Game>) -> Vec<&'a Game> {
        let mut groups: HashMap<String, Vec<&Game>> = HashMap::new();
        for game in self.games.iter().filter(|game| !game.hidden && is_store(game)) {
            groups.entry(crate::shop::matching::key(&game.title)).or_default().push(game);
        }
        let mut visible: HashMap<&str, &Game> = games.iter().map(|game| (game.id.as_str(), *game)).collect();
        for pair in groups.values().filter(|pair| pair.len() == 2 && same_release(pair[0], pair[1])) {
            let (Some(a), Some(b)) = (visible.get(pair[0].id.as_str()), visible.get(pair[1].id.as_str())) else {
                continue;
            };
            let remove = if rank(a) >= rank(b) { b.id.as_str() } else { a.id.as_str() };
            visible.remove(remove);
        }
        games.into_iter().filter(|game| visible.contains_key(game.id.as_str())).collect()
    }
}

fn is_store(game: &Game) -> bool {
    matches!(game.source, Source::Steam | Source::Epic) && !crate::shop::matching::key(&game.title).is_empty()
}

fn same_release(a: &Game, b: &Game) -> bool {
    a.source != b.source
        && (a.appid().is_none() || b.appid().is_none() || a.appid() == b.appid())
        && (a.year().is_none() || b.year().is_none() || a.year() == b.year())
}

fn rank(game: &Game) -> (bool, bool, u64, bool) {
    (game.preferred_release, game.installed, game.last_played, game.source == Source::Steam)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game(id: &str, source: Source, installed: bool) -> Game {
        Game {
            installed,
            ..Game::new(
                id.into(),
                source,
                "Jogo igual".into(),
                Launch::Store { run: String::new(), install: String::new() },
            )
        }
    }

    #[test]
    fn colecoes_e_filtros_combinados() {
        let mut game = game("steam:1", Source::Steam, true);
        game.set_collections("Campanha, campanha, RPG, ,");
        game.genres = "Ação, RPG".into();
        assert_eq!(game.collections, ["Campanha", "RPG"]);
        let mut filters = LibraryFilter::default();
        filters.set(FilterKind::Collection, "campanha".into());
        filters.set(FilterKind::Genre, "acao".into());
        assert!(filters.accepts(&game));
        filters.set(FilterKind::Status, "uninstalled".into());
        assert!(!filters.accepts(&game));
    }

    #[test]
    fn agrupa_apenas_par_de_lojas_e_respeita_preferencia() {
        let mut library =
            Library { games: vec![game("steam:1", Source::Steam, false), game("epic:2", Source::Epic, true)] };
        let selected = |library: &Library| library.group_versions(library.games.iter().collect())[0].id.clone();
        assert_eq!(selected(&library), "epic:2");
        assert!(library.prefer("steam:1"));
        assert_eq!(selected(&library), "steam:1");
        library.games[1].steam_appid = Some(88);
        assert_eq!(library.group_versions(library.games.iter().collect()).len(), 2);
    }
}
