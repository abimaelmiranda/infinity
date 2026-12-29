//! Entende o que o Legendary escreve no terminal: andamento e erros.
use crate::{
    download::{Download, Phase},
    language::translate,
    later,
};

const MIB: f64 = 1024. * 1024.;

#[derive(Default)]
pub(super) struct Progress {
    pub(super) download: Download,
}

impl Progress {
    /// Lê uma linha do Legendary; `true` quando ela muda o andamento.
    pub(super) fn read(&mut self, line: &str) -> bool {
        let number = |label: &str| -> Option<f64> {
            let rest = line.split_once(label)?.1.trim_start_matches([' ', '\t', '-']);
            rest.split([' ', '%']).next()?.parse().ok()
        };
        if let Some(size) = number("Download size:") {
            self.download.total = (size * MIB) as u64;
        } else if let Some(percent) = number("= Progress:") {
            self.download.fraction = (percent / 100.).clamp(0., 1.) as f32;
            self.download.phase = if percent >= 99.9 { Phase::Finishing } else { Phase::Downloading };
        } else if let Some(speed) = number("+ Download\t") {
            self.download.speed = (speed * MIB) as u64;
        } else {
            return false;
        }
        true
    }
}

/// Texto do erro, quando a linha é um.
pub(super) fn failure(line: &str) -> Option<&str> {
    [" ERROR: ", " CRITICAL: ", " ! Failure: "].iter().find_map(|mark| Some(line.split_once(mark)?.1.trim()))
}

pub(super) fn explain(problem: &str) -> String {
    let known = [
        ("third-party store", later!("este jogo é instalado por outra loja, como Ubisoft ou EA")),
        ("Login failed", later!("a Epic não aceitou a sessão: conecte a conta de novo")),
        ("enough available disk space", later!("não há espaço livre suficiente nesse disco")),
        ("No write access", later!("o sistema não permite gravar nessa pasta")),
        ("in list of available games", later!("a Epic não oferece o download deste jogo nesta conta")),
    ];
    let translated = known.iter().find(|(text, _)| problem.contains(text)).map(|(_, text)| translate(text).to_string());
    translated.unwrap_or_else(|| problem.to_string())
}
