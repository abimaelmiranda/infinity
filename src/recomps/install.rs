//! Executa a receita de um projeto e descreve o jogo para a biblioteca.
use super::{
    Recomp,
    programs::{self, Speech},
    recipe::{CHOSEN, Effort, Recipe, Step},
    settings,
};
use crate::{
    download::{Download, Phase},
    manual,
    model::{Game, Launch},
    package::{
        Installed, Outcome, Package, Place,
        release::{self, Wanted},
    },
    settings::Settings,
    storage::Storage,
    t,
};
use anyhow::{Context, Result, bail};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// O instalador próprio de um projeto, guardado na pasta dele.
const SETUP: &str = "instalador.exe";

/// Pasta onde a primeira foi instalada ou "Recomps" dentro da primeira pasta de jogos do PC.
/// O nome não tem acento porque alguns desses programas se perdem com ele.
pub fn root(settings: &Settings, storage: &Storage) -> PathBuf {
    settings.recomps.clone().unwrap_or_else(|| manual::shelf(storage, "Recomps"))
}

impl Recomp {
    /// Dois jogos do mesmo programa dividem a pasta.
    pub(super) fn folder(&self) -> &str {
        self.shares.as_deref().unwrap_or(&self.id)
    }

    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join(self.folder())
    }

    /// Como o jogo é conhecido na biblioteca.
    pub fn game_id(&self) -> String {
        format!("recomp:{}", self.folder())
    }

    pub fn installed(&self, root: &Path) -> Option<Installed> {
        Installed::read(&self.dir(root))
    }

    /// O jogo pronto para a biblioteca, se estiver instalado.
    pub fn game(&self, root: &Path) -> Option<Game> {
        let recipe = self.install.as_ref()?;
        let path = self.dir(root).join(self.installed(root)?.program);
        let title = self.title.as_ref().unwrap_or(&self.game).clone();
        let mut game = Game { id: self.game_id(), ..manual::game(path.clone(), title) };
        game.launch = Launch::Exe { path, args: recipe.args.clone() };
        Some(game)
    }

    /// Instala ou atualiza. `chosen` é o arquivo do jogo, para as receitas que o usam.
    pub fn install(
        &self,
        root: &Path,
        chosen: Option<&Path>,
        cancel: &AtomicBool,
        notify: &mut dyn FnMut(Download),
    ) -> Result<Outcome> {
        if !cfg!(windows) {
            bail!(t!("por enquanto, a instalação de recompilações só está disponível no Windows"));
        }
        let recipe = self.install.as_ref().context(t!("este projeto só se instala pela página dele"))?;
        if let Some(problem) = recipe.problem() {
            bail!(t!("a receita deste projeto está errada: {problem}", problem));
        }
        notify(Download::default());
        let repository = self.page.strip_prefix("https://github.com/").context(t!("o projeto não está no GitHub"))?;
        self.follow(recipe, root, chosen, cancel, notify, &|wanted| {
            release::github(repository, wanted)?.with_context(|| {
                t!("o projeto {project} não tem um pacote que dê para conferir agora", project = self.project)
            })
        })
    }

    fn follow(
        &self,
        recipe: &Recipe,
        root: &Path,
        chosen: Option<&Path>,
        cancel: &AtomicBool,
        notify: &mut dyn FnMut(Download),
        find: &dyn Fn(&Wanted) -> Result<Package>,
    ) -> Result<Outcome> {
        if let Some(problem) = chosen.and_then(|chosen| recipe.refuses(chosen)) {
            bail!(problem);
        }
        let dir = self.dir(root);
        // Uma instalação que já funcionava continua como estava.
        let is_new = is_blank(&dir);
        let result = self.take_steps(recipe, root, chosen, cancel, notify, find);
        // O instalador do próprio projeto pode continuar aberto depois de uma falha.
        let guided = recipe.steps.iter().any(|step| matches!(step, Step::Setup { .. }));
        match &result {
            Ok(Outcome::Cancelled) if is_new => clear(&dir, false),
            Err(_) if is_new && !guided => clear(&dir, true),
            _ => {}
        }
        result
    }

    fn take_steps(
        &self,
        recipe: &Recipe,
        root: &Path,
        chosen: Option<&Path>,
        cancel: &AtomicBool,
        notify: &mut dyn FnMut(Download),
        find: &dyn Fn(&Wanted) -> Result<Package>,
    ) -> Result<Outcome> {
        let dir = self.dir(root);
        let before = self.installed(root);
        let updates = before.as_ref().is_some_and(|before| !recipe.asks_copy(Some(before)));
        let mut installed = None;
        for step in &recipe.steps {
            let done = match step {
                Step::Download { package, sha256, beta, keep } => {
                    let wanted = Wanted { part: package, end: ".zip", sha256: sha256.as_deref(), beta: *beta };
                    let package = find(&wanted)?;
                    if before.as_ref().is_some_and(|old| old.version == package.version && !recipe.is_stale(old)) {
                        return Ok(Outcome::Current);
                    }
                    // O que ainda vai ser montado só dá para conferir no fim.
                    let builds = recipe.effort() == Effort::Builds;
                    let locate = |unpacked: &Path| {
                        let found = builds || unpacked.join(&recipe.program).is_file();
                        found.then(|| PathBuf::from(&recipe.program))
                    };
                    let place = Place { name: &self.project, dir: &dir, locate: &locate, keep };
                    installed = package.unpack_into(&place, cancel, notify)?;
                    installed.is_some()
                }
                Step::Setup { package, into } => {
                    let package = find(&Wanted { part: package, end: ".exe", sha256: None, beta: false })?;
                    if before.as_ref().is_some_and(|old| old.version == package.version) {
                        return Ok(Outcome::Current);
                    }
                    fs::create_dir_all(&dir)?;
                    let setup = dir.join(SETUP);
                    let program = dirs::home_dir().context(t!("a sua pasta pessoal não foi encontrada"))?.join(into);
                    let program = program.join(&recipe.program);
                    installed = Some(Installed { version: package.version.clone(), program });
                    package.fetch(&setup, cancel, notify)? && {
                        notify(Download { phase: Phase::Guided, fraction: 1., ..Download::default() });
                        programs::guide(&setup, cancel)?
                    }
                }
                // Já está no lugar desde a primeira vez.
                Step::Copy { .. } | Step::Settings { .. } if updates && chosen.is_none() => true,
                Step::Settings { file, set } => {
                    settings::write(&dir.join(file), set, chosen)?;
                    true
                }
                Step::Copy { to } => {
                    let target = dir.join(to);
                    fs::create_dir_all(target.parent().expect("dentro da pasta do projeto"))?;
                    fs::copy(chosen.context(t!("falta escolher o arquivo do jogo"))?, target)
                        .context(t!("não foi possível copiar o arquivo do jogo"))?;
                    true
                }
                Step::Run { program, args, again, problems } => {
                    let building = |fraction| Download { phase: Phase::Building, fraction, ..Download::default() };
                    let args = again.as_ref().filter(|_| updates && chosen.is_none()).unwrap_or(args);
                    let args = args.iter().map(|arg| fill(arg, chosen)).collect::<Result<Vec<_>>>()?;
                    // Quem não conta o andamento fica com a barra cheia, para não parecer parado no zero.
                    notify(building(if problems.is_some() { 0. } else { 1. }));
                    let mut progress = |fraction| notify(building(fraction));
                    let speech = problems.as_ref().map(|problems| Speech { problems, progress: &mut progress });
                    programs::run(&dir, program, &args, speech, cancel)?
                }
            };
            if !done {
                return Ok(Outcome::Cancelled);
            }
        }
        let installed = installed.context(t!("a receita não baixa nada"))?;
        let program = dir.join(&installed.program);
        if !program.is_file() {
            bail!(t!("a instalação não terminou: {path} não foi encontrado", path = program.display()));
        }
        installed.save(&dir)?;
        Ok(Outcome::Done)
    }
}

/// Nada instalado ali: no máximo, o registro de uma tentativa que falhou.
fn is_blank(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map_or(true, |mut files| files.all(|file| file.is_ok_and(|file| file.file_name() == programs::LOG)))
}

/// Tira o que uma instalação que não terminou deixou, e pode ser muita coisa. O registro conta por que ela falhou.
fn clear(dir: &Path, keep_log: bool) {
    let log = dir.join(programs::LOG);
    let text = fs::read(&log).ok().filter(|_| keep_log);
    _ = fs::remove_dir_all(dir);
    if let Some(text) = text {
        _ = fs::create_dir_all(dir).and_then(|()| fs::write(log, text));
    }
}

pub(super) fn fill(arg: &str, chosen: Option<&Path>) -> Result<String> {
    if !arg.contains(CHOSEN) {
        return Ok(arg.into());
    }
    Ok(arg.replace(CHOSEN, &chosen.context(t!("falta escolher o arquivo do jogo"))?.to_string_lossy()))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::{
        package::{
            archive::tests::zip_with,
            tests::{serve, sha256},
        },
        recomps::all,
    };

    fn recomp(install: &str) -> Recomp {
        serde_json::from_str(&format!(
            r#"{{ "id": "teste", "game": "Teste", "console": "PS2", "project": "Projeto", "note": "", "needs": "",
                "page": "https://github.com/a/b", "systems": ["windows"], "checked": "2026-12-28", "install": {install} }}"#
        ))
        .unwrap()
    }

    fn follow(recomp: &Recomp, root: &Path, chosen: Option<&Path>, version: &str, cancel: bool) -> Result<Outcome> {
        // O Windows já traz um programa que serve de extrator: o `cmd`.
        let cmd = fs::read(Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/cmd.exe")).unwrap();
        let data = zip_with(&[
            ("jogo/abre.exe", &b"programa"[..]),
            ("jogo/ajustes.ini", b"padrao"),
            ("jogo/extrai.exe", &cmd),
        ]);
        let find = |wanted: &Wanted| {
            assert_eq!(wanted.part, "Win64");
            let sha256 = Some(sha256(&data));
            Ok(Package { version: version.into(), file: "x.zip".into(), url: serve(data.clone()), sha256 })
        };
        recomp.follow(recomp.install.as_ref().unwrap(), root, chosen, &AtomicBool::new(cancel), &mut |_| {}, &find)
    }

    #[test]
    fn segue_todos_os_passos() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Recomps");
        let chosen = dir.path().join("meu jogo.iso");
        fs::write(&chosen, "disco").unwrap();
        let recomp = recomp(
            r#"{ "steps": [
                { "do": "download", "package": "Win64", "keep": ["ajustes.ini"] },
                { "do": "copy", "to": "data/a.iso" },
                { "do": "run", "program": "extrai.exe", "args": ["/c", "copy", "{jogo}", "pronto.bin"] }
            ], "file": ["iso"], "program": "abre.exe", "args": "-g teste" }"#,
        );
        assert!(recomp.game(&root).is_none());
        assert_eq!(follow(&recomp, &root, Some(&chosen), "1", false).unwrap(), Outcome::Done);
        let home = recomp.dir(&root);
        assert_eq!(fs::read_to_string(home.join("data/a.iso")).unwrap(), "disco");
        assert_eq!(fs::read_to_string(home.join("pronto.bin")).unwrap(), "disco");
        let game = recomp.game(&root).unwrap();
        assert_eq!((game.id.as_str(), game.title.as_str(), game.installed), ("recomp:teste", "Teste", true));
        assert_eq!(game.launch, Launch::Exe { path: home.join("abre.exe"), args: "-g teste".into() });
        assert_eq!(fs::read_to_string(home.join("ajustes.ini")).unwrap(), "padrao");
        fs::write(home.join("save"), "meu").unwrap();
        fs::write(home.join("ajustes.ini"), "meus").unwrap();
        assert_eq!(follow(&recomp, &root, Some(&chosen), "1", false).unwrap(), Outcome::Current);
        assert_eq!(follow(&recomp, &root, Some(&chosen), "2", false).unwrap(), Outcome::Done);
        assert_eq!(fs::read_to_string(home.join("save")).unwrap(), "meu");
        assert_eq!(fs::read_to_string(home.join("ajustes.ini")).unwrap(), "meus");
    }

    #[test]
    fn atualizar_usa_a_copia_guardada() {
        let dir = tempfile::tempdir().unwrap();
        let chosen = dir.path().join("jogo");
        fs::create_dir(&chosen).unwrap();
        let recomp = recomp(
            r#"{ "steps": [
                { "do": "download", "package": "Win64" },
                { "do": "settings", "file": "ajustes.json", "set": { "pasta": "{jogo}" } },
                { "do": "run", "program": "extrai.exe", "args": ["/c", "copy extrai.exe pronto.exe"],
                  "again": ["/c", "echo de novo> vez.txt"] }
            ], "folder": ["eboot.bin"], "program": "pronto.exe" }"#,
        );
        let error = follow(&recomp, dir.path(), Some(&chosen), "1", false).unwrap_err();
        assert!(error.to_string().contains("eboot.bin") && !recomp.dir(dir.path()).exists(), "recusa antes de baixar");
        fs::write(chosen.join("eboot.bin"), "a").unwrap();
        assert_eq!(follow(&recomp, dir.path(), Some(&chosen), "1", false).unwrap(), Outcome::Done);
        let home = recomp.dir(dir.path());
        assert!(
            fs::read_to_string(home.join("ajustes.json")).unwrap().contains("pasta") && !home.join("vez.txt").exists()
        );
        assert_eq!(follow(&recomp, dir.path(), None, "2", false).unwrap(), Outcome::Done);
        assert!(home.join("vez.txt").exists());
        // Uma receita antiga só baixava: a mesma versão ainda precisa ser montada.
        Installed { version: "2".into(), program: "abre.exe".into() }.save(&home).unwrap();
        assert_eq!(follow(&recomp, dir.path(), Some(&chosen), "2", false).unwrap(), Outcome::Done);
        assert_eq!(recomp.installed(dir.path()).unwrap().program, Path::new("pronto.exe"));
    }

    #[test]
    fn passo_que_falha_nao_conta_como_instalado() {
        let dir = tempfile::tempdir().unwrap();
        let recomp = recomp(
            r#"{ "steps": [
                { "do": "download", "package": "Win64" },
                { "do": "run", "program": "extrai.exe", "args": ["/c", "echo disco errado& exit 3"] }
            ], "program": "abre.exe" }"#,
        );
        assert!(follow(&recomp, dir.path(), None, "1", false).unwrap_err().to_string().contains(programs::LOG));
        assert!(recomp.installed(dir.path()).is_none());
        assert!(fs::read_to_string(recomp.dir(dir.path()).join(programs::LOG)).unwrap().contains("disco errado"));
        assert_eq!(fs::read_dir(recomp.dir(dir.path())).unwrap().count(), 1, "só o registro fica");
        assert!(follow(&recomp, dir.path(), None, "1", false).is_err());
        assert_eq!(fs::read_dir(recomp.dir(dir.path())).unwrap().count(), 1, "e a nova tentativa também limpa");
        // O que já estava na pasta não é desta instalação.
        fs::write(recomp.dir(dir.path()).join("save.bin"), "meu").unwrap();
        assert!(follow(&recomp, dir.path(), None, "1", false).is_err());
        assert!(recomp.dir(dir.path()).join("save.bin").is_file());
    }

    #[test]
    fn cancelar_nao_deixa_nada() {
        let dir = tempfile::tempdir().unwrap();
        let recomp = recomp(r#"{ "steps": [{ "do": "download", "package": "Win64" }], "program": "abre.exe" }"#);
        assert_eq!(follow(&recomp, dir.path(), None, "1", true).unwrap(), Outcome::Cancelled);
        assert!(fs::read_dir(dir.path()).unwrap().next().is_none());
        let command = ["/c".to_string(), "ping -n 30 127.0.0.1".into()];
        let cmd = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/cmd.exe");
        fs::copy(cmd, dir.path().join("extrai.exe")).unwrap();
        let started = std::time::Instant::now();
        assert!(!programs::run(dir.path(), "extrai.exe", &command, None, &AtomicBool::new(true)).unwrap());
        assert!(started.elapsed().as_secs() < 10, "o ping levaria 30 segundos");
    }

    #[test]
    fn espera_o_instalador_do_projeto() {
        let dir = tempfile::tempdir().unwrap();
        // Sem o jogo na pasta sugerida, não conta como instalado. O `where` abre, reclama e fecha sozinho.
        let into = "infinity-pasta-que-nao-existe";
        let recomp = recomp(&format!(
            r#"{{ "steps": [{{ "do": "setup", "package": "Setup", "into": "{into}" }}], "program": "jogo.exe" }}"#
        ));
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let data = fs::read(system.join("where.exe")).unwrap();
        let find = |wanted: &Wanted| {
            assert_eq!((wanted.part, wanted.end), ("Setup", ".exe"));
            let sha256 = Some(sha256(&data));
            Ok(Package { version: "1".into(), file: "x.exe".into(), url: serve(data.clone()), sha256 })
        };
        let mut phases = Vec::new();
        let recipe = recomp.install.as_ref().unwrap();
        let result = recomp.follow(
            recipe,
            dir.path(),
            None,
            &AtomicBool::new(false),
            &mut |download| phases.push(download.phase),
            &find,
        );
        assert!(result.unwrap_err().to_string().contains(into));
        assert_eq!(phases.last(), Some(&Phase::Guided));
        assert!(recomp.dir(dir.path()).join(SETUP).is_file() && recomp.installed(dir.path()).is_none());
    }

    /// O PowerShell é o caminho do Ratchet & Clank, com espaço e `&` no nome do disco.
    #[test]
    fn roda_script_com_nome_dificil() {
        let dir = tempfile::tempdir().unwrap();
        let script = "param([string]$Iso, [switch]$Console)\nif ($Console) { Set-Content -LiteralPath saida.txt $Iso }";
        fs::write(dir.path().join("setup.ps1"), script).unwrap();
        let iso = r"D:\Meus jogos\Ratchet & Clank (Europe) (En,Fr) 100%.iso";
        let args = ["-Console".into(), "-Iso".into(), iso.into()];
        assert!(programs::run(dir.path(), "setup.ps1", &args, None, &AtomicBool::new(false)).unwrap());
        assert_eq!(fs::read_to_string(dir.path().join("saida.txt")).unwrap().trim(), iso);
        fs::write(dir.path().join("setup.ps1"), "exit 1").unwrap();
        assert!(programs::run(dir.path(), "setup.ps1", &[], None, &AtomicBool::new(false)).is_err());
    }

    /// Instala os projetos de `INFINITY_RECOMPS`, separados por vírgula, na pasta de `INFINITY_RECOMPS_DIR`. Os que pedem
    /// a cópia do jogo usam a de `INFINITY_RECOMPS_COPY`.
    #[test]
    #[ignore = "baixa os pacotes de verdade"]
    fn instala_de_verdade() {
        let root = PathBuf::from(std::env::var_os("INFINITY_RECOMPS_DIR").expect("diga a pasta"));
        let copy = std::env::var_os("INFINITY_RECOMPS_COPY").map(PathBuf::from);
        for id in std::env::var("INFINITY_RECOMPS").expect("diga os projetos").split(',') {
            let recomp = all().iter().find(|recomp| recomp.id == id).expect("projeto do catálogo");
            let outcome = recomp.install(&root, copy.as_deref(), &AtomicBool::new(false), &mut |_| {}).unwrap();
            println!("{id}: {outcome:?}, {}", recomp.installed(&root).unwrap().version);
        }
    }

    /// Consulta os projetos de `INFINITY_RECOMPS`, separados por vírgula, sem baixar os pacotes; `todos` confere o
    /// catálogo inteiro. O GitHub só aceita 60 consultas por hora, e o Infinity aberto neste PC usa a mesma cota.
    #[test]
    #[ignore = "precisa de internet"]
    fn as_receitas_acham_o_pacote() {
        let wanted = std::env::var("INFINITY_RECOMPS").expect("diga os projetos, ou `todos`");
        let asked = |recomp: &&Recomp| wanted == "todos" || wanted.split(',').any(|id| id == recomp.id);
        // Quem divide o programa com outro tem a mesma receita.
        for recomp in all().iter().filter(asked).filter(|recomp| recomp.shares.is_none()) {
            let Some(recipe) = &recomp.install else { continue };
            let repository = recomp.page.strip_prefix("https://github.com/").unwrap();
            for step in &recipe.steps {
                let wanted = match step {
                    Step::Download { package, sha256, beta, .. } => {
                        Wanted { part: package, end: ".zip", sha256: sha256.as_deref(), beta: *beta }
                    }
                    Step::Setup { package, .. } => Wanted { part: package, end: ".exe", sha256: None, beta: false },
                    Step::Copy { .. } | Step::Settings { .. } | Step::Run { .. } => continue,
                };
                let found = release::github(repository, &wanted).unwrap();
                println!("{}: {:?}", recomp.game, found.map(|found| (found.version, found.file)));
            }
        }
    }
}
