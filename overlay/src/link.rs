//! O lado do jogo da memória dividida.
use crate::protocol::{self, MAX_HEIGHT, MAX_WIDTH, RING, SILENCE, Shared};
use std::sync::{
    OnceLock,
    atomic::{Ordering::*, fence},
};
use windows::{
    Win32::System::{
        Memory::{FILE_MAP_ALL_ACCESS, MapViewOfFile, OpenFileMappingW},
        Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
        SystemInformation::GetTickCount64,
        Threading::GetCurrentProcessId,
    },
    core::HSTRING,
};

pub struct Link(&'static Shared);

/// A imagem do contador, copiada para que o app possa escrever a próxima.
#[derive(Default)]
pub struct Picture {
    /// O número da imagem na memória dividida; muda a cada uma.
    pub turn: u32,
    pub width: u32,
    pub height: u32,
    pub corner: u32,
    pub gap: u32,
    pub pixels: Vec<u32>,
}

impl Picture {
    /// Largura e altura em um número só, como o shader espera.
    pub fn size(&self) -> u32 {
        self.width | self.height << 16
    }

    /// O canto de cima e da esquerda, em uma imagem deste tamanho. `None` se não couber.
    pub fn origin(&self, width: u32, height: u32) -> Option<(u32, u32)> {
        let left = width.checked_sub(self.width + self.gap)?;
        let top = height.checked_sub(self.height + self.gap)?;
        let x = if self.corner & 1 == 0 { self.gap.min(left) } else { left };
        let y = if self.corner & 2 == 0 { self.gap.min(top) } else { top };
        Some((x, y))
    }
}

static LINK: OnceLock<Link> = OnceLock::new();

pub fn get() -> Option<&'static Link> {
    LINK.get()
}

/// `None` se ninguém preparou a memória: o módulo não foi posto aqui pelo Infinity.
pub fn open() -> Option<&'static Link> {
    let name = HSTRING::from(protocol::name(unsafe { GetCurrentProcessId() }));
    // Fica aberta enquanto o jogo viver.
    let view = unsafe {
        let mapping = OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, false, &name).ok()?;
        MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, size_of::<Shared>())
    };
    let shared = unsafe { view.Value.cast::<Shared>().as_ref() }?;
    (shared.version.load(Acquire) == protocol::VERSION).then(|| LINK.get_or_init(|| Link(shared)))
}

fn now() -> i64 {
    let (mut count, mut frequency) = (0, 0);
    unsafe {
        _ = QueryPerformanceCounter(&mut count);
        _ = QueryPerformanceFrequency(&mut frequency);
    }
    (i128::from(count) * 10_000_000 / i128::from(frequency.max(1))) as i64
}

impl Link {
    pub fn set_state(&self, state: u32) {
        self.0.state.store(state, Release);
    }

    pub fn frame(&self) {
        let head = self.0.head.load(Relaxed);
        self.0.times[head as usize % RING].store(now(), Relaxed);
        self.0.head.store(head.wrapping_add(1), Release);
    }

    pub fn drew(&self) {
        self.0.drawn.fetch_add(1, Relaxed);
    }

    /// Diz o tamanho mesmo antes de haver o que desenhar: o app precisa dele para fazer a primeira imagem.
    pub fn seen(&self, height: u32) {
        self.0.screen_height.store(height, Relaxed);
    }

    /// Atualiza a imagem, se chegou uma nova. Falso quando não há nada para mostrar.
    pub fn refresh(&self, picture: &mut Picture) -> bool {
        let shared = self.0;
        if unsafe { GetTickCount64() }.saturating_sub(shared.beat.load(Relaxed)) > SILENCE {
            return false;
        }
        let turn = shared.turn.load(Acquire);
        if turn != picture.turn && turn & 1 == 0 {
            let (width, height) = (shared.width.load(Relaxed), shared.height.load(Relaxed));
            if width as usize > MAX_WIDTH || height as usize > MAX_HEIGHT {
                return false;
            }
            let count = (width * height) as usize;
            let pixels = shared.pixels[..count].iter().map(|pixel| pixel.load(Relaxed)).collect();
            let (corner, gap) = (shared.corner.load(Relaxed), shared.gap.load(Relaxed).min(1000));
            fence(Acquire);
            // Se o app começou outra no meio, fica a anterior até o próximo quadro.
            if shared.turn.load(Relaxed) == turn {
                *picture = Picture { turn, width, height, corner, gap, pixels };
            }
        }
        picture.width > 0 && picture.height > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fica_no_canto_certo_e_so_quando_cabe() {
        let at = |corner| Picture { width: 100, height: 40, gap: 10, corner, ..Default::default() }.origin(800, 600);
        assert_eq!([at(0), at(1)], [Some((10, 10)), Some((690, 10))]);
        assert_eq!([at(2), at(3)], [Some((10, 550)), Some((690, 550))]);
        let large = Picture { width: 900, height: 40, ..Default::default() };
        assert_eq!(large.origin(800, 600), None);
        assert_eq!(large.size(), 900 | 40 << 16);
    }
}
