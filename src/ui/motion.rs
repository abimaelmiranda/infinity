//! Posições que deslizam até o alvo e o fundo que troca com a seleção.
use gpui::{Bounds, Pixels, ScrollHandle};
use std::{cell::Cell, path::PathBuf, rc::Rc, time::Instant};

pub struct Motion {
    pub list: f32,
    /// Posição das abas nos layouts que as desenham.
    pub tabs: f32,
    /// Posição do carrossel de arte.
    pub art: f32,
    /// Rolagem da descrição na tela de detalhes.
    pub page: ScrollHandle,
    /// Onde está a imagem do jogo em foco, de onde a transição parte.
    pub spot: Rc<Cell<Option<Bounds<Pixels>>>>,
    last_frame: Instant,
}

impl Motion {
    pub fn new() -> Self {
        Self { list: 0., tabs: 0., art: 0., page: ScrollHandle::new(), spot: Rc::default(), last_frame: Instant::now() }
    }

    /// Segundos desde o quadro anterior. Depois de uma pausa conta só um quadro, para nada saltar.
    pub fn elapsed(&mut self) -> f32 {
        let elapsed = self.last_frame.elapsed().as_secs_f32().min(1. / 30.);
        self.last_frame = Instant::now();
        elapsed
    }
}

/// Anda um pedaço até o alvo; devolve se ainda falta caminho.
pub fn approach(value: &mut f32, target: f32, elapsed: f32) -> bool {
    let distance = target - *value;
    if distance.abs() < 0.002 {
        *value = target;
        return false;
    }
    *value += distance * (1. - (-elapsed * 15.).exp());
    true
}

#[derive(Default)]
pub struct Backdrop {
    pub current: Option<PathBuf>,
    /// O que está saindo de cena.
    pub previous: Option<PathBuf>,
    /// Cada troca tem um número novo, que dispara a animação.
    pub swaps: usize,
}

impl Backdrop {
    pub fn swap(&mut self, image: Option<PathBuf>) {
        self.previous = std::mem::replace(&mut self.current, image);
        self.swaps += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::approach;

    #[test]
    fn chega_ao_alvo_e_para() {
        let mut value = 0.;
        let frames = (0..200).take_while(|_| approach(&mut value, 3., 1. / 60.)).count();
        assert!(value == 3. && frames < 60);
    }
}
