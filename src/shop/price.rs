//! Quanto custa e como chegar à página de compra.
use crate::{model::Source, system, t};
use anyhow::Result;

/// Em centavos de real.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Price {
    pub full: u64,
    pub now: u64,
}

impl Price {
    /// Porcentagem de desconto, se houver.
    pub fn discount(self) -> Option<u64> {
        (self.now < self.full).then(|| (self.full - self.now) * 100 / self.full).filter(|percent| *percent > 0)
    }
}

/// "R$ 1.234,56".
pub fn reais(cents: u64) -> String {
    let whole = (cents / 100).to_string();
    let mut text = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            text.push('.');
        }
        text.push(digit);
    }
    format!("R$ {text},{:02}", cents % 100)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sale {
    Paid(Price),
    Free,
    /// Tem página, mas não está à venda: ainda não saiu ou foi retirado.
    Closed,
}

impl Sale {
    pub fn label(self) -> String {
        match self {
            Sale::Paid(price) => reais(price.now),
            Sale::Free => t!("Grátis").into(),
            Sale::Closed => t!("Não está à venda").into(),
        }
    }

    /// Para ordenar: o que não se compra fica por último.
    fn rank(self) -> u64 {
        match self {
            Sale::Free => 0,
            Sale::Paid(price) => price.now,
            Sale::Closed => u64::MAX,
        }
    }
}

/// Um jogo em uma loja.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub source: Source,
    pub sale: Sale,
    /// Nome do pacote, quando o preço é de um conjunto com outros jogos.
    pub bundle: Option<String>,
    /// Abre a página dentro do programa da loja.
    pub(super) app: String,
    /// A mesma página no site da loja.
    pub web: String,
}

impl Offer {
    pub(super) fn rank(&self) -> u64 {
        self.sale.rank()
    }

    /// O programa da loja existe neste PC.
    pub fn has_app(&self) -> bool {
        self.app.split(':').next().is_some_and(system::has_protocol)
    }

    /// Abre a página do jogo fora daqui: no programa da loja ou, sem ele, no navegador.
    pub fn open(&self) -> Result<()> {
        let page = if self.has_app() { &self.app } else { &self.web };
        system::open(page, "", None).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escreve_em_reais() {
        assert_eq!(reais(5339), "R$ 53,39");
        assert_eq!(reais(123_456_705), "R$ 1.234.567,05");
        assert_eq!(reais(9), "R$ 0,09");
    }

    #[test]
    fn desconto_arredonda_para_baixo() {
        assert_eq!(Price { full: 8899, now: 5339 }.discount(), Some(40));
        assert_eq!(Price { full: 100, now: 100 }.discount(), None);
        assert_eq!(Price { full: 0, now: 0 }.discount(), None);
    }
}
