//! O painel de downloads reúne arquivos e instalações das lojas; as ações avançadas aparecem só ao abrir um item.
mod details;
use crate::ui::{
    Launcher, Msg,
    panels::{
        Panel,
        commands::{Command, Commands},
        explorer::Purpose,
        row, switch,
    },
    view::text::bytes,
};
use infinity::{
    download_center::{self, Action, Input, Item, Request, Snapshot, Status},
    emulators, recomps, t,
};
use std::{path::PathBuf, sync::mpsc::Sender};

#[derive(Default)]
pub struct Center {
    send: Option<Sender<Request>>,
    pub snapshot: Snapshot,
    pending: Option<Input>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Preference {
    Concurrent,
    DownloadLimit,
    UploadLimit,
    Seed,
}

impl Launcher {
    pub fn ensure_downloads(&mut self) {
        if self.downloads.send.is_none() {
            let tx = self.tx.clone();
            self.downloads.send = Some(download_center::start(self.storage.clone(), move |snapshot| {
                _ = tx.send_blocking(Msg::DownloadCenter(snapshot));
            }));
        }
    }

    pub(super) fn open_downloads(&mut self) {
        self.ensure_downloads();
        if !matches!(self.panels.last(), Some(Panel::Downloads { .. })) {
            self.panels.push(Panel::Downloads { selected: 0 });
        }
        self.open_pending_download();
    }

    pub fn dropped_torrent(&mut self, path: PathBuf) {
        self.downloads.pending = Some(Input::Torrent(path));
        self.open_downloads();
    }

    fn open_pending_download(&mut self) {
        if self.downloads.snapshot.ready
            && matches!(self.panels.last(), Some(Panel::Downloads { .. }))
            && let Some(input) = self.downloads.pending.take()
        {
            self.choose_download_destination(input);
        }
    }

    pub(super) fn request_download(&mut self, request: Request) {
        self.ensure_downloads();
        if self.downloads.send.as_ref().is_none_or(|send| send.send(request).is_err()) {
            self.downloads.send = None;
            self.notify_user(t!("Não foi possível comunicar com o motor de downloads"));
        }
    }

    pub fn download_snapshot(&mut self, snapshot: Snapshot) {
        let keep = if let Some(Panel::Downloads { selected }) = self.panels.last() {
            self.download_commands().get(*selected).and_then(|(command, _)| match command {
                Command::DownloadEntry(index) => self.downloads.snapshot.items.get(*index).map(|item| item.gid.clone()),
                _ => None,
            })
        } else {
            None
        };
        self.downloads.snapshot = snapshot;
        let rows = self.download_commands();
        let selected = keep.and_then(|gid| {
            rows.iter().position(|(command, _)| match command {
                Command::DownloadEntry(index) => {
                    self.downloads.snapshot.items.get(*index).is_some_and(|item| item.gid == gid)
                }
                _ => false,
            })
        });
        if let Some(Panel::Downloads { selected: current }) = self.panels.last_mut() {
            *current = selected.unwrap_or(*current).min(rows.len().saturating_sub(1));
        } else if let Some(panel @ (Panel::DownloadPreferences { .. } | Panel::DownloadItem { .. })) =
            self.panels.last()
        {
            let count = self.rows(panel).len();
            if let Some(selected) = self.panels.last_mut().and_then(Panel::selected_mut) {
                *selected = (*selected).min(count.saturating_sub(1));
            }
        }
        self.open_pending_download();
    }

    fn active_downloads(&self) -> usize {
        self.transfers.ids().len() + self.downloads.snapshot.items.iter().filter(|item| !item.status.terminal()).count()
    }

    pub fn download_badge(&self) -> String {
        let count = self.active_downloads();
        match count {
            0 => String::new(),
            1 => t!("1 download").into(),
            _ => t!("{count} downloads", count),
        }
    }

    pub fn download_summary(&self) -> String {
        let snapshot = &self.downloads.snapshot;
        if snapshot.installing {
            return t!("Baixando o motor de downloads…").into();
        }
        if let Some(problem) = &snapshot.problem {
            return problem.clone();
        }
        if !snapshot.ready && snapshot.available {
            return t!("Preparando o motor de downloads…").into();
        }
        if !snapshot.ready {
            return t!(
                "Ative o motor para baixar arquivos e torrents. As instalações das lojas continuam disponíveis."
            )
            .into();
        }
        let speed: u64 = snapshot.items.iter().map(|item| item.download_speed).sum();
        let badge = self.download_badge();
        if speed > 0 { format!("{badge} · ↓ {}/s", bytes(speed)) } else { badge }
    }

    pub(super) fn download_commands(&self) -> Commands {
        let snapshot = &self.downloads.snapshot;
        let mut list = Vec::new();
        if snapshot.ready {
            list.push((Command::DownloadAdd, row(t!("Adicionar download"), t!("link, magnet ou torrent"))));
            list.push((Command::DownloadPreferences, row(t!("Preferências"), "")));
        } else if snapshot.installing {
            list.push((Command::Info, row(t!("Baixando o motor de downloads…"), "")));
        } else if !snapshot.available && download_center::INSTALLABLE {
            list.push((Command::DownloadInstall, row(t!("Baixar motor aria2"), bytes(download_center::INSTALL_SIZE))));
        } else {
            list.push((
                Command::DownloadRefresh,
                row(
                    t!("Tentar novamente"),
                    if !snapshot.available { t!("Instale o aria2 pela loja de programas do sistema.") } else { "" },
                ),
            ));
        }
        if snapshot.ready && snapshot.problem.is_some() {
            list.push((Command::DownloadRefresh, row(t!("Atualizar lista"), "")));
        }
        let ids = self.transfers.ids();
        list.extend(ids.iter().enumerate().map(|(index, id)| {
            (
                Command::DownloadTransfer(index),
                row(self.transfer_name(id), self.install_status(id).map_or(String::new(), |(label, _)| label)),
            )
        }));
        list.extend(
            snapshot
                .items
                .iter()
                .enumerate()
                .map(|(i, item)| (Command::DownloadEntry(i), row(item.name.clone(), item_status(item)))),
        );
        list
    }

    fn transfer_name(&self, id: &str) -> String {
        if let Some(game) = self.library.get(id) {
            return game.title.clone();
        }
        if let Some(system) = id.strip_prefix("emulador:").and_then(emulators::find) {
            return system.emulator.clone();
        }
        if let Some(recomp) = id.strip_prefix("baixando:").and_then(|id| recomps::in_library(id).next()) {
            return recomp.game.clone();
        }
        match id {
            "tradutor" => t!("Tradutor").into(),
            "ferramenta" => "Legendary".into(),
            _ => t!("Instalação").into(),
        }
    }

    pub(super) fn open_store_transfer(&mut self, index: usize) {
        let Some(id) = self.transfers.ids().into_iter().nth(index) else { return };
        if self.library.get(&id).is_some() {
            self.open_install(id);
        } else if let Some(system) = id.strip_prefix("emulador:").and_then(emulators::find) {
            self.panels.push(Panel::Emulator { system: &system.id, selected: 0 });
        } else if let Some(recomp) = id.strip_prefix("baixando:").and_then(|id| recomps::in_library(id).next()) {
            self.panels.push(Panel::Recomp { recomp, selected: 0 });
        }
    }

    pub(super) fn download_add_commands(&self) -> Commands {
        vec![
            (Command::DownloadLink, row(t!("Link ou magnet"), t!("HTTP, HTTPS ou BitTorrent"))),
            (Command::DownloadTorrent, row(t!("Arquivo torrent"), ".torrent")),
        ]
    }

    pub(super) fn confirm_download_link(&mut self) {
        let Some(Panel::DownloadLink { value }) = self.panels.last() else { return };
        let Some(input) = Input::link(value) else {
            return self.notify_user(t!("Informe um link HTTP, HTTPS ou magnet válido"));
        };
        self.panels.pop();
        self.choose_download_destination(input);
    }

    pub(super) fn choose_download_destination(&mut self, input: Input) {
        if let Some(folder) = self.settings.download_default_folder.clone() {
            if folder.is_absolute() && folder.is_dir() {
                return self.add_download(input, folder);
            }
            self.notify_user(t!("A pasta padrão de download não está disponível. Escolha outro destino."));
        }
        let folder = self
            .settings
            .download_folder
            .clone()
            .unwrap_or_else(|| download_center::default_destination(&self.storage));
        self.change_folder(Purpose::DownloadDestination(input), &folder);
    }

    pub(super) fn open_download_default_folder(&mut self) {
        let folder = self
            .settings
            .download_default_folder
            .clone()
            .or_else(|| self.settings.download_folder.clone())
            .unwrap_or_else(|| download_center::default_destination(&self.storage));
        self.change_folder(Purpose::DownloadDefaultFolder, &folder);
    }

    pub(super) fn choose_download_default_folder(&mut self, folder: Option<PathBuf>) {
        self.settings.download_default_folder = folder;
        self.report(self.storage.save_settings(&self.settings));
        self.panels.pop();
    }

    pub(super) fn add_download(&mut self, input: Input, folder: PathBuf) {
        self.settings.download_folder = Some(folder.clone());
        self.report(self.storage.save_settings(&self.settings));
        self.panels.retain(|panel| {
            !matches!(panel, Panel::DownloadAdd { .. } | Panel::DownloadLink { .. } | Panel::Files { .. })
        });
        self.request_download(Request::Add(input, folder));
    }

    pub(super) fn open_download_item(&mut self, index: usize) {
        if let Some(item) = self.downloads.snapshot.items.get(index) {
            self.panels.push(Panel::DownloadItem { gid: item.gid.clone(), selected: 0 });
        }
    }

    pub(super) fn download_preferences_commands(&self) -> Commands {
        let policy = self.downloads.snapshot.policy;
        let limit = |value: u32| if value == 0 { t!("Sem limite").into() } else { format!("{value} MiB/s") };
        let destination = self
            .settings
            .download_default_folder
            .as_ref()
            .map_or_else(|| t!("Perguntar a cada download").into(), |folder| folder.display().to_string());
        let mut rows = vec![
            (Command::DownloadDefaultFolder, row(t!("Pasta padrão de download"), destination)),
            (
                Command::DownloadPolicy(Preference::Concurrent),
                row(t!("Downloads simultâneos"), policy.concurrent.to_string()),
            ),
            (
                Command::DownloadPolicy(Preference::DownloadLimit),
                row(t!("Limite de download"), limit(policy.download_limit)),
            ),
            (Command::DownloadPolicy(Preference::UploadLimit), row(t!("Limite de upload"), limit(policy.upload_limit))),
            (Command::DownloadPolicy(Preference::Seed), switch(t!("Semear novos torrents até 1:1"), policy.seed)),
        ];
        if self
            .downloads
            .snapshot
            .items
            .iter()
            .any(|item| matches!(item.status, Status::Active | Status::Seeding | Status::Waiting))
        {
            rows.push((Command::DownloadAct(Action::PauseAll), row(t!("Pausar fila de arquivos"), "")));
        }
        if self.downloads.snapshot.items.iter().any(|item| item.status == Status::Paused) {
            rows.push((Command::DownloadAct(Action::ResumeAll), row(t!("Retomar fila de arquivos"), "")));
        }
        rows
    }

    pub(super) fn download_policy(&mut self, preference: Preference) {
        let mut policy = self.downloads.snapshot.policy;
        let next = |value: u32, choices: &[u32]| {
            choices.iter().position(|known| *known == value).map_or(choices[0], |i| choices[(i + 1) % choices.len()])
        };
        match preference {
            Preference::Concurrent => policy.concurrent = next(u32::from(policy.concurrent), &[1, 2, 3, 5, 8]) as u8,
            Preference::DownloadLimit => {
                policy.download_limit = next(policy.download_limit, &[0, 1, 2, 5, 10, 25, 50, 100])
            }
            Preference::UploadLimit => policy.upload_limit = next(policy.upload_limit, &[0, 1, 2, 5, 10, 25]),
            Preference::Seed => policy.seed = !policy.seed,
        }
        self.request_download(Request::Policy(policy));
    }
}

fn item_status(item: &Item) -> String {
    let percent = (item.fraction() * 100.).floor() as u32;
    match item.status {
        Status::Active if item.download_speed > 0 => format!("{percent}% · {}/s", bytes(item.download_speed)),
        Status::Seeding => format!("{} · ↑ {}/s", item.status.label(), bytes(item.upload_speed)),
        Status::Active | Status::Paused => format!("{} · {percent}%", item.status.label()),
        _ => item.status.label().into(),
    }
}
