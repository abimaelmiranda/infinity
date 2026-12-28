pub mod client;
pub mod legendary;
pub mod local;
pub mod online;

use crate::{
    http::escape,
    model::{Game, Launch, Source},
};

/// O launcher da Epic identifica um jogo por namespace, item do catálogo e app.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    pub namespace: String,
    pub item: String,
    pub app: String,
}

pub fn game(identity: &Identity, title: String) -> Game {
    let target = [&identity.namespace, &identity.item, &identity.app].map(|part| escape(part)).join("%3A");
    let link = |action: &str| format!("com.epicgames.launcher://apps/{target}?action={action}&silent=true");
    let launch = Launch::Store { run: link("launch"), install: link("install") };
    Game::new(format!("epic:{}", identity.app), Source::Epic, title, launch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_nao_deixa_escapar_caracteres() {
        let identity = Identity { namespace: "ns".into(), item: "it".into(), app: "a&b c".into() };
        let Launch::Store { run, .. } = game(&identity, String::new()).launch else { panic!() };
        assert_eq!(run, "com.epicgames.launcher://apps/ns%3Ait%3Aa%26b%20c?action=launch&silent=true");
    }
}
