//! Abas do alto da tela e que jogos cada uma mostra.
use crate::{
    model::{Game, Source},
    t,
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
    Hidden,
    /// Busca nas lojas; não mostra a biblioteca.
    Shop,
}

impl Tab {
    /// Na ordem em que aparecem.
    pub const ALL: [Tab; 9] = [
        Tab::Games,
        Tab::Favorites,
        Tab::Installed,
        Tab::Steam,
        Tab::Epic,
        Tab::Computer,
        Tab::Emulated,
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
    fn a_aba_aberta_sempre_aparece() {
        assert_eq!(Tab::visible(&[Tab::Shop], Tab::Games), [Tab::Games, Tab::Shop]);
        assert_eq!(Tab::visible(&[Tab::Shop], Tab::Hidden), [Tab::Games, Tab::Hidden, Tab::Shop]);
    }
}
