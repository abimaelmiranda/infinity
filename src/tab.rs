//! Abas do alto da tela e que jogos cada uma mostra.
use crate::{
    model::{Game, Launch, Source},
    recomps, t,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tab {
    Games,
    Favorites,
    Installed,
    Steam,
    Epic,
    /// Jogos de fora das lojas.
    Computer,
    Emulated,
    Console(Console),
    Recompiled,
    Hidden,
    /// Busca nas lojas; não mostra a biblioteca.
    Shop,
}

/// Consoles que o catálogo já oferece, com abas opcionais para ROMs e recompilações.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Console {
    Ps1,
    Ps2,
    Ps3,
    Ps4,
    Psp,
    Ds,
    Gba,
    N64,
    Wii,
    X360,
}

impl Console {
    fn label(self) -> &'static str {
        match self {
            Self::Ps1 => "PS1",
            Self::Ps2 => "PS2",
            Self::Ps3 => "PS3",
            Self::Ps4 => "PS4",
            Self::Psp => "PSP",
            Self::Ds => "Nintendo DS",
            Self::Gba => "Game Boy / GBA",
            Self::N64 => "Nintendo 64",
            Self::Wii => "GameCube / Wii",
            Self::X360 => "Xbox 360",
        }
    }

    fn accepts(self, game: &Game) -> bool {
        let system = match self {
            Self::Ps1 => "ps1",
            Self::Ps2 => "ps2",
            Self::Ps3 => "ps3",
            Self::Ps4 => "ps4",
            Self::Psp => "psp",
            Self::Ds => "ds",
            Self::Gba => "gba",
            Self::N64 => "n64",
            Self::Wii => "wii",
            Self::X360 => "x360",
        };
        if let Launch::Rom { system: own, .. } = &game.launch {
            return own == system;
        }
        if !game.id.starts_with("recomp:") {
            return false;
        }
        let console = match self {
            Self::Ps1 => "PlayStation",
            Self::Ps2 => "PlayStation 2",
            Self::Ps3 => "PlayStation 3",
            Self::Ps4 => "PlayStation 4",
            Self::Wii => "GameCube",
            _ => self.label(),
        };
        recomps::in_library(&game.id).any(|recomp| recomp.console == console)
    }
}

impl Tab {
    /// Na ordem em que aparecem.
    pub const ALL: [Tab; 20] = [
        Tab::Games,
        Tab::Favorites,
        Tab::Installed,
        Tab::Steam,
        Tab::Epic,
        Tab::Computer,
        Tab::Emulated,
        Tab::Console(Console::Ps1),
        Tab::Console(Console::Ps2),
        Tab::Console(Console::Ps3),
        Tab::Console(Console::Ps4),
        Tab::Console(Console::Psp),
        Tab::Console(Console::Ds),
        Tab::Console(Console::Gba),
        Tab::Console(Console::N64),
        Tab::Console(Console::Wii),
        Tab::Console(Console::X360),
        Tab::Recompiled,
        Tab::Hidden,
        Tab::Shop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Games => t!("Jogos"),
            Tab::Favorites => t!("Favoritos"),
            Tab::Installed => t!("Instalados"),
            Tab::Steam => "Steam",
            Tab::Epic => "Epic",
            Tab::Computer => t!("Meu PC"),
            Tab::Emulated => t!("Emulados"),
            Tab::Console(console) => console.label(),
            Tab::Recompiled => t!("Recompilações"),
            Tab::Hidden => t!("Ocultos"),
            Tab::Shop => t!("Loja"),
        }
    }

    pub fn accepts(self, game: &Game) -> bool {
        match self {
            Tab::Hidden => game.hidden,
            Tab::Shop => false,
            _ if game.hidden => false,
            Tab::Games => true,
            Tab::Favorites => game.favorite,
            Tab::Installed => game.installed,
            Tab::Steam => game.source == Source::Steam,
            Tab::Epic => game.source == Source::Epic,
            Tab::Computer => game.source == Source::Manual && !game.is_rom(),
            Tab::Emulated => game.is_rom(),
            Tab::Console(console) => console.accepts(game),
            Tab::Recompiled => game.id.starts_with("recomp:"),
        }
    }

    /// As escolhidas, mais "Jogos" e a aberta agora: "Ocultos" pelo menu aparece só enquanto está na tela.
    pub fn visible(chosen: &[Tab], open: Tab) -> Vec<Tab> {
        Self::ALL.into_iter().filter(|tab| *tab == Tab::Games || *tab == open || chosen.contains(tab)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Launch;

    fn rom() -> Game {
        let launch = Launch::Rom { system: "psp".into(), path: "a.iso".into() };
        Game::new("rom:psp:1".into(), Source::Manual, "Patapon".into(), launch)
    }

    #[test]
    fn oculto_so_aparece_na_aba_dele() {
        let game = Game { hidden: true, favorite: true, ..rom() };
        let shown: Vec<Tab> = Tab::ALL.into_iter().filter(|tab| tab.accepts(&game)).collect();
        assert_eq!(shown, [Tab::Hidden]);
    }

    #[test]
    fn emulado_tem_aba_propria() {
        assert!(Tab::Emulated.accepts(&rom()) && Tab::Games.accepts(&rom()));
        assert!(!Tab::Computer.accepts(&rom()));
    }

    #[test]
    fn abas_de_console_e_recomp_sao_opcionais_e_classificam_jogos() {
        let game = rom();
        assert!(Tab::Console(Console::Psp).accepts(&game));
        assert!(!Tab::Console(Console::Ps2).accepts(&game));
        assert!(!Tab::Recompiled.accepts(&game));
        let recomp = recomps::of("Nintendo 64").next().unwrap();
        let game = Game::new(
            recomp.game_id(),
            Source::Manual,
            recomp.game.clone(),
            Launch::Exe { path: "game.exe".into(), args: String::new() },
        );
        assert!(Tab::Console(Console::N64).accepts(&game));
        assert!(Tab::Recompiled.accepts(&game));
        assert!(!Tab::Console(Console::Ps2).accepts(&game));
        let defaults = crate::settings::Settings::default();
        assert!(!defaults.tabs.iter().any(|tab| matches!(tab, Tab::Console(_) | Tab::Recompiled)));
        let chosen = [Tab::Console(Console::Ps2), Tab::Recompiled];
        let serialized = serde_json::to_string(&chosen).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Tab>>(&serialized).unwrap(), chosen);
    }

    #[test]
    fn a_aba_aberta_sempre_aparece() {
        assert_eq!(Tab::visible(&[Tab::Shop], Tab::Games), [Tab::Games, Tab::Shop]);
        assert_eq!(Tab::visible(&[Tab::Shop], Tab::Hidden), [Tab::Games, Tab::Hidden, Tab::Shop]);
    }
}
