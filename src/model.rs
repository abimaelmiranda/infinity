use crate::{emulators, language::translate, settings::CounterPlace, t};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Steam,
    Epic,
    Manual,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Steam => "Steam",
            Source::Epic => "Epic Games",
            Source::Manual => t!("Meu PC"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Launch {
    /// Abre pelo cliente da loja (`steam://`, `com.epicgames.launcher://`).
    Store { run: String, install: String },
    Exe {
        path: PathBuf,
        #[serde(default)]
        args: String,
    },
    /// Aberto pelo emulador deste console.
    Rom { system: String, path: PathBuf },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArtKind {
    Cover,
    /// Capa já desenhada em formato quadrado, para os temas de ícones.
    Square,
    Hero,
    Logo,
}

impl ArtKind {
    pub fn name(self) -> &'static str {
        match self {
            ArtKind::Cover => "cover",
            ArtKind::Square => "square",
            ArtKind::Hero => "hero",
            ArtKind::Logo => "logo",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Art {
    pub cover: Option<PathBuf>,
    #[serde(default)]
    pub square: Option<PathBuf>,
    pub hero: Option<PathBuf>,
    pub logo: Option<PathBuf>,
    /// De onde baixar o que ainda falta. Vazio quando não há o que baixar.
    #[serde(default)]
    pub cover_urls: Vec<String>,
    #[serde(default)]
    pub hero_urls: Vec<String>,
    #[serde(default)]
    pub logo_urls: Vec<String>,
}

impl Art {
    pub fn file(&self, kind: ArtKind) -> &Option<PathBuf> {
        match kind {
            ArtKind::Cover => &self.cover,
            ArtKind::Square => &self.square,
            ArtKind::Hero => &self.hero,
            ArtKind::Logo => &self.logo,
        }
    }

    /// A imagem existe neste PC.
    pub fn has(&self, kind: ArtKind) -> bool {
        self.file(kind).as_ref().is_some_and(|path| path.is_file())
    }

    pub fn file_mut(&mut self, kind: ArtKind) -> &mut Option<PathBuf> {
        match kind {
            ArtKind::Cover => &mut self.cover,
            ArtKind::Square => &mut self.square,
            ArtKind::Hero => &mut self.hero,
            ArtKind::Logo => &mut self.logo,
        }
    }

    pub fn urls(&self, kind: ArtKind) -> &[String] {
        match kind {
            ArtKind::Cover => &self.cover_urls,
            // Nenhuma loja oferece; só a comunidade.
            ArtKind::Square => &[],
            ArtKind::Hero => &self.hero_urls,
            ArtKind::Logo => &self.logo_urls,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Game {
    /// `steam:620`, `epic:Fortnite`, `manual:1766840000000`.
    pub id: String,
    pub source: Source,
    pub title: String,
    pub launch: Launch,
    #[serde(default)]
    pub installed: bool,
    #[serde(default)]
    pub install_dir: Option<PathBuf>,
    #[serde(default)]
    pub playtime_secs: u64,
    /// Unix, em segundos. Zero quando nunca foi jogado.
    #[serde(default)]
    pub last_played: u64,
    /// Quando entrou à mão; faz o jogo novo aparecer primeiro.
    #[serde(default)]
    pub added: u64,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub developer: String,
    #[serde(default)]
    pub art: Art,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub hidden: bool,
    /// Título escolhido pelo usuário: a sincronização não mexe.
    #[serde(default)]
    pub custom_title: bool,
    #[serde(default)]
    pub publisher: String,
    /// Como "Ação, Indie, RPG".
    #[serde(default)]
    pub genres: String,
    /// Data como a fonte escreveu: "17/set./2020" ou "2020-09-17".
    #[serde(default)]
    pub released: String,
    /// Página da Steam que corresponde a um jogo de fora dela.
    #[serde(default)]
    pub steam_appid: Option<u32>,
    /// Número do jogo no RetroAchievements.
    #[serde(default)]
    pub retro_id: Option<u32>,
    /// Informações escolhidas pelo usuário: a sincronização não mexe.
    #[serde(default)]
    pub custom_details: bool,
    /// A descrição como veio da fonte, quando a que aparece é uma tradução. Igual a ela, não é para traduzir.
    #[serde(default)]
    pub original: Option<String>,
    /// Últimas buscas automáticas de informações e de arte alternativa.
    #[serde(default)]
    pub details_at: u64,
    #[serde(default)]
    pub art_searched_at: u64,
    /// À parte, porque só é procurada quando o tema em uso mostra capas quadradas.
    #[serde(default)]
    pub square_searched_at: u64,
    /// Parar o jogo enquanto o painel do botão Home está aberto. Não serve para jogo online.
    #[serde(default)]
    pub freeze: bool,
    /// Onde o jogo salva, quando a pessoa escolheu a pasta.
    #[serde(default)]
    pub save_dir: Option<PathBuf>,
    /// Como o contador é desenhado neste jogo; `None` segue as configurações.
    #[serde(default)]
    pub counter_place: Option<CounterPlace>,
    /// Conquistas marcadas à mão, por página da Steam: trocar a associação não perde nada.
    #[serde(default)]
    pub marks: BTreeMap<u32, BTreeMap<String, u64>>,
}

impl Game {
    pub fn new(id: String, source: Source, title: String, launch: Launch) -> Self {
        Self {
            id,
            source,
            title,
            launch,
            installed: false,
            install_dir: None,
            playtime_secs: 0,
            last_played: 0,
            added: 0,
            description: String::new(),
            developer: String::new(),
            art: Art::default(),
            favorite: false,
            hidden: false,
            custom_title: false,
            publisher: String::new(),
            genres: String::new(),
            released: String::new(),
            steam_appid: None,
            retro_id: None,
            custom_details: false,
            original: None,
            details_at: 0,
            art_searched_at: 0,
            square_searched_at: 0,
            freeze: false,
            save_dir: None,
            counter_place: None,
            marks: BTreeMap::new(),
        }
    }

    /// Nome interno do jogo na Epic.
    pub fn epic_app(&self) -> Option<&str> {
        self.id.strip_prefix("epic:").filter(|_| self.source == Source::Epic)
    }

    /// O fundo já mostra o nome do jogo: a arte que a Epic manda traz o título; a da Steam, não.
    pub fn hero_has_title(&self) -> bool {
        // Uma imagem escolhida depois ganha outro nome de arquivo.
        let from_store = |path: &PathBuf| path.file_stem().is_some_and(|name| name == ArtKind::Hero.name());
        self.source == Source::Epic && self.art.hero.as_ref().is_some_and(from_store)
    }

    /// Número do jogo na Steam, seja dela ou associado depois.
    pub fn appid(&self) -> Option<u32> {
        match self.source {
            Source::Steam => self.id.strip_prefix("steam:")?.parse().ok(),
            _ => self.steam_appid,
        }
    }

    pub fn is_rom(&self) -> bool {
        matches!(self.launch, Launch::Rom { .. })
    }

    /// De onde o jogo vem: a loja, o console ou este PC.
    pub fn origin(&self) -> &'static str {
        match &self.launch {
            Launch::Rom { system, .. } => {
                emulators::find(system).map_or(t!("Emulador"), |system| translate(system.name))
            }
            _ => self.source.label(),
        }
    }

    pub fn year(&self) -> Option<&str> {
        self.released.split(|c: char| !c.is_ascii_digit()).find(|part| part.len() == 4)
    }
}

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

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// Dia de um instante, como "2026-12-27". Em texto a ordem é a mesma do calendário.
pub fn day(seconds: u64) -> String {
    // Conta em ciclos de 400 anos que começam em março, para o dia bissexto cair no fim.
    let days = seconds / 86_400 + 719_468;
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = era * 400 + year + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{:02}", of_year - (153 * shifted + 2) / 5 + 1)
}

/// Minúsculas e sem acento, para busca e ordenação.
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        })
        .collect()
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
    fn dia_do_calendario() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_709_164_800), "2024-02-29");
        assert_eq!(day(1_798_300_389), "2026-12-26");
    }

    #[test]
    fn ano_em_qualquer_formato() {
        let mut game = game("steam:7", true);
        assert_eq!((game.year(), game.appid()), (None, Some(7)));
        for date in ["17/set./2020", "2020-09-17", "17 Sep, 2020"] {
            game.released = date.into();
            assert_eq!(game.year(), Some("2020"));
        }
    }

    #[test]
    fn so_a_arte_da_epic_traz_o_titulo() {
        let mut game = crate::steam::game(1, "Jogo".into());
        game.art.hero = Some("art/hero.jpg".into());
        assert!(!game.hero_has_title());
        game.source = Source::Epic;
        assert!(game.hero_has_title());
        game.art.hero = Some("art/hero-1766840000.jpg".into());
        assert!(!game.hero_has_title(), "escolhida pelo usuário");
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
