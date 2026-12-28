//! Quem desenha em cada quadro, e até quando.
//!
//! O módulo não pode segurar nada além do que o jogo segura: um DirectX que o jogo soltou e nós não deixa a placa de
//! vídeo presa por segundos quando ele fecha. Por isso cada tela leva um recado nosso, que o DirectX destrói junto com
//! ela, e é ele que solta tudo.
use crate::{
    d3d11::Eleven,
    d3d12::Twelve,
    hook::queue_of,
    link::{self, Picture},
};
use std::{
    ffi::c_void,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::E_FAIL,
        Graphics::{Direct3D11::ID3D11Device, Direct3D12::ID3D12Device, Dxgi::IDXGISwapChain},
    },
    core::{GUID, IUnknown, IUnknown_Vtbl, Interface, Result, implement, interface},
};

/// Uma tela que ficou este tempo parada dá lugar a outra do mesmo jogo.
const IDLE: Duration = Duration::from_secs(1);
/// Quadros seguidos com erro até o contador desistir, em vez de pesar em cada um.
const FAILURES: u32 = 120;
/// Menor que isto é uma janela de apoio, não o jogo.
const SMALLEST: (u32, u32) = (320, 200);

enum Painter {
    Eleven(Eleven),
    Twelve(Box<Twelve>),
}

#[derive(Default)]
struct Stage {
    picture: Picture,
    painter: Option<Painter>,
    /// O endereço da tela que recebe o contador, só para reconhecê-la, e quando ela mostrou algo pela última vez.
    chain: usize,
    last: Option<Instant>,
    failures: u32,
}

// Os objetos do DirectX só são usados com a trava fechada.
unsafe impl Send for Stage {}

static STAGE: Mutex<Option<Stage>> = Mutex::new(None);

fn stage() -> MutexGuard<'static, Option<Stage>> {
    STAGE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// O recado que vai com a tela. Não faz nada além de sumir com ela.
#[interface("5b1c4c0e-7a53-4f0b-9d5e-1f6c3a2e8d47")]
unsafe trait INote: IUnknown {}

#[implement(INote)]
struct Note {
    chain: usize,
}

impl INote_Impl for Note_Impl {}

impl Drop for Note {
    fn drop(&mut self) {
        let mut stage = stage();
        if let Some(stage) = stage.as_mut().filter(|stage| stage.chain == self.chain) {
            (stage.painter, stage.chain, stage.last) = (None, 0, None);
        }
    }
}

/// Deixa o recado, uma vez só por tela: trocá-lo destruiria o anterior com a trava fechada.
fn leave_note(chain: &IDXGISwapChain) -> Result<()> {
    const PLACE: GUID = INote::IID;
    let mut size = size_of::<*const c_void>() as u32;
    let mut found: Option<IUnknown> = None;
    unsafe {
        if chain.GetPrivateData(&PLACE, &mut size, (&raw mut found).cast()).is_ok() && found.is_some() {
            return Ok(());
        }
        let note: IUnknown = Note { chain: chain.as_raw() as usize }.into();
        chain.SetPrivateDataInterface(&PLACE, &note)
    }
}

/// Um quadro pronto, antes de ir para o monitor.
pub fn draw(raw: *mut c_void) {
    let Some(link) = link::get() else { return };
    let Some(chain) = (unsafe { IDXGISwapChain::from_raw_borrowed(&raw) }) else { return };
    // Ocupada por outra thread: este quadro sai sem o contador.
    let Ok(mut stage) = STAGE.try_lock() else { return };
    let stage = stage.get_or_insert_default();
    let Ok(screen) = (unsafe { chain.GetDesc() }) else { return };
    let (width, height) = (screen.BufferDesc.Width, screen.BufferDesc.Height);
    if width < SMALLEST.0 || height < SMALLEST.1 {
        return;
    }
    if stage.chain != raw as usize {
        if stage.last.is_some_and(|last| last.elapsed() < IDLE) || leave_note(chain).is_err() {
            return;
        }
        (stage.chain, stage.painter, stage.failures) = (raw as usize, None, 0);
    }
    stage.last = Some(Instant::now());
    link.frame();
    link.seen(height);
    if stage.failures > FAILURES || !link.refresh(&mut stage.picture) {
        return;
    }
    match paint(stage, chain) {
        Ok(()) => {
            stage.failures = 0;
            link.drew();
        }
        Err(_) => {
            stage.failures += 1;
            stage.painter = None;
        }
    }
}

fn paint(stage: &mut Stage, chain: &IDXGISwapChain) -> Result<()> {
    if let Ok(device) = unsafe { chain.GetDevice::<ID3D11Device>() } {
        if !matches!(&stage.painter, Some(Painter::Eleven(painter)) if painter.is_for(&device)) {
            stage.painter = Some(Painter::Eleven(Eleven::new(device)?));
        }
    } else {
        let device: ID3D12Device = unsafe { chain.GetDevice() }?;
        let queue = queue_of(chain).ok_or(E_FAIL)?;
        if !matches!(&stage.painter, Some(Painter::Twelve(painter)) if painter.is_for(&device, &queue)) {
            stage.painter = Some(Painter::Twelve(Box::new(Twelve::new(device, queue)?)));
        }
    }
    match &mut stage.painter {
        Some(Painter::Eleven(painter)) => painter.draw(chain, &stage.picture),
        Some(Painter::Twelve(painter)) => painter.draw(chain, &stage.picture),
        None => Err(E_FAIL.into()),
    }
}

/// Dois ponteiros para o mesmo objeto.
pub fn same(a: &impl Interface, b: &impl Interface) -> bool {
    match (a.cast::<IUnknown>(), b.cast::<IUnknown>()) {
        (Ok(a), Ok(b)) => a.as_raw() == b.as_raw(),
        _ => false,
    }
}
