//! Instalar emuladores, dizer onde estão os jogos deles e pôr esses jogos na biblioteca.
use crate::ui::{
    Launcher, Msg,
    panels::{
        Panel, Row,
        commands::{Command, Commands},
        explorer::Purpose,
        row,
    },
    plain,
    view::text::middle,
};
use infinity::{
    catalog::Waiting,
    emulators::{self, Firmware, System},
    language::translate,
    model::{Game, Launch},
    package::Outcome,
    system, t,
};
use std::path::PathBuf;

/// O que se faz com o emulador de um console.
#[derive(Clone, Copy, PartialEq)]
pub enum Task {
    /// Instala com um toque ou, se já estiver instalado, mostra as opções.
    Choose,
    Update,
    Cancel,
    Scan,
    GamesFolder,
    Firmware,
    Tune,
    Open,
    Files,
}

/// Como o download aparece em `Transfers`.
fn transfer(id: &str) -> String {
    format!("emulador:{id}")
}

impl Launcher {
    pub fn emulators_root(&self) -> PathBuf {
        emulators::root(&self.settings, &self.storage)
    }

    fn games_folder(&self, system: &System) -> PathBuf {
        let chosen = self.settings.roms.get(&system.id).cloned();
        chosen.unwrap_or_else(|| system.default_games(&self.emulators_root()))
    }

    /// Um console por linha e a pasta de todos no fim.
    pub fn emulators_commands(&self) -> Commands {
        let root = self.emulators_root();
        let systems = emulators::all().iter().map(|system| {
            let detail = match self.install_status(&transfer(&system.id)) {
                Some((status, _)) => status,
                None if system.installed(&root).is_none() => t!("instalar o {emulator}", emulator = system.emulator),
                None if !system.has_firmware(&root) => t!("{emulator} · falta a BIOS", emulator = system.emulator),
                None => format!("{} · {}", system.emulator, count(self.roms_of(&system.id))),
            };
            (Command::Emulator(Task::Choose, &system.id), row(translate(&system.name), detail))
        });
        let folder = row(t!("Pasta"), middle(&root.display().to_string(), 34));
        let waiting = emulators::waiting().map(outdated);
        systems.chain(waiting).chain([(Command::EmulatorsFolder, folder)]).collect()
    }

    pub fn emulator_commands(&self, id: &'static str) -> Commands {
        let Some(system) = emulators::find(id) else { return Vec::new() };
        let task = |task, row: Row| (Command::Emulator(task, id), row);
        if self.transfers.installing(&transfer(id)) {
            return vec![task(Task::Cancel, row(t!("Cancelar o download"), ""))];
        }
        let root = self.emulators_root();
        let Some(installed) = system.installed(&root) else {
            return vec![task(Task::Choose, row(t!("Instalar o {emulator}", emulator = system.emulator), ""))];
        };
        let folder = middle(&self.games_folder(system).display().to_string(), 34);
        let mut list = vec![
            task(Task::Scan, row(t!("Procurar jogos agora"), count(self.roms_of(id)))),
            task(Task::GamesFolder, row(t!("Pasta dos jogos"), folder)),
        ];
        let state = if system.has_firmware(&root) { t!("pronta") } else { t!("falta colocar") };
        match &system.firmware {
            Firmware::None => {}
            Firmware::Bios(_) => list.push(task(Task::Firmware, row(t!("BIOS do console"), state))),
            Firmware::Ps3 => list.push(task(Task::Firmware, row(t!("Firmware do PS3"), state))),
        }
        if let Some(tuning) = system.tuning() {
            let same = installed.version.split(' ').next() == Some(&tuning.checked);
            let detail = if same {
                t!("imagem e desempenho").into()
            } else {
                t!("conferidos na {version}", version = tuning.checked)
            };
            list.push(task(Task::Tune, row(t!("Ajustes"), detail)));
        }
        list.push(task(
            Task::Open,
            row(t!("Abrir o {emulator}", emulator = system.emulator), t!("controles e o resto")),
        ));
        list.push(task(Task::Update, row(t!("Procurar atualização"), installed.version)));
        list.push(task(Task::Files, row(t!("Abrir a pasta do emulador"), "")));
        list
    }

    /// Título e explicação do painel de um console.
    pub fn emulator_text(&self, id: &str) -> (String, String) {
        let Some(system) = emulators::find(id) else { return (String::new(), String::new()) };
        let root = self.emulators_root();
        let text = match (self.install_status(&transfer(id)), &system.firmware) {
            (Some((status, _)), _) => status,
            _ if system.installed(&root).is_none() => {
                t!("O {emulator} vem direto do projeto oficial.", emulator = system.emulator)
            }
            (None, Firmware::Bios(_)) if !system.has_firmware(&root) => {
                t!("Falta a BIOS, copiada do seu próprio console. Depois ponha os jogos na pasta e procure.").into()
            }
            (None, Firmware::Ps3) if !system.has_firmware(&root) => {
                t!("Falta o firmware: baixe o PS3UPDAT.PUP no site da PlayStation e escolha o arquivo aqui.").into()
            }
            _ => t!("Ponha os jogos na pasta e procure. Na primeira vez, abra o emulador para conferir o controle.")
                .into(),
        };
        (format!("{} · {}", translate(&system.name), system.emulator), text)
    }

    pub fn emulator_progress(&self, id: &str) -> Option<f32> {
        self.install_status(&transfer(id)).map(|(_, fraction)| fraction)
    }

    pub fn run_emulator(&mut self, task: Task, id: &'static str) {
        let Some(system) = emulators::find(id) else { return };
        let root = self.emulators_root();
        match task {
            Task::Choose if system.installed(&root).is_none() && !self.transfers.installing(&transfer(id)) => {
                self.install_emulator(system);
            }
            Task::Choose => self.panels.push(Panel::Emulator { system: id, selected: 0 }),
            Task::Update => self.install_emulator(system),
            Task::Cancel => _ = self.transfers.stop(&transfer(id)),
            Task::Scan => {
                self.notify_user(t!("Procurando jogos…"));
                self.find_roms(system, true);
            }
            Task::GamesFolder => self.open_files(Purpose::Roms(id)),
            Task::Firmware => self.open_files(Purpose::Firmware(id)),
            Task::Tune => self.open_tuning(system),
            Task::Open => self.report(system.open(&root)),
            Task::Files => self.report(system::open(system.dir(&root), "", None)),
        }
    }

    fn install_emulator(&mut self, system: &'static System) {
        let root = self.emulators_root();
        // A escolha automática vira fixa: um disco novo não pode mudar onde tudo está.
        if self.settings.emulators.is_none() {
            self.settings.emulators = Some(root.clone());
            self.report(self.storage.save_settings(&self.settings));
        }
        let cancel = self.transfers.begin(&transfer(&system.id));
        self.background(move |_, tx| {
            let mut notify = |download| _ = tx.send_blocking(Msg::Progress(transfer(&system.id), download));
            let result = plain(system.install(&root, &cancel, &mut notify));
            _ = tx.send_blocking(Msg::EmulatorInstalled(system, result));
        });
    }

    pub fn emulator_installed(&mut self, system: &'static System, result: Result<Outcome, String>) {
        self.transfers.finish(&transfer(&system.id));
        if result.is_ok() {
            self.find_roms(system, false);
        }
        let name = &system.emulator;
        self.notify_user(match result {
            Ok(Outcome::Done) => t!("{name} está pronto", name),
            Ok(Outcome::Current) => t!("{name} já está na versão mais nova", name),
            Ok(Outcome::Cancelled) => t!("Download do {name} cancelado", name),
            Err(problem) => format!("{name}: {problem}"),
        });
    }

    /// Põe na biblioteca o que estiver na pasta de cada console instalado.
    pub fn find_all_roms(&self) {
        let root = self.emulators_root();
        for system in emulators::all().iter().filter(|system| system.installed(&root).is_some()) {
            self.find_roms(system, false);
        }
    }

    fn find_roms(&self, system: &'static System, asked: bool) {
        let folder = self.games_folder(system);
        self.background(move |_, tx| {
            // Com o disco desligado, a biblioteca fica como está.
            let found = folder.is_dir().then(|| system.games(&folder));
            _ = tx.send_blocking(Msg::Roms(system, found, asked));
        });
    }

    pub fn roms_found(&mut self, system: &'static System, found: Option<Vec<Game>>, asked: bool) {
        let Some(found) = found else {
            if asked {
                self.notify_user(t!("Pasta {folder} não encontrada", folder = self.games_folder(system).display()));
            }
            return;
        };
        let new = self.library.merge_roms(&system.id, found);
        self.dirty = true;
        self.reorder(None);
        if new > 0 {
            self.notify_user(match new {
                1 => t!("1 jogo novo de {console}", console = translate(&system.name)),
                _ => t!("{new} jogos novos de {console}", new, console = translate(&system.name)),
            });
            self.download_art();
            self.enrich();
        } else if asked {
            self.notify_user(t!("Nenhum jogo novo na pasta"));
        }
    }

    fn roms_of(&self, id: &str) -> usize {
        let own = |game: &&Game| matches!(&game.launch, Launch::Rom { system, .. } if system == id);
        self.library.games.iter().filter(own).filter(|game| game.installed).count()
    }

    pub fn choose_games_folder(&mut self, id: &'static str, folder: PathBuf) {
        let Some(system) = emulators::find(id) else { return };
        self.settings.roms.insert(id.into(), folder);
        self.report(self.storage.save_settings(&self.settings));
        self.find_roms(system, true);
    }

    pub fn choose_firmware(&mut self, id: &'static str, file: PathBuf) {
        let Some(system) = emulators::find(id) else { return };
        match plain(system.add_firmware(&self.emulators_root(), &file)) {
            Ok(()) if system.firmware == Firmware::Ps3 => self.notify_user(t!("Confirme a instalação no RPCS3")),
            Ok(()) if system.has_firmware(&self.emulators_root()) => self.notify_user(t!("BIOS no lugar")),
            Ok(()) => self.notify_user(t!("Esse arquivo é pequeno demais para ser uma BIOS")),
            Err(problem) => self.notify_user(problem),
        }
    }

    /// Mover o que já está instalado fica por conta do jogador; um download em andamento não pode mudar de lugar.
    pub fn open_emulators_folder(&mut self) {
        match emulators::all().iter().any(|system| self.transfers.installing(&transfer(&system.id))) {
            true => self.notify_user(t!("Espere a instalação terminar para mudar a pasta")),
            false => self.change_folder(Purpose::Emulators, &self.emulators_root()),
        }
    }

    pub fn choose_emulators_folder(&mut self, folder: PathBuf) {
        let old = self.emulators_root();
        if old != folder && emulators::all().iter().any(|system| system.installed(&old).is_some()) {
            self.notify_user(t!("O que já estava em {path} continua lá", path = old.display()));
        }
        self.settings.emulators = Some(folder);
        self.report(self.storage.save_settings(&self.settings));
        self.find_all_roms();
    }
}

/// A linha do que só um Infinity mais novo sabe instalar.
pub(super) fn outdated(one: &'static Waiting) -> (Command, Row) {
    (Command::Info, row(&one.name, t!("atualize o Infinity")))
}

pub(super) fn count(games: usize) -> String {
    match games {
        0 => t!("nenhum jogo").into(),
        1 => t!("1 jogo").into(),
        _ => t!("{games} jogos", games),
    }
}
