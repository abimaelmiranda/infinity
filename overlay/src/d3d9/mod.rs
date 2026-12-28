//! O quadro pronto no DirectX 9, e no 8 quando o jogo usa um conversor para o 9.
//!
//! Aqui cada jogo tem a sua tabela de endereços, então trocar o da nossa não adianta: o desvio fica no começo da função,
//! que é a mesma para todos. Só em 32 bits, que é como quase todo jogo dessa época foi feito.
mod detour;
mod paint;

use crate::hook::{Hidden, around, function};
use detour::Detour;
use std::{ffi::c_void, sync::OnceLock};
use windows::{
    Win32::{
        Foundation::E_FAIL,
        Graphics::Direct3D9::{
            D3D_SDK_VERSION, D3DCREATE_SOFTWARE_VERTEXPROCESSING, D3DDEVTYPE_NULLREF, D3DPRESENT_PARAMETERS,
            D3DSWAPEFFECT_DISCARD, IDirect3D9, IDirect3D9Ex, IDirect3DDevice9, IDirect3DDevice9Ex,
        },
    },
    core::{HRESULT, Interface, Result, s, w},
};

/// Lugar de cada chamada na tabela do DirectX 9.
const PRESENT: usize = 17;
const PRESENT_EX: usize = 121;

type Present =
    unsafe extern "system" fn(*mut c_void, *const c_void, *const c_void, *const c_void, *const c_void) -> HRESULT;
type PresentEx =
    unsafe extern "system" fn(*mut c_void, *const c_void, *const c_void, *const c_void, *const c_void, u32) -> HRESULT;

static PLAIN: OnceLock<Detour> = OnceLock::new();
static EXTENDED: OnceLock<Detour> = OnceLock::new();

/// Acha as duas funções com um dispositivo que não usa a placa de vídeo, e se põe no caminho delas.
pub fn hook() -> Result<()> {
    let window = Hidden::new()?;
    let flags = D3DCREATE_SOFTWARE_VERTEXPROCESSING as u32;
    let wanted = || D3DPRESENT_PARAMETERS {
        BackBufferWidth: 8,
        BackBufferHeight: 8,
        Windowed: true.into(),
        SwapEffect: D3DSWAPEFFECT_DISCARD,
        hDeviceWindow: window.0,
        ..Default::default()
    };
    unsafe {
        let create: unsafe extern "system" fn(u32) -> Option<IDirect3D9> =
            std::mem::transmute(function(w!("d3d9.dll"), s!("Direct3DCreate9"))?);
        let direct = create(D3D_SDK_VERSION).ok_or(E_FAIL)?;
        let mut device: Option<IDirect3DDevice9> = None;
        direct.CreateDevice(0, D3DDEVTYPE_NULLREF, window.0, flags, &mut wanted(), &mut device)?;
        place(&PLAIN, entry(&device.ok_or(E_FAIL)?, PRESENT), present as *const c_void)?;

        // A versão estendida é de jogos mais novos; sem ela, a comum já basta.
        let create: unsafe extern "system" fn(u32, *mut Option<IDirect3D9Ex>) -> HRESULT =
            std::mem::transmute(function(w!("d3d9.dll"), s!("Direct3DCreate9Ex"))?);
        let (mut direct, mut device) = (None, None::<IDirect3DDevice9Ex>);
        if create(D3D_SDK_VERSION, &mut direct).is_ok()
            && let Some(direct) = direct
        {
            let no_mode = std::ptr::null_mut();
            _ = direct.CreateDeviceEx(0, D3DDEVTYPE_NULLREF, window.0, flags, &mut wanted(), no_mode, &mut device);
        }
        if let Some(device) = device {
            _ = place(&EXTENDED, entry(&device, PRESENT_EX), present_ex as *const c_void);
        }
    }
    Ok(())
}

unsafe fn entry(device: &impl Interface, index: usize) -> *mut u8 {
    unsafe { *(*device.as_raw().cast::<*const *mut u8>()).add(index) }
}

unsafe fn place(slot: &'static OnceLock<Detour>, target: *mut u8, ours: *const c_void) -> Result<()> {
    let detour = unsafe { Detour::prepare(target) }.ok_or(E_FAIL)?;
    // Guardado antes de valer: no instante seguinte o jogo já pode passar por aqui.
    unsafe { slot.get_or_init(|| detour).place(ours.cast()) }
}

unsafe extern "system" fn present(
    device: *mut c_void,
    from: *const c_void,
    to: *const c_void,
    window: *const c_void,
    dirty: *const c_void,
) -> HRESULT {
    let Some(detour) = PLAIN.get() else { return E_FAIL };
    let original: Present = unsafe { std::mem::transmute(detour.original()) };
    around(|| paint::draw(device), || unsafe { original(device, from, to, window, dirty) })
}

unsafe extern "system" fn present_ex(
    device: *mut c_void,
    from: *const c_void,
    to: *const c_void,
    window: *const c_void,
    dirty: *const c_void,
    flags: u32,
) -> HRESULT {
    let Some(detour) = EXTENDED.get() else { return E_FAIL };
    let original: PresentEx = unsafe { std::mem::transmute(detour.original()) };
    around(|| paint::draw(device), || unsafe { original(device, from, to, window, dirty, flags) })
}
