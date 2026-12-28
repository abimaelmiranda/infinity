//! O contador desenhado dentro do jogo, por um módulo que entra nele. A janela por cima não depende disto.
//!
//! Ele aparece em tela cheia exclusiva e vê cada quadro sem permissão nenhuma, mas é código em um programa alheio: só
//! entra quando a pessoa escolhe, e não se esconde de ninguém. No Linux, o caminho é o MangoHud.
use super::os;
use anyhow::Result;

pub struct Line {
    pub label: String,
    pub value: String,
    /// Quente demais: em vermelho.
    pub hot: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    /// O jogo ainda não começou a desenhar.
    Waiting,
    /// O contador saiu em algum quadro desde a última pergunta.
    Drawing,
    /// O jogo desenha de um jeito que o módulo não conhece.
    Failed,
}

/// Se este PC tem o módulo ao lado do app.
pub fn is_available() -> bool {
    os::overlay::is_available()
}

/// O contador em um jogo. Some quando este valor some.
pub struct Overlay(os::overlay::Overlay);

impl Overlay {
    /// Entra no processo. Pode levar alguns segundos: use em uma thread própria.
    pub fn enter(pid: u32) -> Result<Self> {
        os::overlay::Overlay::enter(pid).map(Self)
    }

    pub fn status(&mut self) -> Status {
        self.0.status()
    }

    /// Horários dos quadros desde a última pergunta, em unidades de 100 ns.
    pub fn frames(&mut self) -> Vec<i64> {
        self.0.frames()
    }

    /// `width` é em unidades de 1080p; `right` e `bottom` dizem o canto.
    pub fn show(&self, lines: &[Line], width: f32, right: bool, bottom: bool) {
        self.0.show(lines, width, right, bottom);
    }

    pub fn hide(&self) {
        self.0.hide();
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::{
        process::Command,
        thread::sleep,
        time::{Duration, Instant},
    };

    /// Rode `tools/modulo.ps1` antes. Abre uma janela por alguns segundos para cada DirectX.
    #[test]
    #[ignore = "abre janelas de verdade e precisa do módulo compilado"]
    fn desenha_em_cada_directx() {
        let exe = std::env::current_exe().unwrap();
        let find = |folder: &str| {
            let mut places = exe.ancestors().map(|above| above.join(folder).join("examples").join("quadros.exe"));
            places.find(|path| path.is_file()).expect("rode tools/modulo.ps1 antes")
        };
        // `QUADROS=12 simulada` roda só esse, no processador; `QUADROS=9 32`, só esse, em 32 bits.
        let only = std::env::var("QUADROS").ok();
        let versions = only.as_deref().map_or(vec!["11", "12", "9 32", "11 32", "12 32"], |only| vec![only]);
        for version in versions {
            let game = find(if version.contains("32") { "i686-pc-windows-msvc/debug" } else { "debug" });
            let mut words = version.split(' ');
            let mut child = Command::new(game).arg(words.next().unwrap()).arg("6").args(words).spawn().unwrap();
            sleep(Duration::from_secs(1));
            let mut overlay = Overlay::enter(child.id()).unwrap();
            let started = Instant::now();
            let (mut drew, mut frames, mut again) = (0, 0, false);
            while child.try_wait().unwrap().is_none() {
                // Como se o Infinity fosse fechado e aberto com o jogo rodando: a contagem não pode trazer quadros velhos.
                if !again && started.elapsed().as_secs() >= 2 {
                    again = true;
                    drop(overlay);
                    overlay = Overlay::enter(child.id()).unwrap();
                    assert!(overlay.frames().len() < 60);
                }
                let value = format!("{}", started.elapsed().as_millis());
                overlay.show(&[Line { label: "FPS".into(), value, hot: false }], 170., true, false);
                sleep(Duration::from_millis(250));
                drew += usize::from(overlay.status() == Status::Drawing);
                frames += overlay.frames().len();
                assert!(started.elapsed().as_secs() < 30);
            }
            assert!(child.wait().unwrap().success(), "o jogo caiu com o contador no DirectX {version}");
            assert!(drew > 10 && frames > 100, "DirectX {version}: {drew} desenhos, {frames} quadros");
        }
    }
}
