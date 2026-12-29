//! Navegador de arquivos.
use crate::ui::{Launcher, Msg, panels::Panel, plain};
use infinity::{files, model::ArtKind, recomps::Recomp, system::RUNNABLE, t};
use std::path::{Path, PathBuf};

const FIRMWARE: [&str; 3] = ["bin", "rom", "pup"];
const IMAGES: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

/// Para que o arquivo ou a pasta está sendo escolhido.
#[derive(Clone, PartialEq)]
pub enum Purpose {
    Game,
    Folder,
    Art(String, ArtKind),
    /// Pasta dos jogos de um console.
    Roms(&'static str),
    /// BIOS ou firmware de um console.
    Firmware(&'static str),
    /// Onde um jogo salva.
    Saves(String),
    /// O arquivo ou a pasta do jogo, para montar uma recompilação.
    Recomp(&'static Recomp),
    /// Onde os emuladores ficam.
    Emulators,
    /// Onde as recompilações ficam.
    Recomps,
}

impl Purpose {
    fn extensions(&self) -> Vec<&'static str> {
        let list: &[&str] = match self {
            Purpose::Recomp(recomp) => {
                let recipe = recomp.install.as_ref();
                return recipe.map(|recipe| recipe.file.iter().map(String::as_str).collect()).unwrap_or_default();
            }
            Purpose::Game => RUNNABLE,
            Purpose::Folder | Purpose::Roms(_) | Purpose::Saves(_) | Purpose::Emulators | Purpose::Recomps => &[],
            Purpose::Firmware(_) => &FIRMWARE,
            Purpose::Art(..) => &IMAGES,
        };
        list.to_vec()
    }

    pub fn folder_label(&self) -> &'static str {
        match self {
            Purpose::Folder => t!("Procurar jogos nesta pasta"),
            _ => t!("Usar esta pasta"),
        }
    }

    /// A primeira linha é "usar esta pasta".
    pub fn accepts_folder(&self, trail: &[PathBuf]) -> bool {
        let folders = match self {
            Purpose::Recomp(recomp) => recomp.install.as_ref().is_some_and(|recipe| recipe.folder.is_some()),
            _ => matches!(
                self,
                Purpose::Folder | Purpose::Roms(_) | Purpose::Saves(_) | Purpose::Emulators | Purpose::Recomps
            ),
        };
        folders && !trail.is_empty()
    }
}

impl Launcher {
    pub fn open_files(&mut self, purpose: Purpose) {
        self.open_files_at(purpose, Vec::new());
    }

    /// Para trocar uma pasta já escolhida: começa nela, ou na mais próxima que existir.
    pub fn change_folder(&mut self, purpose: Purpose, current: &Path) {
        let mut trail: Vec<_> = current.ancestors().filter(|folder| folder.is_dir()).map(PathBuf::from).collect();
        trail.reverse();
        self.open_files_at(purpose, trail);
    }

    fn open_files_at(&mut self, purpose: Purpose, trail: Vec<PathBuf>) {
        self.panels.push(Panel::Files { purpose, trail, entries: Vec::new(), loading: true, error: None, selected: 0 });
        self.read_folder(None);
    }

    /// Lê fora da interface, porque um disco dormindo pode demorar.
    fn read_folder(&mut self, focus: Option<PathBuf>) {
        let Some(Panel::Files { purpose, trail, entries, loading, error, selected }) = self.panels.last_mut() else {
            return;
        };
        entries.clear();
        (*loading, *error, *selected) = (true, None, 0);
        let (extensions, dir) = (purpose.extensions(), trail.last().cloned());
        self.background(move |_, tx| {
            let result = match &dir {
                Some(dir) => plain(files::list(dir, &extensions)),
                None => Ok(files::places()),
            };
            _ = tx.send_blocking(Msg::Listed(dir, focus, result));
        });
    }

    pub fn show_folder(
        &mut self,
        dir: Option<PathBuf>,
        focus: Option<PathBuf>,
        result: Result<Vec<files::Entry>, String>,
    ) {
        let Some(Panel::Files { purpose, trail, entries, loading, error, selected }) = self.panels.last_mut() else {
            return;
        };
        if trail.last() != dir.as_ref() {
            return;
        }
        *loading = false;
        match result {
            Ok(found) => {
                let offset = purpose.accepts_folder(trail) as usize;
                let place = found.iter().position(|entry| Some(&entry.path) == focus.as_ref());
                *selected = place.map_or(0, |place| place + offset);
                *entries = found;
            }
            Err(problem) => *error = Some(problem),
        }
    }

    pub fn leave_folder(&mut self) {
        if let Some(Panel::Files { trail, .. }) = self.panels.last_mut() {
            let left = trail.pop();
            self.read_folder(left);
        }
    }

    pub fn confirm_file(&mut self) {
        let Some(Panel::Files { purpose, trail, entries, selected, .. }) = self.panels.last_mut() else { return };
        let offset = purpose.accepts_folder(trail) as usize;
        if *selected < offset {
            let (purpose, Some(folder)) = (purpose.clone(), trail.last().cloned()) else { return };
            match purpose {
                Purpose::Roms(system) => {
                    self.panels.pop();
                    self.choose_games_folder(system, folder);
                }
                Purpose::Saves(id) => self.choose_save_folder(&id, Some(folder)),
                Purpose::Emulators => {
                    self.panels.pop();
                    self.choose_emulators_folder(folder);
                }
                Purpose::Recomp(recomp) => {
                    self.panels.pop();
                    self.install_recomp(recomp, Some(folder));
                }
                Purpose::Recomps => {
                    self.panels.pop();
                    self.choose_recomps_folder(folder);
                }
                _ => {
                    self.panels.clear();
                    self.scan(vec![folder]);
                }
            }
            return;
        }
        let Some(entry) = entries.get(*selected - offset).cloned() else { return };
        if !matches!(entry.kind, files::Kind::File(_)) {
            trail.push(entry.path);
            return self.read_folder(None);
        }
        match purpose.clone() {
            Purpose::Game => {
                self.panels.clear();
                self.start_adding(entry.path);
            }
            Purpose::Art(id, kind) => {
                self.panels.close_drawers();
                self.copy_art(id, kind, entry.path);
            }
            Purpose::Firmware(system) => {
                self.panels.pop();
                self.choose_firmware(system, entry.path);
            }
            Purpose::Recomp(recomp) => {
                self.panels.pop();
                self.install_recomp(recomp, Some(entry.path));
            }
            // O navegador só mostra pastas.
            Purpose::Folder | Purpose::Roms(_) | Purpose::Saves(_) | Purpose::Emulators | Purpose::Recomps => {}
        }
    }
}
