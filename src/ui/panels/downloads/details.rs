//! Progresso e ações de uma transferência específica.
use super::item_status;
use crate::ui::{
    Launcher,
    panels::{
        commands::{Command, Commands},
        row,
    },
    view::text::{about, bytes},
};
use infinity::{
    download_center::{Action, Item, Request, Status},
    system, t,
};
use std::time::Duration;

impl Launcher {
    pub fn download_fraction(&self, gid: &str) -> Option<f32> {
        self.downloads.snapshot.items.iter().find(|item| item.gid == gid).map(Item::fraction)
    }

    pub fn download_item_text(&self, gid: &str) -> (String, String) {
        let Some(item) = self.downloads.snapshot.items.iter().find(|item| item.gid == gid) else {
            return (t!("Downloads").into(), t!("Este download não está mais na fila").into());
        };
        let mut details = vec![item_status(item)];
        if item.total > 0 {
            details.push(t!("{done} de {total}", done = bytes(item.done), total = bytes(item.total)));
        }
        if item.download_speed > 0 && item.total > item.done {
            details.push(t!(
                "Faltam {time}",
                time = about(Duration::from_secs((item.total - item.done) / item.download_speed))
            ));
        }
        if item.torrent && matches!(item.status, Status::Active | Status::Seeding) {
            details.push(t!("{peers} conexões · {seeders} seeds", peers = item.peers, seeders = item.seeders));
            if item.upload_speed > 0 {
                details.push(format!("↑ {}/s", bytes(item.upload_speed)));
            }
        }
        if item.status == Status::Error && !item.error_code.is_empty() {
            details.push(t!("Código {code}", code = item.error_code));
        }
        (item.name.clone(), details.join(" · "))
    }

    pub(in crate::ui::panels) fn download_item_commands(&self, gid: &str) -> Commands {
        let Some(item) = self.downloads.snapshot.items.iter().find(|item| item.gid == gid) else { return Vec::new() };
        let mut rows = Vec::new();
        match item.status {
            Status::Active | Status::Seeding | Status::Waiting => {
                rows.push((Command::DownloadAct(Action::Pause), row(t!("Pausar"), "")))
            }
            Status::Paused => rows.push((Command::DownloadAct(Action::Resume), row(t!("Retomar"), ""))),
            Status::Error => rows.push((Command::DownloadAct(Action::Retry), row(t!("Tentar novamente"), ""))),
            Status::Complete => {}
        }
        if !item.folder.as_os_str().is_empty() {
            rows.push((Command::DownloadFolder, row(t!("Abrir pasta"), "")));
        }
        rows.push((Command::DownloadAct(Action::Remove), row(t!("Remover da lista"), t!("mantém os arquivos"))));
        rows
    }

    pub(in crate::ui::panels) fn download_action(&mut self, action: Action, gid: String) {
        if matches!(action, Action::Remove | Action::Retry) {
            self.panels.pop();
        }
        self.request_download(Request::Act(action, gid));
    }

    pub(in crate::ui::panels) fn download_open_folder(&mut self, gid: &str) {
        if let Some(item) = self.downloads.snapshot.items.iter().find(|item| item.gid == gid) {
            let folder = item.folder.clone();
            self.report(system::open(folder, "", None));
        }
    }
}
