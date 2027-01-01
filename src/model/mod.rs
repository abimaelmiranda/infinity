//! O que o app sabe de cada jogo, e a biblioteca que junta todos.
mod execution;
mod library;
mod organization;
pub use execution::{ExecutionProfile, Runner};
pub use organization::{FilterKind, LibraryFilter};

use crate::{emulators, language::translate, settings::CounterPlace, t};
pub use library::Library;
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
    /// A pessoa pediu que ele nunca pare. Sem nenhuma das duas escolhas, quem decide é o app.
    #[serde(default)]
    pub keep_running: bool,
    /// Onde o jogo salva, quando a pessoa escolheu a pasta.
    #[serde(default)]
    pub save_dir: Option<PathBuf>,
    /// Como o contador é desenhado neste jogo; `None` segue as configurações.
    #[serde(default)]
    pub counter_place: Option<CounterPlace>,
    /// Conquistas marcadas à mão, por página da Steam: trocar a associação não perde nada.
    #[serde(default)]
    pub marks: BTreeMap<u32, BTreeMap<String, u64>>,
    #[serde(default)]
    pub execution: ExecutionProfile,
    #[serde(default)]
    pub collections: Vec<String>,
    #[serde(default)]
    pub preferred_release: bool,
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
            keep_running: false,
            save_dir: None,
            counter_place: None,
            marks: BTreeMap::new(),
            execution: ExecutionProfile::default(),
            collections: Vec::new(),
            preferred_release: false,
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
                emulators::find(system).map_or(t!("Emulador"), |system| translate(&system.name))
            }
            _ => self.source.label(),
        }
    }

    pub fn year(&self) -> Option<&str> {
        self.released.split(|c: char| !c.is_ascii_digit()).find(|part| part.len() == 4)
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

    #[test]
    fn dia_do_calendario() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_709_164_800), "2024-02-29");
        assert_eq!(day(1_798_300_389), "2026-12-26");
    }

    #[test]
    fn ano_em_qualquer_formato() {
        let mut game = crate::steam::game(7, "Jogo".into());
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
}
