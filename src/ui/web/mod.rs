//! A página da web aberta no app: abrir, usar com o controle, deixar tocando e fechar.
mod control;
mod purpose;
mod session;

pub use purpose::outside;

use crate::ui::{Launcher, Msg, keyboard::Keyboard, panels::Panel, plain};
use gpui::{Context, Window};
use infinity::{
    gamepad::Action,
    shop::Offer,
    sound::Cue,
    system::{
        browser::{self, Browser, Cookie, Event, Visit},
        desktop, input,
    },
    t,
    web::{self, Mode, Pointer},
};
use purpose::Purpose;
use std::time::{Duration, Instant};

/// Alturas em unidades de 1080p: o título, e embaixo as dicas, com ou sem o teclado virtual.
pub const TOP: f32 = 72.;
const BOTTOM: f32 = 88.;
const BOTTOM_TYPING: f32 = 556.;
/// O mesmo toque que fechou a página ainda chega pela outra leitura do controle.
const ECHO: Duration = Duration::from_millis(400);

/// O que a página conta e o que o controle faz nela.
pub enum WebMsg {
    Page(u64, Event),
    Pad(u64, Action),
    /// A sessão que a página da loja vai usar ficou pronta.
    Shop(u64, Offer, Vec<Cookie>),
    /// Se os cookies de uma conta desconectada saíram.
    Forgotten(bool),
}

#[derive(Default)]
pub struct Web {
    open: Option<Open>,
    left: Option<Instant>,
    /// Apaga os cookies de uma conta desconectada; não aparece.
    cleaner: Option<Browser>,
}

struct Open {
    /// Diferencia esta página de uma fechada logo antes.
    epoch: u64,
    browser: Browser,
    pointer: Pointer,
    title: String,
    address: String,
    ready: bool,
    purpose: Purpose,
}

impl Web {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn is_ready(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.ready)
    }

    pub fn is_login(&self) -> bool {
        self.open.as_ref().is_some_and(|open| matches!(open.purpose, Purpose::Login))
    }

    /// O mesmo caminho fora do app, quando existe um.
    pub fn way_out(&self) -> Option<&'static str> {
        self.open.as_ref()?.purpose.way_out()
    }

    /// Nome da página e o site em que ela está.
    pub fn name(&self) -> (&str, &str) {
        let Some(open) = &self.open else { return ("", "") };
        let host = web::host(&open.address);
        (if open.title.is_empty() { host } else { &open.title }, host)
    }

    pub fn is_playing(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.browser.is_playing())
    }

    /// Esta ação da leitura comum do controle já foi atendida por aqui.
    pub fn is_echo(&self) -> bool {
        self.open.as_ref().is_some_and(|open| open.pointer.is_reading())
            || self.left.is_some_and(|left| left.elapsed() < ECHO)
    }
}

impl Launcher {
    /// A pessoa quer as páginas no app, e este sistema sabe mostrá-las.
    pub fn uses_web(&self) -> bool {
        self.settings.web && browser::SUPPORTED
    }

    pub fn open_site(&mut self, url: String, window: &Window) {
        self.open_visit(Visit { url, reads_pad: true, ..Visit::default() }, Purpose::Site, window);
    }

    fn open_visit(&mut self, visit: Visit, purpose: Purpose, window: &Window) {
        self.close_web();
        let Some(handle) = desktop::handle(window) else { return };
        self.epoch += 1;
        let epoch = self.epoch;
        let (events, buttons) = (self.tx.clone(), self.tx.clone());
        let address = visit.url.clone();
        let opened = Browser::open(handle, &self.storage.web_dir(), visit, move |event| {
            _ = events.send_blocking(Msg::Web(WebMsg::Page(epoch, event)));
        });
        match plain(opened) {
            Ok(browser) => {
                let pointer = Pointer::start(handle, move |action| {
                    _ = buttons.send_blocking(Msg::Web(WebMsg::Pad(epoch, action)));
                });
                let title = String::new();
                self.web.open = Some(Open { epoch, browser, pointer, title, address, ready: false, purpose });
                self.panels.push(Panel::Web);
                if self.pad.is_some() {
                    input::center_cursor(handle);
                }
            }
            Err(problem) => self.notify_user(t!("A página não abriu: {problem}", problem)),
        }
    }

    /// Fecha a página e solta a memória dela.
    pub fn close_web(&mut self) {
        self.panels.retain(|panel| !matches!(panel, Panel::Web));
        self.web.open = None;
    }

    pub fn resume_web(&mut self) {
        if self.web.is_open() {
            self.panels.retain(|panel| !matches!(panel, Panel::Web));
            self.panels.push(Panel::Web);
        }
    }

    /// Sai da página. Se ela está tocando, continua no fundo.
    pub fn leave_web(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.web.left = Some(Instant::now());
        self.keyboard = None;
        let purpose = self.web.open.as_ref().map(|open| &open.purpose);
        if let Some(Purpose::Shop(offer)) = purpose {
            // O que foi comprado já aparece na biblioteca.
            let source = offer.source;
            self.close_web();
            self.sync(source);
        } else if self.web.is_playing() && !self.web.is_login() {
            self.panels.retain(|panel| !matches!(panel, Panel::Web));
            self.notify_user(t!("A página continua tocando. Para fechar: Menu > Páginas da web"));
        } else {
            self.close_web();
        }
        // O foco estava dentro da página, que é de outro processo.
        if let Some(handle) = desktop::handle(window) {
            desktop::take_focus(handle);
        }
        self.focus.focus(window, cx);
    }

    pub fn web_answered(&mut self, message: WebMsg, window: &mut Window, cx: &mut Context<Self>) {
        let current = |epoch| self.web.open.as_ref().is_some_and(|open| open.epoch == epoch);
        match message {
            WebMsg::Page(epoch, event) if current(epoch) => self.web_event(event, window, cx),
            WebMsg::Pad(epoch, action) if current(epoch) && self.on_web() => {
                self.pad.get_or_insert(infinity::gamepad::Model::Xbox);
                let before = self.snapshot();
                self.panel_or_keyboard(action, window, cx);
                if self.keyboard.is_some() {
                    self.react(before, action == Action::Confirm);
                }
            }
            WebMsg::Shop(epoch, offer, cookies) if epoch == self.epoch => self.show_shop_page(offer, cookies, window),
            WebMsg::Forgotten(done) => {
                self.web.cleaner = None;
                if !done {
                    self.notify_user(t!("A página da loja ficou conectada. Use Configurações > Páginas da web > Apagar dados das páginas"));
                }
            }
            _ => {}
        }
    }

    fn web_event(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.on_web();
        let Some(open) = &mut self.web.open else { return };
        match event {
            Event::Ready => {
                open.ready = true;
                if shown {
                    open.browser.focus();
                }
            }
            Event::Title(title) => open.title = title,
            Event::Address(address) => open.address = address,
            Event::Field if shown && self.pad.is_some() && self.keyboard.is_none() => self.open_keyboard(),
            Event::Field => {}
            Event::Leave if shown => {
                self.pad = None;
                if self.keyboard.take().is_none() && !open.browser.close_popup() {
                    self.leave_web(window, cx);
                    self.cue(Cue::Back);
                }
            }
            Event::Leave => {}
            Event::Fullscreen => window.toggle_fullscreen(),
            Event::Text(page) => {
                self.leave_web(window, cx);
                self.notify_user(t!("Entrando na Epic…"));
                self.start_epic_login(page);
            }
            // O campo que estava sendo escrito ficou na outra página.
            Event::Popup => self.keyboard = None,
            Event::Forgotten => {}
            Event::Failed(problem) => {
                self.close_web();
                self.notify_user(t!("A página fechou: {problem}", problem));
            }
        }
    }

    /// Continua fora do app: a oferta no programa da loja, ou o login da Epic copiando a página.
    pub fn go_outside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let offer = match self.web.open.as_ref().map(|open| &open.purpose) {
            Some(Purpose::Shop(offer)) => Some(offer.clone()),
            Some(Purpose::Login) => None,
            Some(Purpose::Site) | None => return,
        };
        self.leave_web(window, cx);
        match offer {
            Some(offer) => self.open_offer_outside(&offer),
            None => {
                self.panels.push(Panel::Epic { busy: false, error: None });
                self.open_epic_page();
            }
        }
    }

    /// Escreve na página o que saiu do teclado virtual, sem guardar nada: pode ser uma senha.
    pub fn write_on_page(&self, write: impl FnOnce()) {
        if let Some(open) = &self.web.open {
            // Um clique nas teclas tira o foco do campo.
            open.browser.focus();
            write();
        }
    }

    pub fn on_web(&self) -> bool {
        matches!(self.panels.last(), Some(Panel::Web))
    }

    /// Acompanha o desenho: a página aparece só quando nada nosso está por cima dela.
    pub fn place_web(&mut self, factor: f32, window: &Window) {
        let covered = self.running.as_ref().is_some_and(|running| !running.dismissed);
        let shown = self.on_web() && !covered;
        let typing = self.keyboard.is_some_and(|_: Keyboard| shown);
        let Some(open) = &self.web.open else { return };
        open.pointer.set(match (shown, typing) {
            (false, _) => Mode::Idle,
            (true, false) => Mode::Page,
            (true, true) => Mode::Typing,
        });
        open.browser.show(shown);
        if !shown {
            return;
        }
        let (size, scale) = (window.viewport_size(), window.scale_factor());
        let pixels = |units: f32| (units * factor * scale).round() as i32;
        let (width, height) = ((f32::from(size.width) * scale) as i32, (f32::from(size.height) * scale) as i32);
        let bottom = height - pixels(if typing { BOTTOM_TYPING } else { BOTTOM });
        if open.browser.place([0, pixels(TOP), width, bottom.max(pixels(TOP) + 1)]) && typing {
            open.browser.reveal_field();
        }
        // O cursor é o ponteiro do controle aqui.
        self.hide_cursor = false;
    }
}
