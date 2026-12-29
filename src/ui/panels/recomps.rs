//! O catálogo de recompilações, o que se vê de cada projeto e a instalação dele.
use crate::ui::{
    Launcher, Msg,
    panels::{
        Panel, Row,
        commands::{Command, Commands},
        emulators::{count, outdated},
        explorer::Purpose,
        question::Question,
        row,
    },
    plain,
    view::text::middle,
};
use gpui::Window;
use infinity::{
    language::{Language, translate},
    model::Launch,
    package::Outcome,
    recomps::{self, Recomp},
    system, t, web,
};
use std::path::{Path, PathBuf};

/// O que se faz com um projeto.
#[derive(Clone, Copy, PartialEq)]
pub enum Task {
    Show,
    /// Também atualiza.
    Install,
    Cancel,
    /// Mostra o jogo na biblioteca, pondo-o de volta se tiver saído.
    Library,
    Files,
    /// Os ajustes rápidos.
    Tune,
    Uninstall,
}

pub fn recomps_text() -> (String, String) {
    let text = t!("Jogos refeitos pela comunidade: rodam sem emulador e usam a sua própria cópia.");
    (t!("Recompilações").into(), text.into())
}

pub fn console_text(console: &str) -> (String, String) {
    let text =
        t!("Jogável: há prova de que alguém foi até o fim. Entra no jogo: roda, mas o final ainda não foi confirmado.");
    (t!("Recompilações · {console}", console), text.into())
}

/// Quantos jogos o console tem e quantos já estão no PC.
fn console_detail(console: &str, root: &Path) -> String {
    let games = count(recomps::of(console).count());
    match recomps::of(console).filter(|recomp| recomp.installed(root).is_some()).count() {
        0 => games,
        1 => games + t!(" · 1 instalado"),
        installed => games + &t!(" · {installed} instalados", installed),
    }
}

fn state(recomp: &Recomp) -> &'static str {
    if recomp.is_completable() { t!("Jogável") } else { t!("Entra no jogo") }
}

/// De 2026-12-28 para 28/12/2026 ou, em inglês, 12/28/2026.
fn day(checked: &str) -> String {
    let parts: Vec<_> = checked.split('-').collect();
    match parts[..] {
        [year, month, day] if Language::active() == Language::English => format!("{month}/{day}/{year}"),
        [year, month, day] => format!("{day}/{month}/{year}"),
        _ => checked.into(),
    }
}

/// Como o download aparece em `Transfers`; na biblioteca o jogo segue livre para abrir.
fn transfer(recomp: &Recomp) -> String {
    format!("baixando:{}", recomp.game_id())
}

impl Launcher {
    pub(super) fn recomps_root(&self) -> PathBuf {
        recomps::root(&self.settings, &self.storage)
    }

    /// Um console por linha e a pasta de todos no fim.
    pub(super) fn recomps_commands(&self) -> Commands {
        let root = self.recomps_root();
        let line = |console: &'static str| {
            let downloading = recomps::of(console).find_map(|recomp| self.install_status(&transfer(recomp)));
            let detail = downloading.map_or_else(|| console_detail(console, &root), |(status, _)| status);
            (Command::RecompsOf(console), row(console, detail))
        };
        let folder = row(t!("Pasta"), middle(&root.display().to_string(), 34));
        recomps::consoles().into_iter().map(line).chain([(Command::RecompsFolder, folder)]).collect()
    }

    pub(super) fn console_commands(&self, console: &'static str) -> Commands {
        let root = self.recomps_root();
        let line = |recomp: &'static Recomp| {
            let mut detail = state(recomp).to_string();
            if self.transfers.removing(&transfer(recomp)) {
                detail = t!("Desinstalando…").into();
            } else if let Some((status, _)) = self.install_status(&transfer(recomp)) {
                detail = status;
            } else if recomp.installed(&root).is_some() {
                detail += t!(" · instalado");
            }
            (Command::Recomp(Task::Show, recomp), row(&recomp.game, detail))
        };
        recomps::of(console).map(line).chain(recomps::waiting(console).map(outdated)).collect()
    }

    /// Mover o que já está instalado fica por conta do jogador; um download em andamento não pode mudar de lugar.
    pub(super) fn open_recomps_folder(&mut self) {
        match recomps::all().iter().any(|recomp| self.transfers.installing(&transfer(recomp))) {
            true => self.notify_user(t!("Espere a instalação terminar para mudar a pasta")),
            false => self.change_folder(Purpose::Recomps, &self.recomps_root()),
        }
    }

    pub(super) fn choose_recomps_folder(&mut self, folder: PathBuf) {
        let old = self.recomps_root();
        if old != folder && recomps::all().iter().any(|recomp| recomp.installed(&old).is_some()) {
            self.notify_user(t!("O que já estava em {path} continua lá", path = old.display()));
        }
        self.settings.recomps = Some(folder);
        self.report(self.storage.save_settings(&self.settings));
    }

    pub(super) fn recomp_commands(&self, recomp: &'static Recomp) -> Commands {
        let task = |task, row: Row| (Command::Recomp(task, recomp), row);
        let mut list = Vec::new();
        if self.transfers.removing(&transfer(recomp)) {
            list.push((Command::Info, row(t!("Desinstalando…"), "")));
        }
        match (&recomp.install, recomp.installed(&self.recomps_root())) {
            _ if self.transfers.removing(&transfer(recomp)) => {}
            _ if self.transfers.installing(&transfer(recomp)) => {
                list.push(task(Task::Cancel, row(t!("Cancelar a instalação"), "")));
            }
            (Some(_), Some(installed)) => {
                list.push(task(Task::Library, row(t!("Ver na biblioteca"), "")));
                list.push(task(Task::Install, row(t!("Procurar atualização"), installed.version)));
                if recomp.is_tunable() {
                    list.push(task(Task::Tune, Self::tune_row()));
                }
                list.push(task(Task::Files, row(t!("Abrir a pasta"), "")));
                list.push(task(Task::Uninstall, row(t!("Desinstalar"), "")));
            }
            (Some(recipe), None) => list.push(task(Task::Install, row(t!("Instalar"), recipe.effort().label()))),
            (None, _) => {}
        }
        list.push((Command::Visit(&recomp.page), row(t!("Abrir a página do projeto"), web::host(&recomp.page))));
        if let Some(proof) = &recomp.proof {
            list.push((Command::Visit(proof), row(t!("Ver a prova"), web::host(proof))));
        }
        let systems: Vec<_> = recomp.systems.iter().map(|system| system.label()).collect();
        list.push((Command::Info, row(t!("Situação"), state(recomp))));
        list.push((Command::Info, row(t!("Console"), &recomp.console)));
        list.push((Command::Info, row(t!("Funciona em"), systems.join(t!(" e ")))));
        list.push((Command::Info, row(t!("Conferido em"), day(&recomp.checked))));
        list
    }

    pub fn recomp_text(&self, recomp: &'static Recomp) -> (String, String) {
        let text = match self.install_status(&transfer(recomp)) {
            Some((status, _)) => status,
            None if recomp.install.is_none() => {
                t!(
                    "{note} Precisa de: {needs}. Este só se instala pela página.",
                    note = translate(&recomp.note),
                    needs = translate(&recomp.needs)
                )
            }
            None => t!("{note} Precisa de: {needs}.", note = translate(&recomp.note), needs = translate(&recomp.needs)),
        };
        (format!("{} · {}", recomp.game, recomp.project), text)
    }

    pub fn recomp_progress(&self, recomp: &Recomp) -> Option<f32> {
        self.install_status(&transfer(recomp)).map(|(_, fraction)| fraction)
    }

    pub(super) fn run_recomp(&mut self, task: Task, recomp: &'static Recomp) {
        match task {
            Task::Show => self.panels.push(Panel::Recomp { recomp, selected: 0 }),
            Task::Install if self.asks_copy(recomp) => {
                self.open_files(Purpose::Recomp(recomp));
            }
            Task::Install => self.install_recomp(recomp, None),
            Task::Cancel => _ = self.transfers.stop(&transfer(recomp)),
            Task::Library => {
                self.shelve(recomp);
                self.panels.close_drawers();
                self.open_page(recomp.game_id());
            }
            Task::Tune => self.open_recomp_tuning(recomp),
            Task::Uninstall => self.ask(Question::Recomp(recomp), &recomp.game_id()),
            Task::Files => self.report(system::open(recomp.dir(&self.recomps_root()), "", None)),
        }
    }

    fn asks_copy(&self, recomp: &Recomp) -> bool {
        let installed = recomp.installed(&self.recomps_root());
        recomp.install.as_ref().is_some_and(|recipe| recipe.asks_copy(installed.as_ref()))
    }

    /// `chosen` é o arquivo ou a pasta do jogo, para os projetos que o pedem já na instalação.
    pub(super) fn install_recomp(&mut self, recomp: &'static Recomp, chosen: Option<PathBuf>) {
        // Dois jogos do mesmo programa dividem a pasta: um download por vez.
        if self.transfers.installing(&transfer(recomp)) || self.transfers.removing(&transfer(recomp)) {
            return;
        }
        let root = self.recomps_root();
        // A escolha automática vira fixa: um disco novo não pode mudar onde tudo está.
        if self.settings.recomps.is_none() {
            self.settings.recomps = Some(root.clone());
            self.report(self.storage.save_settings(&self.settings));
        }
        let cancel = self.transfers.begin(&transfer(recomp));
        self.background(move |_, tx| {
            let mut notify = |download| _ = tx.send_blocking(Msg::Progress(transfer(recomp), download));
            let result = plain(recomp.install(&root, chosen.as_deref(), &cancel, &mut notify));
            _ = tx.send_blocking(Msg::RecompInstalled(recomp, result));
        });
    }

    pub fn recomp_installed(&mut self, recomp: &'static Recomp, result: Result<Outcome, String>) {
        self.transfers.finish(&transfer(recomp));
        let name = &recomp.game;
        let asks = recomp.install.as_ref().is_some_and(|recipe| !recipe.needs_copy());
        let text = match result {
            Ok(Outcome::Done) if self.shelve(recomp) && asks => {
                t!("{name} está na biblioteca. Ao abrir, ele pede a sua cópia do jogo", name)
            }
            Ok(Outcome::Done) => t!("{name} está pronto", name),
            Ok(Outcome::Current) => t!("{name} já está na versão mais nova", name),
            Ok(Outcome::Cancelled) => t!("Instalação de {name} cancelada", name),
            Err(problem) => format!("{name}: {problem}"),
        };
        self.notify_user(text);
    }

    pub(super) fn can_uninstall(&self, recomp: &Recomp) -> bool {
        let busy = self.transfers.installing(&transfer(recomp)) || self.transfers.removing(&transfer(recomp));
        !busy && recomp.installed(&self.recomps_root()).is_some()
    }

    pub fn uninstall_recomp_text(&self, recomp: &Recomp) -> (String, String) {
        let root = self.recomps_root();
        let text = match recomp.outside(&root) {
            Some(folder) => t!(
                "O jogo sai do Infinity, mas os arquivos continuam em {path}, a pasta que o instalador do projeto criou.",
                path = folder.display()
            ),
            None => t!(
                "A pasta {path} é apagada com tudo o que está nela, inclusive saves, e o jogo sai da biblioteca. O seu arquivo original do jogo, em outra pasta, não é tocado.",
                path = recomp.dir(&root).display()
            ),
        };
        // O mesmo programa pode trazer mais de um jogo, e todos saem juntos.
        let names: Vec<_> = recomps::in_library(&recomp.game_id()).map(|one| one.game.as_str()).collect();
        (t!("Desinstalar {name}?", name = names.join(t!(" e "))), text)
    }

    pub(super) fn uninstall_recomp(&mut self, recomp: &'static Recomp) {
        if self.running.as_ref().is_some_and(|running| running.id == recomp.game_id()) {
            return self.notify_user(t!("Feche {title} antes de desinstalar", title = recomp.game));
        }
        if !self.can_uninstall(recomp) {
            return;
        }
        self.transfers.begin_removal(&transfer(recomp));
        let root = self.recomps_root();
        self.background(move |_, tx| {
            _ = tx.send_blocking(Msg::RecompRemoved(recomp, plain(recomp.uninstall(&root))));
        });
    }

    pub fn recomp_removed(&mut self, recomp: &'static Recomp, result: Result<(), String>) {
        self.transfers.end_removal(&transfer(recomp));
        let text = match result {
            Ok(()) => t!("{name} foi desinstalado", name = recomp.game),
            Err(problem) => format!("{}: {problem}", recomp.game),
        };
        // Pode ter sobrado algum arquivo, mas o jogo já não abre.
        if recomp.installed(&self.recomps_root()).is_some() {
            return self.notify_user(text);
        }
        self.library.games.retain(|game| game.id != recomp.game_id());
        self.dirty = true;
        self.reorder(None);
        self.notify_user(text);
    }

    /// Põe na biblioteca o que foi instalado. `false` quando já estava lá.
    fn shelve(&mut self, recomp: &Recomp) -> bool {
        let id = recomp.game_id();
        let Some(game) = recomp.game(&self.recomps_root()) else { return false };
        if let Some(old) = self.library.get_mut(&id) {
            // Uma versão nova pode abrir por outro programa. Os argumentos podem ser da pessoa, e ficam.
            if let (Launch::Exe { path: old, .. }, Launch::Exe { path, .. }) = (&mut old.launch, game.launch) {
                self.dirty |= *old != path;
                *old = path;
            }
            return false;
        }
        self.library.games.push(game);
        self.dirty = true;
        self.reorder(None);
        self.download_art();
        self.enrich_one(&id);
        true
    }

    /// Dentro do app ou, com as páginas desligadas, no navegador da pessoa.
    pub(super) fn visit(&mut self, url: &str, window: &Window) {
        match self.uses_web() {
            true => self.open_site(url.into(), window),
            false => self.report(system::open(url, "", None)),
        }
    }
}
