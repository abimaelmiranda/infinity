//! Um login só para o app e para as páginas das lojas, quando a compra é aqui dentro.
//!
//! Na Epic, o login do app acontece no mesmo perfil das páginas, que já ficam na conta. Na Steam, ele continua pelo QR
//! code, que vale por meses, e a página recebe um acesso de um dia; o login do site não serviria para sincronizar.
use super::{Purpose, WebMsg};
use crate::ui::{Launcher, Msg};
use gpui::Window;
use infinity::{
    epic,
    model::Source,
    shop::Offer,
    steam,
    system::{
        browser::{Browser, Cookie, Event, Visit},
        desktop,
    },
};

impl Launcher {
    /// A página do jogo na loja, na conta conectada.
    pub fn open_shop_page(&mut self, offer: Offer, window: &Window) {
        if offer.source != Source::Steam || !steam::online::connected(&self.storage) {
            return self.show_shop_page(offer, Vec::new(), window);
        }
        self.epoch += 1;
        let epoch = self.epoch;
        self.background(move |storage, tx| {
            // Sem a sessão, a página abre do mesmo jeito e pede o login.
            let cookies = steam::online::shop_cookies(&storage).unwrap_or_default();
            _ = tx.send_blocking(Msg::Web(WebMsg::Shop(epoch, offer, cookies)));
        });
    }

    pub(super) fn show_shop_page(&mut self, offer: Offer, cookies: Vec<Cookie>, window: &Window) {
        let visit = Visit { url: offer.web.clone(), cookies, ..Visit::default() };
        self.open_visit(visit, Purpose::Shop(offer), window);
    }

    pub fn open_epic_login(&mut self, window: &Window) {
        let visit = Visit {
            url: epic::online::login_url(),
            // Quem compra pelo programa da loja não precisa da sessão do site: só o cofre guarda o login.
            private: !self.buys_inside(),
            awaited: Some(epic::online::LOGIN_END),
            ..Visit::default()
        };
        self.open_visit(visit, Purpose::Login, window);
    }

    /// Desconectar a conta também sai dela nas páginas; senão, o próximo login voltaria para a mesma.
    pub fn leave_shop_account(&mut self, source: Source, window: &Window) {
        let forget: &[&str] = match source {
            Source::Steam => &["steampowered.com", "steamcommunity.com"],
            Source::Epic => &["epicgames.com"],
            Source::Manual => return,
        };
        let folder = self.storage.web_dir();
        let Some(handle) = desktop::handle(window).filter(|_| folder.exists()) else { return };
        let tx = self.tx.clone();
        let cleaner = Browser::open(handle, &folder, Visit { forget, ..Visit::default() }, move |event| {
            let done = matches!(event, Event::Forgotten);
            if done || matches!(event, Event::Failed(_)) {
                _ = tx.send_blocking(Msg::Web(WebMsg::Forgotten(done)));
            }
        });
        self.web.cleaner = cleaner.ok();
    }
}
