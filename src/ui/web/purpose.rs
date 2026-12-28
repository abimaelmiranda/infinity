//! Para que uma página da web foi aberta, e o caminho equivalente fora do app.
use infinity::{shop::Offer, t};

/// Para que a página foi aberta.
pub(super) enum Purpose {
    Site,
    /// Entrar na conta da Epic; fecha sozinha.
    Login,
    /// Comprar um jogo. Login e pagamento são entre a pessoa e a loja: o app não lê nada da página.
    Shop(Offer),
}

impl Purpose {
    /// O mesmo caminho fora do app, quando existe um.
    pub(super) fn way_out(&self) -> Option<&'static str> {
        match self {
            Purpose::Site => None,
            Purpose::Login => Some(t!("Entrar pelo navegador")),
            Purpose::Shop(offer) => Some(outside(offer)),
        }
    }
}

/// Onde a oferta abre fora do Infinity.
pub fn outside(offer: &Offer) -> &'static str {
    if offer.has_app() { t!("Abrir no programa da loja") } else { t!("Abrir no navegador") }
}
