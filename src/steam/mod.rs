pub mod achievements;
pub mod catalog;
pub mod client;
pub mod downloads;
pub mod home;
pub mod local;
pub mod online;
mod renewal;
pub mod store;
pub mod vdf;

use crate::model::{Game, Launch, Source};

pub(crate) fn id(appid: u32) -> String {
    format!("steam:{appid}")
}

pub fn game(appid: u32, title: String) -> Game {
    let launch =
        Launch::Store { run: format!("steam://rungameid/{appid}"), install: format!("steam://install/{appid}") };
    Game::new(id(appid), Source::Steam, title, launch)
}
