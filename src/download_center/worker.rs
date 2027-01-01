//! Um único trabalhador serializa a fila, os comandos e a gravação em disco.
use super::{
    Action, Input, Item, Policy, Request, Snapshot, Status, default_destination, directory,
    engine::{Engine, random_hex},
    installer, valid_folder,
};
use crate::{
    storage::{Storage, write_atomic},
    t,
};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Source {
    input: Input,
    folder: PathBuf,
    #[serde(default)]
    name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    sources: BTreeMap<String, Source>,
    history: Vec<Item>,
    policy: Policy,
}

struct Worker {
    storage: Storage,
    root: PathBuf,
    state: State,
    engine: Option<Engine>,
    snapshot: Snapshot,
    last_sent: Option<Snapshot>,
    connection_problem: bool,
}

pub(super) fn spawn(storage: Storage, notify: impl Fn(Snapshot) + Send + 'static) -> Sender<Request> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut worker = Worker::new(storage);
        worker.loop_until_closed(receive, notify);
    });
    send
}

impl Worker {
    fn new(storage: Storage) -> Self {
        let root = directory(&storage);
        let path = root.join("history.json");
        let state: State = match fs::read(&path) {
            Ok(data) => match serde_json::from_slice(&data) {
                Ok(state) => state,
                Err(_) => {
                    // Mantém uma cópia recuperável antes de iniciar um histórico novo.
                    let backup = root.join(format!("history-corrompido-{}.json", crate::model::now()));
                    _ = fs::copy(&path, backup);
                    State::default()
                }
            },
            Err(_) => State::default(),
        };
        let snapshot = Snapshot { policy: state.policy, items: state.history.clone(), ..Snapshot::default() };
        Self { storage, root, state, engine: None, snapshot, last_sent: None, connection_problem: false }
    }

    fn loop_until_closed(&mut self, receive: Receiver<Request>, notify: impl Fn(Snapshot)) {
        self.attempt_start();
        self.refresh();
        self.publish(&notify);
        loop {
            match receive.recv_timeout(Duration::from_secs(1)) {
                Ok(request) => {
                    self.snapshot.problem = None;
                    let result = self.handle(request, &notify);
                    if let Err(error) = result {
                        self.snapshot.problem = Some(error.to_string());
                    }
                    self.refresh();
                    self.publish(&notify);
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.refresh();
                    self.publish(&notify);
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.engine.take();
    }

    fn publish(&mut self, notify: &impl Fn(Snapshot)) {
        if self.last_sent.as_ref() != Some(&self.snapshot) {
            self.last_sent = Some(self.snapshot.clone());
            notify(self.snapshot.clone());
        }
    }

    fn attempt_start(&mut self) {
        self.snapshot.available = installer::find(&self.storage).is_some();
        if self.engine.is_none()
            && let Some(program) = installer::find(&self.storage)
        {
            match Engine::start(&program, &self.root, &default_destination(&self.storage), self.state.policy) {
                Ok(engine) => {
                    self.engine = Some(engine);
                    self.snapshot.ready = true;
                    self.snapshot.problem = None;
                }
                Err(error) => self.snapshot.problem = Some(error.to_string()),
            }
        }
    }

    fn handle(&mut self, request: Request, notify: &impl Fn(Snapshot)) -> Result<()> {
        match request {
            Request::Install => {
                self.snapshot.installing = true;
                self.publish(notify);
                let result = installer::install(&self.storage, &mut |_| ());
                self.snapshot.installing = false;
                result?;
                self.attempt_start();
                Ok(())
            }
            Request::Refresh => {
                self.attempt_start();
                Ok(())
            }
            Request::Add(input, folder) => self.add(input, folder).map(drop),
            Request::Act(action, gid) => self.action(action, &gid),
            Request::Policy(policy) => {
                if let Some(engine) = &self.engine {
                    engine.apply_policy(policy)?;
                }
                self.state.policy = policy;
                self.snapshot.policy = policy;
                self.persist()
            }
        }
    }

    fn persist(&self) -> Result<()> {
        fs::create_dir_all(&self.root)?;
        write_atomic(&self.root.join("history.json"), &serde_json::to_vec(&self.state)?)
    }

    fn engine(&self) -> Result<&Engine> {
        self.engine.as_ref().context(t!("Ative o motor de downloads primeiro"))
    }

    fn add(&mut self, input: Input, folder: PathBuf) -> Result<String> {
        self.engine()?;
        if !valid_folder(&folder) {
            bail!(t!("Escolha uma pasta de destino que exista"));
        }
        let name = input.name();
        let input = match input {
            Input::Link(link) => Input::link(&link).context(t!("Informe um link HTTP, HTTPS ou magnet válido"))?,
            Input::Torrent(path) => {
                if !path.is_file() || !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("torrent")) {
                    bail!(t!("Escolha um arquivo torrent válido"));
                }
                if fs::metadata(&path)?.len() > 8 * 1024 * 1024 {
                    bail!(t!("O arquivo torrent é grande demais"));
                }
                let dir = self.root.join("torrents");
                fs::create_dir_all(&dir)?;
                let copy = dir.join(format!("{}.torrent", random_hex()?));
                fs::copy(&path, &copy)?;
                Input::Torrent(copy)
            }
        };
        let copied = match &input {
            Input::Torrent(path) => Some(path.clone()),
            _ => None,
        };
        let result = self.enqueue(Source { input, folder, name });
        if result.is_err()
            && let Some(path) = copied
        {
            _ = fs::remove_file(path);
        }
        result
    }

    fn enqueue(&mut self, source: Source) -> Result<String> {
        let gid = self.engine()?.add(&source.input, &source.folder, self.state.policy)?;
        self.state.sources.insert(gid.clone(), source);
        if let Err(error) = self.persist() {
            _ = self.engine()?.rpc("forceRemove", vec![json!(gid)]);
            self.state.sources.remove(&gid);
            return Err(error);
        }
        // Se a sessão não puder ser gravada, a tarefa ainda existe e sua origem deve ser preservada.
        if let Err(error) = self.engine()?.save() {
            self.snapshot.problem = Some(error.to_string());
        }
        Ok(gid)
    }

    fn action(&mut self, action: Action, gid: &str) -> Result<()> {
        let item = self.snapshot.items.iter().find(|item| item.gid == gid).cloned();
        match action {
            Action::Pause => {
                self.engine()?.rpc("forcePause", vec![json!(gid)])?;
            }
            Action::Resume => {
                self.engine()?.rpc("unpause", vec![json!(gid)])?;
            }
            Action::PauseAll => {
                self.engine()?.rpc("forcePauseAll", vec![])?;
            }
            Action::ResumeAll => {
                self.engine()?.rpc("unpauseAll", vec![])?;
            }
            Action::Remove => {
                let item = item.context(t!("Este download não está mais na fila"))?;
                if let Some(engine) = &self.engine {
                    if !item.status.terminal() {
                        engine.rpc("forceRemove", vec![json!(gid)])?;
                    }
                    _ = engine.rpc("removeDownloadResult", vec![json!(gid)]);
                }
                self.state.history.retain(|entry| entry.gid != gid);
                self.state.sources.remove(gid);
                self.snapshot.items.retain(|entry| entry.gid != gid);
                self.persist()?;
            }
            Action::Retry => {
                let source = self
                    .state
                    .sources
                    .get(gid)
                    .cloned()
                    .context(t!("Não foi possível recuperar o endereço deste download"))?;
                self.enqueue(source)?;
                if let Some(engine) = &self.engine {
                    _ = engine.rpc("removeDownloadResult", vec![json!(gid)]);
                }
                self.state.history.retain(|entry| entry.gid != gid);
                self.state.sources.remove(gid);
                self.persist()?;
            }
        }
        if let Some(engine) = &self.engine {
            engine.save()?;
        }
        Ok(())
    }

    fn refresh(&mut self) {
        let Some(engine) = &self.engine else { return };
        match engine.list() {
            Ok(items) => {
                self.snapshot.ready = true;
                if self.connection_problem {
                    self.snapshot.problem = None;
                    self.connection_problem = false;
                }
                if let Err(error) = self.merge(items) {
                    self.snapshot.problem = Some(error.to_string());
                }
            }
            Err(error) => {
                self.snapshot.ready = false;
                self.snapshot.problem = Some(error.to_string());
                self.connection_problem = true;
                if !self.engine.as_mut().is_some_and(Engine::alive) {
                    self.engine.take();
                }
            }
        }
    }

    fn merge(&mut self, mut items: Vec<Item>) -> Result<()> {
        let before = self.state.clone();
        // Um magnet primeiro baixa metadados, depois ganha o gid que baixa o conteúdo.
        for item in items.iter().filter(|item| !item.followed_by.is_empty()) {
            if let Some(source) = self.state.sources.remove(&item.gid) {
                for child in &item.followed_by {
                    self.state.sources.entry(child.clone()).or_insert_with(|| source.clone());
                }
            }
            self.state.history.retain(|entry| entry.gid != item.gid);
        }
        items.retain(|item| item.followed_by.is_empty());
        for item in &mut items {
            if let Some(source) = self.state.sources.get(&item.gid) {
                item.torrent |= source.input.torrent();
                if item.name == t!("Preparando arquivo") {
                    item.name = if source.name.is_empty() { source.input.name() } else { source.name.clone() };
                }
            }
            if item.status.terminal() {
                if let Some(existing) = self.state.history.iter_mut().find(|entry| entry.gid == item.gid) {
                    *existing = item.clone();
                } else {
                    self.state.history.push(item.clone());
                }
            }
        }
        // Mantém o histórico recente; as tarefas em andamento pertencem à sessão do motor.
        if self.state.history.len() > 200 {
            let removed = self.state.history.len() - 200;
            for item in self.state.history.drain(..removed) {
                self.state.sources.remove(&item.gid);
            }
        }
        for item in &self.state.history {
            if !items.iter().any(|entry| entry.gid == item.gid) {
                items.push(item.clone());
            }
        }
        items.sort_by_key(|item| match item.status {
            Status::Active | Status::Seeding => 0,
            Status::Waiting => 1,
            Status::Paused => 2,
            Status::Error => 3,
            Status::Complete => 4,
        });
        self.snapshot.items = items;
        if self.state != before {
            self.persist()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn historico_corrompido_fica_disponivel_para_recuperacao() {
        let temp = tempfile::tempdir().unwrap();
        let storage = Storage::at(temp.path().into()).unwrap();
        let root = directory(&storage);
        fs::create_dir_all(&root).unwrap();
        let corrupt = b"{ incompleto";
        fs::write(root.join("history.json"), corrupt).unwrap();
        let worker = Worker::new(storage);
        worker.persist().unwrap();
        let backup = fs::read_dir(root)
            .unwrap()
            .flatten()
            .find(|entry| entry.file_name().to_string_lossy().starts_with("history-corrompido-"))
            .unwrap();
        assert_eq!(fs::read(backup.path()).unwrap(), corrupt);
    }

    #[test]
    fn metadados_do_magnet_dao_lugar_ao_download() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::at(dir.path().into()).unwrap();
        let mut worker = Worker::new(storage);
        let source = Source {
            input: Input::Link("magnet:?xt=urn:btih:abc".into()),
            folder: dir.path().into(),
            name: "Torrent".into(),
        };
        worker.state.sources.insert("meta".into(), source);
        worker
            .merge(vec![
                Item {
                    gid: "meta".into(),
                    status: Status::Complete,
                    followed_by: vec!["file".into()],
                    ..Item::default()
                },
                Item { gid: "file".into(), status: Status::Active, ..Item::default() },
            ])
            .unwrap();
        assert_eq!(worker.snapshot.items.len(), 1);
        assert_eq!(worker.snapshot.items[0].gid, "file");
        assert!(worker.snapshot.items[0].torrent);
        assert!(worker.state.sources.contains_key("file"));
        assert!(worker.state.history.is_empty());
    }
}
