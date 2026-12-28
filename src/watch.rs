//! Avisa quando algo muda no disco, inclusive o que foi pedido direto na loja.
use crate::{download::Download, model::Source, store::Stores};
use std::{collections::HashMap, time::Duration};

const IDLE_POLL: Duration = Duration::from_secs(3);
const DOWNLOAD_POLL: Duration = Duration::from_secs(1);

pub enum Change {
    /// Downloads que os clientes das lojas estão fazendo, por id do jogo.
    Downloads(HashMap<String, Download>),
    /// Um jogo desta loja foi instalado ou desinstalado fora daqui.
    Installed(Source),
}

/// Bloqueia até `notify` devolver `false`.
pub fn watch(stores: &Stores, notify: impl Fn(Change) -> bool) {
    let installed = || -> Vec<(Source, Vec<String>)> {
        let sorted = |mut ids: Vec<String>| {
            ids.sort();
            ids
        };
        stores.iter().map(|store| (store.source(), sorted(store.installed()))).collect()
    };
    let mut downloads = HashMap::new();
    let mut before = installed();
    loop {
        let current: HashMap<_, _> = stores.iter().flat_map(|store| store.downloads()).collect();
        let after = installed();
        let mut changes = Vec::new();
        if current != downloads {
            changes.push(Change::Downloads(current.clone()));
            downloads = current;
        }
        let changed = before.iter().zip(&after).filter(|(old, new)| old != new);
        changes.extend(changed.map(|(_, (source, _))| Change::Installed(*source)));
        before = after;
        if changes.into_iter().any(|change| !notify(change)) {
            return;
        }
        std::thread::sleep(if downloads.is_empty() { IDLE_POLL } else { DOWNLOAD_POLL });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::Game,
        store::{Catalog, Installation, Notice, Place, Removal, Store, Window},
    };
    use anyhow::Result;
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    /// Começa vazia e, na segunda olhada, tem um jogo instalado e outro baixando.
    #[derive(Default)]
    struct Fake(AtomicUsize);

    impl Store for Fake {
        fn source(&self) -> Source {
            Source::Epic
        }

        fn sync(&self, _: &[Game]) -> Catalog {
            Catalog::default()
        }

        fn installed(&self) -> Vec<String> {
            if self.0.fetch_add(1, Ordering::Relaxed) == 0 { Vec::new() } else { vec!["epic:a".into()] }
        }

        fn downloads(&self) -> HashMap<String, Download> {
            HashMap::from([("epic:b".into(), Download::default())])
        }

        fn launch(&self, _: &Game) -> Result<()> {
            Ok(())
        }

        fn places(&self) -> Vec<Place> {
            Vec::new()
        }

        fn required_space(&self, _: &Game) -> Option<u64> {
            None
        }

        fn install(&self, _: &Game, _: &Place, _: &AtomicBool, _: &mut dyn FnMut(Download)) -> Result<Installation> {
            Ok(Installation::Done)
        }

        fn install_window(&self, _: &Game) -> Option<Window> {
            None
        }

        fn uninstall(&self, _: &Game) -> Result<Removal> {
            Ok(Removal::Gone)
        }

        fn notice(&self, _: Notice, _: &Game) -> &'static str {
            ""
        }
    }

    #[test]
    fn avisa_o_que_mudou_e_para_quando_mandam() {
        let seen = Mutex::new(Vec::new());
        watch(&Stores::new(vec![Box::new(Fake::default())]), |change| {
            let mut seen = seen.lock().unwrap();
            seen.push(match change {
                Change::Downloads(list) => list.into_keys().next().unwrap(),
                Change::Installed(source) => source.label().into(),
            });
            seen.len() < 2
        });
        assert_eq!(*seen.lock().unwrap(), ["epic:b", "Epic Games"]);
    }
}
