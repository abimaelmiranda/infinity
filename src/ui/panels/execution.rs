//! Ajustes pessoais para abrir um executável.
use crate::ui::{
    Launcher,
    panels::{
        commands::{Command, Commands},
        edit::Edit,
        explorer::Purpose,
        row, switch,
    },
};
use anyhow::{Result, bail};
use infinity::{
    model::{ExecutionProfile, Launch, Runner, Source},
    system, t,
};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
pub enum ExecutionField {
    WorkingDirectory,
    Environment,
    Proton,
    Before,
    After,
}

impl ExecutionField {
    pub(super) fn path(self, profile: &ExecutionProfile) -> Option<&PathBuf> {
        match self {
            Self::WorkingDirectory => profile.working_dir.as_ref(),
            Self::Proton => profile.proton.as_ref(),
            Self::Before => profile.before.as_ref(),
            Self::After => profile.after.as_ref(),
            Self::Environment => None,
        }
    }

    pub(super) fn is_folder(self) -> bool {
        matches!(self, Self::WorkingDirectory | Self::Proton)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::WorkingDirectory => t!("Pasta de trabalho"),
            Self::Environment => t!("Variáveis de ambiente"),
            Self::Proton => t!("Versão do Proton"),
            Self::Before => t!("Abrir antes do jogo"),
            Self::After => t!("Abrir depois do jogo"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::WorkingDirectory => t!("Caminho da pasta. Vazio usa a pasta do executável."),
            Self::Environment => t!("Escreva NOME=valor e separe com | entre espaços."),
            Self::Proton => t!("Caminho da pasta do Proton instalado. Vazio escolhe automaticamente."),
            Self::Before | Self::After => t!("Caminho completo de um programa ou script. Vazio desativa."),
        }
    }

    pub fn value(self, profile: &ExecutionProfile) -> String {
        if self == Self::Environment {
            return profile.environment_text();
        }
        self.path(profile).map_or_else(String::new, |path| path.display().to_string())
    }

    pub fn apply(self, profile: &mut ExecutionProfile, value: String) -> Result<()> {
        if self == Self::Environment {
            profile.environment = ExecutionProfile::parse_environment(&value)?;
            return Ok(());
        }
        self.apply_path(profile, (!value.is_empty()).then(|| PathBuf::from(value)))
    }

    fn apply_path(self, profile: &mut ExecutionProfile, path: Option<PathBuf>) -> Result<()> {
        if let Some(path) = &path {
            let exists = match self {
                Self::WorkingDirectory => path.is_dir(),
                Self::Proton => path.join("proton").is_file(),
                _ => path.is_file(),
            };
            if !path.is_absolute() || !exists {
                bail!(t!("Escolha um caminho completo que exista"));
            }
        }
        match self {
            Self::WorkingDirectory => profile.working_dir = path,
            Self::Proton => profile.proton = path,
            Self::Before => profile.before = path,
            Self::After => profile.after = path,
            Self::Environment => {}
        }
        Ok(())
    }
}

impl Launcher {
    pub(super) fn execution_commands(&self, id: &str) -> Commands {
        let Some(game) = self.library.get(id) else { return Vec::new() };
        let Launch::Exe { path, args } = &game.launch else { return Vec::new() };
        let profile = &game.execution;
        let mut list = Vec::new();
        if game.source == Source::Manual {
            list.push((
                Command::Entrypoint,
                row(t!("Trocar arquivo de início"), path.file_name().unwrap_or_default().to_string_lossy()),
            ));
        }
        list.push((Command::Edit(Edit::Args), row(t!("Argumentos"), args.clone())));
        if system::NAME == "Windows"
            && path.extension().is_some_and(|ext| ["bat", "cmd"].iter().any(|known| ext.eq_ignore_ascii_case(known)))
        {
            list.push((Command::ScriptConsole, switch(t!("Mostrar console do script"), profile.show_console)));
        }
        let field_row = |field: ExecutionField| {
            let value = match field {
                ExecutionField::Environment if profile.environment.len() == 1 => t!("1 variável").into(),
                ExecutionField::Environment => t!("{count} variáveis", count = profile.environment.len()),
                _ => field.path(profile).map_or_else(
                    || if field.is_folder() { t!("Padrão").into() } else { t!("Desativado").into() },
                    |path| path.display().to_string(),
                ),
            };
            let command = if field == ExecutionField::Environment {
                Command::Edit(Edit::Execution(field))
            } else {
                Command::ExecutionPath(field)
            };
            (command, row(field.label(), value))
        };
        list.extend([ExecutionField::WorkingDirectory, ExecutionField::Environment].map(field_row));
        if system::NAME == "Linux" {
            let label = match profile.runner {
                Runner::Automatic => t!("Automático"),
                Runner::Native => t!("Nativo"),
                Runner::Proton => "Proton",
            };
            list.push((Command::Runner, row(t!("Modo de execução"), label)));
            if profile.runner != Runner::Native {
                list.push(field_row(ExecutionField::Proton));
            }
        }
        list.extend([ExecutionField::Before, ExecutionField::After].map(field_row));
        list
    }

    pub(super) fn open_execution_path(&mut self, id: String, field: ExecutionField) {
        let Some(game) = self.library.get(&id) else { return };
        let Launch::Exe { path, .. } = &game.launch else { return };
        let current = field.path(&game.execution).unwrap_or(path).clone();
        self.change_folder(Purpose::ExecutionPath(id, field), &current);
    }

    pub(super) fn choose_execution_path(&mut self, id: &str, field: ExecutionField, path: Option<PathBuf>) {
        let Some(game) = self.library.get_mut(id) else { return };
        if let Err(error) = field.apply_path(&mut game.execution, path) {
            return self.notify_user(error.to_string());
        }
        self.dirty = true;
        self.panels.pop();
    }

    pub(super) fn toggle_script_console(&mut self, id: &str) {
        let Some(game) = self.library.get_mut(id) else { return };
        game.execution.show_console = !game.execution.show_console;
        self.dirty = true;
    }

    pub(super) fn cycle_runner(&mut self, id: &str) {
        let Some(game) = self.library.get_mut(id) else { return };
        game.execution.runner = match game.execution.runner {
            Runner::Automatic => Runner::Native,
            Runner::Native => Runner::Proton,
            Runner::Proton => Runner::Automatic,
        };
        self.dirty = true;
    }
}
