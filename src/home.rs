//! Quem mais responde ao botão Home do controle (Guide no Xbox), além do Infinity.
use crate::{steam, system::pad};
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Programas que também abrem com o Home.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rivals {
    pub steam: bool,
    /// O painel do próprio sistema.
    pub game_bar: bool,
}

impl Rivals {
    pub fn find() -> Self {
        Self { steam: steam::home::is_on(), game_bar: pad::is_home_shared() }
    }

    pub fn any(self) -> bool {
        self.steam || self.game_bar
    }

    /// Deixa cada um como pedido. Os dois são preferências do usuário: não precisa de administrador.
    pub fn apply(self) -> Result<()> {
        let now = Self::find();
        if now.steam != self.steam {
            steam::home::set(self.steam)?;
        }
        if now.game_bar != self.game_bar {
            pad::share_home(self.game_bar)?;
        }
        Ok(())
    }
}
