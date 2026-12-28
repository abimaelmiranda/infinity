//! Menu das páginas da web: a que está aberta, as prontas e um endereço escrito.
use crate::ui::{
    Launcher,
    panels::{
        Panel,
        commands::{Command, Commands},
        row,
    },
};
use gpui::Window;
use infinity::{
    t,
    web::{self, SITES},
};

impl Launcher {
    pub(super) fn pages_commands(&self) -> Commands {
        let mut list = Vec::new();
        if self.web.is_open() {
            let (title, _) = self.web.name();
            let state = if self.web.is_playing() { t!("tocando") } else { t!("aberta") };
            list.push((Command::ResumePage, row(t!("Voltar para {title}", title), state)));
            list.push((Command::ClosePage, row(t!("Fechar a página"), t!("para o som e libera a memória"))));
        }
        let sites = SITES.iter().enumerate();
        list.extend(sites.map(|(index, (name, url))| (Command::Site(index), row(*name, web::host(url)))));
        list.push((Command::Address, row(t!("Escrever um endereço"), t!("ou uma busca"))));
        list
    }

    pub(super) fn open_address(&mut self, text: &str, window: &Window) {
        if text.trim().is_empty() {
            return self.notify_user(t!("Escreva um endereço ou o que quer buscar"));
        }
        self.panels.retain(|panel| !matches!(panel, Panel::Address { .. }));
        self.open_site(web::address(text), window);
    }
}
