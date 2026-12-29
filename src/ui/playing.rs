//! Abrir um jogo e acompanhar até ele fechar.
use crate::ui::{Launcher, Msg};
use gpui::{Bounds, Context, Pixels, Window};
use infinity::{
    anticheat, launch,
    model::{Game, Source, now},
    t,
};
use std::{cell::Cell, time::Instant};

pub struct Running {
    pub epoch: u64,
    pub id: String,
    /// Tela de lançamento fechada; o jogo segue sendo acompanhado.
    pub dismissed: bool,
    pub title: String,
    pub started: bool,
    /// Quando abriu, em segundos Unix.
    pub since: u64,
    pub pids: Vec<u32>,
    /// Pode parar com o painel aberto sem a pessoa pedir: não veio de uma loja nem tem anti-cheat.
    pub pausable: bool,
    /// Quando a tela de lançamento apareceu e de onde a capa saiu.
    pub shown: Instant,
    pub from: Option<Bounds<Pixels>>,
    /// Último pedido de fechar feito pelo painel.
    pub asked_to_close: Option<Instant>,
}

impl Launcher {
    /// O que o botão principal faz com este jogo.
    pub fn play_label(&self, game: &Game) -> &'static str {
        match (game.installed, self.transfers.installing(&game.id)) {
            (true, false) => t!("Jogar"),
            (true, true) => t!("Ver atualização"),
            (false, true) => t!("Ver instalação"),
            (false, false) if game.source == Source::Manual => t!("Fora do disco"),
            (false, false) => t!("Instalar"),
        }
    }

    pub fn play_selected(&mut self) {
        let Some(game) = self.focused().cloned() else { return };
        if let Some(running) = self.running.as_ref().filter(|running| running.started) {
            let text = t!("{title} ainda está aberto", title = running.title);
            return self.notify_user(text);
        }
        if self.transfers.removing(&game.id) {
            return self.notify_user(t!("{title} está sendo desinstalado", title = game.title));
        }
        if !game.installed && game.source == Source::Manual {
            return self.notify_user(t!("O arquivo de {title} não está mais na pasta do console", title = game.title));
        }
        // Um jogo sendo atualizado também só abre depois.
        if !game.installed || self.transfers.installing(&game.id) {
            return self.open_install(game.id);
        }
        self.epoch += 1;
        let epoch = self.epoch;
        self.running = Some(Running {
            epoch,
            id: game.id.clone(),
            dismissed: false,
            title: game.title.clone(),
            started: false,
            since: now(),
            pids: Vec::new(),
            pausable: false,
            shown: Instant::now(),
            from: self.motion.spot.get(),
            asked_to_close: None,
        });
        let (stores, emulators) = (self.stores.clone(), self.emulators_root());
        self.background(move |storage, tx| {
            let checked = Cell::new(game.source != Source::Manual);
            let result = launch::play(&game, &stores, &emulators, &storage.root, |event| {
                let opened = matches!(event, launch::Event::Running(_));
                _ = tx.send_blocking(Msg::Play(epoch, game.id.clone(), event));
                // Depois de abrir, porque olha os arquivos do jogo no disco.
                if opened && !checked.replace(true) && anticheat::find(&game).is_none() {
                    _ = tx.send_blocking(Msg::Pausable(epoch));
                }
            });
            if let Err(error) = result {
                _ = tx.send_blocking(Msg::PlayFailed(epoch, format!("{error:#}")));
            }
        });
    }

    pub fn play_event(
        &mut self,
        epoch: u64,
        id: String,
        event: launch::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.running.as_mut().filter(|running| running.epoch == epoch);
        match event {
            launch::Event::Running(pids) => {
                if let Some(running) = current {
                    if !running.started {
                        running.since = now();
                    }
                    running.started = true;
                    running.pids = pids.clone();
                    self.monitor_game(epoch, &pids);
                }
                if let Some(game) = self.library.get_mut(&id) {
                    game.last_played = now();
                }
            }
            launch::Event::Ended(seconds) => {
                if current.is_some() {
                    self.running = None;
                    self.close_overlay(cx);
                    self.stop_monitor(cx);
                    window.activate_window();
                }
                self.keep_save_after(&id);
                if let Some(game) = self.library.get_mut(&id) {
                    game.playtime_secs += seconds;
                    game.last_played = now();
                }
                self.reorder(None);
                // O que saiu nesta partida já aparece.
                if self.achievements.game == id {
                    self.load_achievements(&id);
                }
            }
            launch::Event::Untracked => {
                if current.is_some() {
                    self.running = None;
                }
                // Não dá para saber quando ele fecha: guarda agora o save da última vez.
                self.keep_save_after(&id);
            }
        }
        self.dirty = true;
    }
}
