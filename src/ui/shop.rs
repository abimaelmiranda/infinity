//! Aba Loja: o que foi buscado, onde está a seleção e a página de um jogo à venda.
use crate::ui::{Launcher, Msg, panels::Panel, plain};
use gpui::Window;
use infinity::{
    gamepad::Action,
    media,
    model::{Source, fold},
    shop::{self, Found, Offer, Product},
    steam, t,
    tab::Tab,
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

/// Resultados por linha.
pub const COLUMNS: usize = 3;

/// Espera a digitação parar antes de perguntar às lojas.
const PAUSE: Duration = Duration::from_millis(450);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Focus {
    #[default]
    Field,
    Card(usize),
}

#[derive(Default)]
pub struct Storefront {
    pub query: String,
    pub typing: bool,
    pub loading: bool,
    pub products: Vec<Product>,
    pub focus: Focus,
    pub problem: Option<String>,
    /// Número da busca mais nova; as respostas das outras são descartadas.
    latest: Arc<AtomicU64>,
}

/// Respostas das threads da loja.
pub enum ShopMsg {
    Found(u64, Result<Found, String>),
    Cover(String, PathBuf),
    Hero(String, PathBuf),
    Described(String, media::Details),
}

impl Storefront {
    pub fn product(&self, id: &str) -> Option<&Product> {
        self.products.iter().find(|product| product.id == id)
    }

    fn product_mut(&mut self, id: &str) -> Option<&mut Product> {
        self.products.iter_mut().find(|product| product.id == id)
    }

    fn step(&mut self, action: Action) {
        self.focus = moved(self.focus, action, self.products.len());
    }

    /// Sai do campo e, se já há resultados, vai para o primeiro.
    pub fn leave_field(&mut self) {
        self.typing = false;
        if self.focus == Focus::Field && !self.products.is_empty() {
            self.focus = Focus::Card(0);
        }
    }
}

fn moved(focus: Focus, action: Action, count: usize) -> Focus {
    let Focus::Card(index) = focus else {
        return if action == Action::Down && count > 0 { Focus::Card(0) } else { focus };
    };
    let last = count.saturating_sub(1);
    match action {
        Action::Left if index % COLUMNS > 0 => Focus::Card(index - 1),
        Action::Right if index % COLUMNS < COLUMNS - 1 && index < last => Focus::Card(index + 1),
        Action::Up if index < COLUMNS => Focus::Field,
        Action::Up => Focus::Card(index - COLUMNS),
        // Da penúltima linha, desce mesmo que a última seja mais curta.
        Action::Down if index / COLUMNS < last / COLUMNS => Focus::Card((index + COLUMNS).min(last)),
        _ => focus,
    }
}

impl Launcher {
    pub fn shop_action(&mut self, action: Action) {
        let was_typing = std::mem::take(&mut self.shop.typing);
        match action {
            Action::Menu => self.open_menu(),
            Action::PreviousTab | Action::NextTab => self.step_tab(action == Action::NextTab, true),
            Action::Back if was_typing => {}
            Action::Back if self.shop.focus != Focus::Field => self.shop.focus = Focus::Field,
            Action::Back => {
                self.shop.query.clear();
                self.search_shops();
            }
            Action::Confirm => match self.shop.focus {
                Focus::Field => self.shop.typing = true,
                Focus::Card(index) => self.open_product(index),
            },
            Action::Left | Action::Right if self.shop.focus == Focus::Field => {
                self.step_tab(action == Action::Right, false);
            }
            Action::Up | Action::Down | Action::Left | Action::Right => self.shop.step(action),
            _ => {}
        }
    }

    /// Pergunta às lojas o que está escrito, depois de uma pausa na digitação.
    pub fn search_shops(&mut self) {
        let epoch = self.shop.latest.fetch_add(1, Ordering::Relaxed) + 1;
        let term = self.shop.query.trim().to_string();
        self.shop.problem = None;
        self.shop.loading = term.chars().count() > 1;
        if !self.shop.loading {
            self.shop.products.clear();
            self.shop.focus = Focus::Field;
            return;
        }
        let latest = self.shop.latest.clone();
        self.background(move |storage, tx| {
            std::thread::sleep(PAUSE);
            if latest.load(Ordering::Relaxed) != epoch {
                return;
            }
            let found = plain(shop::search(&term));
            let products = found.as_ref().map(|found| found.products.clone()).unwrap_or_default();
            _ = tx.send_blocking(Msg::Shop(ShopMsg::Found(epoch, found)));
            shop::covers(&storage, &products, |id, path| {
                _ = tx.send_blocking(Msg::Shop(ShopMsg::Cover(id.into(), path)));
            });
        });
    }

    pub fn shop_answered(&mut self, message: ShopMsg) {
        match message {
            ShopMsg::Found(epoch, result) => {
                if self.shop.latest.load(Ordering::Relaxed) == epoch {
                    self.show_products(result);
                }
            }
            ShopMsg::Cover(id, path) => {
                if let Some(product) = self.shop.product_mut(&id) {
                    product.art.cover = Some(path);
                }
            }
            ShopMsg::Hero(id, path) => {
                if let Some(product) = self.shop.product_mut(&id) {
                    product.art.hero = Some(path);
                }
            }
            ShopMsg::Described(id, details) => {
                if let Some(product) = self.shop.product_mut(&id) {
                    product.describe(details);
                }
            }
        }
    }

    fn show_products(&mut self, result: Result<Found, String>) {
        self.shop.loading = false;
        self.shop.focus = Focus::Field;
        match result {
            Ok(found) => {
                self.shop.products = found.products;
                if let Some(warning) = found.warning {
                    self.notify_user(t!("Uma loja não respondeu. {warning}", warning));
                }
            }
            Err(problem) => {
                self.shop.products.clear();
                self.shop.problem = Some(problem);
            }
        }
        // O jogo aberto pode não estar na lista nova.
        let shop = &self.shop;
        self.panels.retain(|panel| !matches!(panel, Panel::Product { id, .. } if shop.product(id).is_none()));
        if !self.shop.typing {
            self.shop.leave_field();
        }
    }

    pub fn open_product(&mut self, index: usize) {
        let Some(product) = self.shop.products.get(index).cloned() else { return };
        self.shop.focus = Focus::Card(index);
        self.panels.push(Panel::Product { id: product.id.clone(), selected: 0 });
        self.background(move |storage, tx| {
            let send = |message| _ = tx.send_blocking(Msg::Shop(message));
            if product.art.hero.is_none()
                && let Some(path) = shop::hero(&storage, &product)
            {
                send(ShopMsg::Hero(product.id.clone(), path));
            }
            if let Some(details) = product.appid.and_then(|appid| steam::store::details(appid).ok().flatten()) {
                send(ShopMsg::Described(product.id, details));
            }
        });
    }

    /// A oferta marcada na página do jogo.
    pub fn chosen_offer(&self) -> Option<&Offer> {
        let Some(Panel::Product { id, selected }) = self.panels.last() else { return None };
        self.shop.product(id)?.offers.get(*selected)
    }

    /// A compra abre aqui dentro, e não no programa da loja.
    pub fn buys_inside(&self) -> bool {
        self.uses_web() && self.settings.buy_inside
    }

    /// Leva para a página da loja, onde fica o pagamento, pelo caminho escolhido nas configurações.
    pub fn open_offer(&mut self, window: &Window) {
        self.open_offer_at(self.buys_inside(), window);
    }

    /// Pelo caminho que não é o escolhido. Sem páginas da web, só existe um.
    pub fn open_offer_otherwise(&mut self, window: &Window) {
        if self.uses_web() {
            self.open_offer_at(!self.buys_inside(), window);
        }
    }

    fn open_offer_at(&mut self, inside: bool, window: &Window) {
        let Some(offer) = self.chosen_offer().cloned() else { return };
        if inside { self.open_shop_page(offer, window) } else { self.open_offer_outside(&offer) }
    }

    pub fn open_offer_outside(&mut self, offer: &Offer) {
        let store = offer.source.label();
        let text = if offer.has_app() {
            t!("Abrindo a página na {store}", store)
        } else {
            t!("Abrindo a página na {store}, no navegador", store)
        };
        match plain(offer.open()) {
            Ok(()) => self.notify_user(text),
            Err(problem) => self.notify_user(t!("A página não abriu: {problem}", problem)),
        }
    }

    /// O jogo já está na biblioteca, vindo desta loja.
    pub fn owns(&self, product: &Product, source: Source) -> bool {
        self.library.games.iter().any(|game| {
            game.source == source
                && match source {
                    Source::Steam => product.appid.is_some() && game.appid() == product.appid,
                    _ => fold(&game.title) == fold(&product.title),
                }
        })
    }

    pub fn in_shop(&self) -> bool {
        self.tab == Tab::Shop
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anda_pelos_resultados() {
        let go = |from, action| moved(from, action, 5);
        assert_eq!(go(Focus::Field, Action::Down), Focus::Card(0));
        assert_eq!(moved(Focus::Field, Action::Down, 0), Focus::Field);
        assert_eq!(go(Focus::Card(1), Action::Up), Focus::Field);
        assert_eq!(go(Focus::Card(2), Action::Down), Focus::Card(4), "a última linha é mais curta");
        assert_eq!(go(Focus::Card(4), Action::Down), Focus::Card(4));
        assert_eq!(go(Focus::Card(4), Action::Right), Focus::Card(4));
        assert_eq!(go(Focus::Card(3), Action::Left), Focus::Card(3), "não pula de linha");
    }
}
