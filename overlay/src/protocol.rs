//! A memória dividida entre o Infinity e o módulo que está dentro do jogo. O app compila este mesmo arquivo.
//!
//! O app manda uma imagem pronta e o canto; o jogo devolve os horários dos quadros e em que ponto está. Só há números
//! simples e nenhum endereço: um lado nunca confia no outro para ler memória.
use std::sync::atomic::{AtomicI64, AtomicU32, AtomicU64};

/// Muda junto com o desenho desta estrutura: um módulo antigo não conversa com um app novo.
pub const VERSION: u32 = 1;
/// Horários guardados. O app lê uma vez por segundo, e nenhum jogo passa disso em alguns segundos.
pub const RING: usize = 4096;
pub const MAX_WIDTH: usize = 1024;
pub const MAX_HEIGHT: usize = 1280;
/// Sem notícia do app por este tempo, em milissegundos, nada é desenhado: ele fechou.
pub const SILENCE: u64 = 5000;

/// O módulo está esperando o jogo começar a desenhar.
pub const WAITING: u32 = 1;
/// Achou por onde o jogo desenha.
pub const HOOKED: u32 = 2;
/// O jogo desenha de um jeito que o módulo não conhece.
pub const FAILED: u32 = 3;

#[repr(C)]
pub struct Shared {
    pub version: AtomicU32,
    /// Do módulo para o app: um dos estados acima.
    pub state: AtomicU32,
    /// Quando o app mandou algo pela última vez, em milissegundos desde que o PC ligou.
    pub beat: AtomicU64,
    /// Ímpar enquanto o app escreve a imagem.
    pub turn: AtomicU32,
    /// Em cima à esquerda, em cima à direita, embaixo à esquerda e embaixo à direita, de 0 a 3.
    pub corner: AtomicU32,
    /// Zero esconde.
    pub width: AtomicU32,
    pub height: AtomicU32,
    pub gap: AtomicU32,
    /// Tamanho da imagem do jogo, para o texto sair na medida.
    pub screen_height: AtomicU32,
    /// Quantos quadros já saíram com o contador por cima.
    pub drawn: AtomicU32,
    /// Quantos horários já foram escritos em `times`, que dá a volta. Em unidades de 100 ns.
    pub head: AtomicU32,
    pub times: [AtomicI64; RING],
    /// Vermelho, verde, azul e opacidade em um `u32`, com as cores já multiplicadas por ela.
    pub pixels: [AtomicU32; MAX_WIDTH * MAX_HEIGHT],
}

// O app é de 64 bits e o jogo pode ser de 32: os dois precisam ver a mesma estrutura.
const _: () = assert!(size_of::<Shared>() == 48 + RING * 8 + MAX_WIDTH * MAX_HEIGHT * 4);

pub fn name(pid: u32) -> String {
    format!("Local\\InfinityOverlay-{pid}")
}
