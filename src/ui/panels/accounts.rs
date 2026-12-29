//! Login na Steam, na Epic e no RetroAchievements.
use crate::ui::{Launcher, Msg, panels::Panel, plain};
use infinity::{epic, model::Source, retro, steam, system, t};
use std::sync::{Arc, atomic::Ordering};

impl Launcher {
    pub fn start_steam_login(&mut self) {
        self.login_cancel.store(true, Ordering::Relaxed);
        self.login_cancel = Arc::default();
        self.epoch += 1;
        let (epoch, cancel) = (self.epoch, self.login_cancel.clone());
        self.background(move |storage, tx| {
            let attempt = || -> anyhow::Result<Option<String>> {
                let mut login = steam::online::begin_login()?;
                _ = tx.send_blocking(Msg::SteamCode(epoch, login.challenge_url.clone()));
                loop {
                    std::thread::sleep(login.interval);
                    if cancel.load(Ordering::Relaxed) {
                        return Ok(None);
                    }
                    match login.poll()? {
                        steam::online::Poll::Waiting => {}
                        steam::online::Poll::NewCode => {
                            _ = tx.send_blocking(Msg::SteamCode(epoch, login.challenge_url.clone()));
                        }
                        steam::online::Poll::Done(session) => {
                            if cancel.load(Ordering::Relaxed) {
                                return Ok(None);
                            }
                            steam::online::save(&storage, &session)?;
                            return Ok(Some(session.account));
                        }
                    }
                }
            };
            if let Some(result) = plain(attempt()).transpose() {
                _ = tx.send_blocking(Msg::SteamLogin(epoch, result));
            }
        });
    }

    pub fn steam_code(&mut self, epoch: u64, url: &str) {
        if let Some(Panel::Steam { epoch: current, code, error }) = self.panels.last_mut() {
            if *current != epoch {
                return;
            }
            match qrcode::QrCode::new(url) {
                Ok(qr) => {
                    let dark = |color: &qrcode::Color| *color == qrcode::Color::Dark;
                    *code = Some(qr.to_colors().chunks(qr.width()).map(|row| row.iter().map(dark).collect()).collect());
                }
                Err(problem) => *error = Some(problem.to_string()),
            }
        }
    }

    pub fn steam_logged(&mut self, epoch: u64, result: Result<String, String>) {
        match result {
            Ok(name) => {
                self.panels.retain(|panel| !matches!(panel, Panel::Steam { .. } | Panel::Menu { .. }));
                self.notify_user(t!("Steam conectada: {name}. Carregando a biblioteca…", name));
                self.sync(Source::Steam);
            }
            Err(problem) => {
                if let Some(Panel::Steam { epoch: current, error, .. }) = self.panels.last_mut()
                    && *current == epoch
                {
                    *error = Some(problem);
                }
            }
        }
    }

    /// `page` é o texto da página que a Epic mostra no fim do login, ou só o código.
    pub fn start_epic_login(&mut self, page: String) {
        self.background(move |storage, tx| {
            let session = epic::online::extract_code(&page).and_then(|code| epic::online::login(&storage, &code));
            _ = tx.send_blocking(Msg::EpicLogin(plain(session.map(|session| session.name))));
        });
    }

    pub fn open_epic_page(&mut self) {
        self.report(system::open(epic::online::login_url(), "", None));
    }

    pub fn epic_logged(&mut self, result: Result<String, String>) {
        match result {
            Ok(name) => {
                self.panels.retain(|panel| !matches!(panel, Panel::Epic { .. } | Panel::Menu { .. }));
                self.notify_user(t!("Epic conectada: {name}. Carregando a biblioteca…", name));
                self.sync(Source::Epic);
            }
            Err(problem) => {
                if let Some(Panel::Epic { busy, error }) = self.panels.last_mut() {
                    *busy = false;
                    *error = Some(problem);
                } else {
                    self.notify_user(t!("A Epic não conectou: {problem}", problem));
                }
            }
        }
    }

    pub fn open_retro(&mut self) {
        self.panels.push(Panel::Retro { user: None, value: String::new(), busy: false, error: None });
    }

    pub fn confirm_retro(&mut self) {
        let Some(Panel::Retro { user, value, busy, error }) = self.panels.last_mut() else { return };
        let text = value.trim().to_string();
        match user {
            _ if *busy => {}
            None if text.is_empty() => self.notify_user(t!("Escreva o seu nome de usuário no RetroAchievements")),
            None => {
                *user = Some(text);
                value.clear();
            }
            Some(_) if text.is_empty() => self.report(system::open(retro::KEY_PAGE, "", None)),
            Some(user) => {
                (*busy, *error) = (true, None);
                let user = user.clone();
                self.background(move |storage, tx| {
                    _ = tx.send_blocking(Msg::RetroLogin(plain(retro::connect(&storage, &user, &text))));
                });
            }
        }
    }

    pub fn retro_logged(&mut self, result: Result<String, String>) {
        let result = result.map(|name| {
            self.panels.retain(|panel| !matches!(panel, Panel::Retro { .. }));
            self.notify_user(t!("RetroAchievements conectado: {name}. Entre com a mesma conta no emulador", name));
        });
        if let (Err(problem), Some(Panel::Retro { busy, error, .. })) = (result, self.panels.last_mut()) {
            (*busy, *error) = (false, Some(problem));
        }
    }
}
