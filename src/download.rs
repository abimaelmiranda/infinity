//! Andamento de um download, igual para todas as lojas.
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    /// A loja ainda não sabe o tamanho.
    #[default]
    Preparing,
    Downloading,
    /// Pausado na loja ou sem conexão.
    Stopped,
    Finishing,
    /// Montando o programa a partir do arquivo do jogo.
    Building,
    /// O instalador do projeto está aberto, à espera da pessoa.
    Guided,
    /// Esperando outro download terminar.
    Queued,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Download {
    pub phase: Phase,
    /// De 0 a 1.
    pub fraction: f32,
    /// Bytes a baixar; zero enquanto não se sabe.
    pub total: u64,
    /// Bytes por segundo; zero enquanto não dá para medir.
    pub speed: u64,
}

impl Download {
    pub fn done(&self) -> u64 {
        (self.total as f64 * self.fraction as f64) as u64
    }

    pub fn remaining(&self) -> Option<Duration> {
        (self.speed > 0).then(|| Duration::from_secs((self.total - self.done().min(self.total)) / self.speed))
    }
}
