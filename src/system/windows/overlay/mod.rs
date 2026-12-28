//! Põe o módulo dentro do jogo e troca com ele uma área de memória.
mod loader;
mod picture;
#[allow(dead_code, reason = "algumas constantes só servem ao lado do jogo")]
#[path = "../../../../overlay/src/protocol.rs"]
mod protocol;

use super::wide;
use crate::{
    system::overlay::{Line, Status},
    t,
};
use anyhow::{Context, Result, bail};
use loader::{Bits, Target};
use picture::Picture;
use protocol::{FAILED, RING, Shared, VERSION};
use std::{
    io::Error,
    path::PathBuf,
    ptr,
    sync::atomic::{Ordering::*, fence},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
    System::{
        Memory::{
            CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE,
            UnmapViewOfFile,
        },
        SystemInformation::GetTickCount64,
    },
};

/// Distância do canto, em unidades de 1080p.
const GAP: f32 = 24.;

/// O módulo tem de ser do mesmo tipo que o jogo.
fn name(bits: Bits) -> &'static str {
    match bits {
        Bits::New64 => "infinity_overlay.dll",
        Bits::Old32 => "infinity_overlay32.dll",
    }
}

fn module(bits: Bits) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    // Os testes rodam de uma pasta mais funda que a do app.
    let depth = if cfg!(test) { 8 } else { 1 };
    exe.ancestors().skip(1).take(depth).map(|folder| folder.join(name(bits))).find(|path| path.is_file())
}

pub fn is_available() -> bool {
    module(Bits::New64).is_some()
}

/// Fecha o handle ao sair, por qualquer caminho.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub struct Overlay {
    shared: *const Shared,
    _mapping: Owned,
    drawn: u32,
    read: u32,
}

// A memória só tem números atômicos, e dura tanto quanto este valor.
unsafe impl Send for Overlay {}
unsafe impl Sync for Overlay {}

impl Overlay {
    pub fn enter(pid: u32) -> Result<Self> {
        let target = Target::open(pid)?;
        let missing = || t!("falta o arquivo {file} ao lado do Infinity", file = name(target.bits));
        let module = module(target.bits).with_context(missing)?;
        let overlay = Self::prepare(pid)?;
        target.load(module)?;
        Ok(overlay)
    }

    fn prepare(pid: u32) -> Result<Self> {
        let name = wide(protocol::name(pid));
        let size = size_of::<Shared>() as u32;
        unsafe {
            let mapping = CreateFileMappingW(INVALID_HANDLE_VALUE, ptr::null(), PAGE_READWRITE, 0, size, name.as_ptr());
            if mapping.is_null() {
                bail!(t!("o Windows não reservou a memória do contador: {problem}", problem = Error::last_os_error()));
            }
            let mapping = Owned(mapping);
            let view = MapViewOfFile(mapping.0, FILE_MAP_ALL_ACCESS, 0, 0, size as usize);
            if view.Value.is_null() {
                bail!(t!("o Windows não abriu a memória do contador: {problem}", problem = Error::last_os_error()));
            }
            let mut overlay = Self { shared: view.Value.cast(), _mapping: mapping, drawn: 0, read: 0 };
            // O módulo fica no jogo até ele fechar. Se o Infinity foi reaberto no meio, a memória é a mesma de antes.
            let found = overlay.shared().version.swap(VERSION, AcqRel);
            if found != 0 && found != VERSION {
                overlay.shared().version.store(found, Release);
                bail!(t!("o jogo está com o contador de outra versão do Infinity; feche e abra o jogo"));
            }
            overlay.drawn = overlay.shared().drawn.load(Relaxed);
            overlay.read = overlay.shared().head.load(Acquire);
            overlay.beat();
            Ok(overlay)
        }
    }

    fn shared(&self) -> &Shared {
        unsafe { &*self.shared }
    }

    fn beat(&self) {
        self.shared().beat.store(unsafe { GetTickCount64() }, Relaxed);
    }

    pub fn status(&mut self) -> Status {
        self.beat();
        let drawn = self.shared().drawn.load(Relaxed);
        if std::mem::replace(&mut self.drawn, drawn) != drawn {
            return Status::Drawing;
        }
        if self.shared().state.load(Acquire) == FAILED { Status::Failed } else { Status::Waiting }
    }

    pub fn frames(&mut self) -> Vec<i64> {
        let head = self.shared().head.load(Acquire);
        let count = head.wrapping_sub(self.read).min(RING as u32);
        self.read = head;
        let times = &self.shared().times;
        (0..count).rev().map(|back| times[head.wrapping_sub(back + 1) as usize % RING].load(Relaxed)).collect()
    }

    pub fn show(&self, lines: &[Line], width: f32, right: bool, bottom: bool) {
        self.beat();
        let height = self.shared().screen_height.load(Relaxed);
        if height == 0 {
            return;
        }
        let factor = (height as f32 / 1080.).clamp(0.6, 2.4);
        if let Some(picture) = picture::draw(lines, width, factor) {
            let corner = u32::from(right) | u32::from(bottom) << 1;
            self.write(&picture, corner, (GAP * factor) as u32);
        }
    }

    pub fn hide(&self) {
        self.write(&Picture::default(), 0, 0);
    }

    fn write(&self, picture: &Picture, corner: u32, gap: u32) {
        let shared = self.shared();
        // Ímpar mesmo que um Infinity anterior tenha fechado no meio de uma escrita.
        let turn = shared.turn.load(Relaxed) | 1;
        shared.turn.store(turn, Relaxed);
        fence(Release);
        shared.width.store(picture.width, Relaxed);
        shared.height.store(picture.height, Relaxed);
        shared.corner.store(corner, Relaxed);
        shared.gap.store(gap, Relaxed);
        for (slot, pixel) in shared.pixels.iter().zip(&picture.pixels) {
            slot.store(*pixel, Relaxed);
        }
        shared.turn.store(turn.wrapping_add(1), Release);
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.hide();
        unsafe { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.shared.cast_mut().cast() }) };
    }
}
