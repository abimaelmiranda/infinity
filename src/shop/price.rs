//! Quanto custa e como chegar à página de compra.
use crate::{model::Source, system, t};
use anyhow::Result;

/// O valor na menor unidade informada pela loja e o texto apresentado por ela.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Price {
    pub full: u64,
    pub now: u64,
    pub currency: String,
    pub decimals: u8,
    pub full_label: String,
    pub now_label: String,
}

impl Price {
    /// Porcentagem de desconto, se houver.
    pub fn discount(&self) -> Option<u64> {
        (self.now < self.full)
            .then(|| ((self.full - self.now) as u128 * 100 / self.full as u128) as u64)
            .filter(|percent| *percent > 0)
    }

    pub fn regional(full: u64, now: u64, currency: &str, decimals: u8) -> Self {
        Self {
            full,
            now,
            currency: currency.into(),
            decimals,
            full_label: monetary(full, currency, decimals),
            now_label: monetary(now, currency, decimals),
        }
    }

    pub(super) fn from_steam(full: u64, now: u64, original: &str, current: &str, country: &str) -> Self {
        let marker: String = current
            .chars()
            .filter(|c| !c.is_ascii_digit() && !c.is_whitespace() && !matches!(c, '.' | ',' | '\'' | '’'))
            .collect();
        let currency = match marker.as_str() {
            "R$" => "BRL",
            "€" => "EUR",
            "£" => "GBP",
            "¥" | "￥" if country == "JP" => "JPY",
            "¥" | "￥" if country == "CN" => "CNY",
            "$" if country == "US" => "USD",
            "US$" | "$USD" => "USD",
            "CDN$" | "CA$" => "CAD",
            "A$" | "AU$" => "AUD",
            "NZ$" => "NZD",
            "HK$" => "HKD",
            "NT$" => "TWD",
            "₩" => "KRW",
            "₹" => "INR",
            "zł" => "PLN",
            "₽" => "RUB",
            code if code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) => code,
            _ => "",
        };
        let mut price = Self::regional(full, now, currency, 2);
        if !current.is_empty() {
            price.now_label = current.into();
        }
        if !original.is_empty() {
            price.full_label = original.into();
        }
        price
    }

    pub(super) fn normalized(&self) -> u128 {
        u128::from(self.now) * 10u128.pow(3 - u32::from(self.decimals.min(3)))
    }
}

/// "R$ 1.234,56".
fn reais(cents: u64) -> String {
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

fn monetary(amount: u64, currency: &str, decimals: u8) -> String {
    if currency.is_empty() {
        return t!("Ver preço na loja").into();
    }
    if currency == "BRL" && decimals == 2 {
        return reais(amount);
    }
    let scale = 10u64.pow(u32::from(decimals.min(3)));
    let whole = amount / scale;
    if decimals == 0 {
        return format!("{currency} {whole}");
    }
    format!("{currency} {whole}.{:0width$}", amount % scale, width = usize::from(decimals.min(3)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sale {
    Paid(Price),
    Free,
    /// Tem página, mas não está à venda: ainda não saiu ou foi retirado.
    Closed,
}

impl Sale {
    pub fn label(&self) -> String {
        match self {
            Sale::Paid(price) => price.now_label.clone(),
            Sale::Free => t!("Grátis").into(),
            Sale::Closed => t!("Não está à venda").into(),
        }
    }

    /// Para ordenar: o que não se compra fica por último.
    fn rank(&self, comparable: bool) -> (u8, u128) {
        match self {
            Sale::Free => (0, 0),
            Sale::Paid(price) => (1, if comparable { price.normalized() } else { 0 }),
            Sale::Closed => (2, 0),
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
    pub(super) fn rank(&self, comparable: bool) -> (u8, u128) {
        self.sale.rank(comparable)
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
    fn respeita_formato_da_steam_e_unidade_do_iene() {
        let steam = Price::from_steam(280000, 70000, "¥2,800", "¥700", "JP");
        let epic = Price::regional(2800, 700, "JPY", 0);
        assert_eq!(steam.currency, "JPY");
        assert_eq!(steam.now_label, "¥700");
        assert_eq!(steam.normalized(), epic.normalized());
        assert_eq!(Price::from_steam(2499, 624, "$24.99", "$6.24", "US").currency, "USD");
    }

    #[test]
    fn desconto_arredonda_para_baixo() {
        assert_eq!(Price::regional(8899, 5339, "BRL", 2).discount(), Some(40));
        assert_eq!(Price::regional(100, 100, "BRL", 2).discount(), None);
        assert_eq!(Price::regional(0, 0, "BRL", 2).discount(), None);
    }
}
