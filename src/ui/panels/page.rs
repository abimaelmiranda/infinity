//! Tela de detalhes de um jogo.
use crate::ui::{
    Launcher, Msg,
    panels::{
        Panel,
        commands::{Command, Commands},
        row,
    },
    view::page::SCROLL,
};
use gpui::{Window, point, px};
use infinity::{files, t};

impl Launcher {
    pub fn open_page(&mut self, id: String) {
        self.panels.clear();
        self.motion.page.set_offset(point(px(0.), px(0.)));
        let page = id.clone();
        self.panels.push(Panel::Page { id, selected: 0, size: None });
        self.measure_page();
        self.load_achievements(&page);
    }

    pub fn page_commands(&self, id: &str) -> Commands {
        let Some(game) = self.library.get(id) else { return Vec::new() };
        let mut list = vec![(Command::Play, row(self.play_label(game), "")), (Command::Options, row(t!("Opções"), ""))];
        list.extend(self.achievements_label(id).map(|label| (Command::Achievements, row(label, ""))));
        list
    }

    /// Soma os arquivos do jogo aberto; em pastas grandes isso demora um pouco.
    pub fn measure_page(&mut self) {
        let Some(game) = self.panels.page().and_then(|id| self.library.get(id)) else { return };
        let Some(folder) = game.install_dir.clone().filter(|_| game.installed) else {
            let id = game.id.clone();
            return self.page_measured(&id, None);
        };
        let id = game.id.clone();
        self.background(move |_, tx| {
            _ = tx.send_blocking(Msg::Measured(id, files::folder_size(&folder)));
        });
    }

    pub fn page_measured(&mut self, measured: &str, bytes: Option<u64>) {
        for panel in self.panels.iter_mut() {
            if let Panel::Page { id, size, .. } = panel
                && id == measured
            {
                *size = bytes;
            }
        }
    }

    pub fn scroll_page(&mut self, down: bool, window: &Window) {
        let step = self.style(window).px(SCROLL);
        let (offset, end) = (self.motion.page.offset(), self.motion.page.max_offset().y);
        let y = if down { offset.y - step } else { offset.y + step };
        self.motion.page.set_offset(point(offset.x, y.clamp(-end, px(0.))));
    }
}
