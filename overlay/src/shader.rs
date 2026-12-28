//! O pequeno programa da placa de vídeo, igual no DirectX 11 e no 12.
use std::{ffi::c_void, ptr};
use windows::{
    Win32::{
        Foundation::E_FAIL,
        Graphics::{
            Direct3D::ID3DBlob,
            Dxgi::{
                Common::{
                    DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
                    DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT,
                },
                IDXGIOutput6, IDXGISwapChain,
            },
        },
        System::LibraryLoader::{GetProcAddress, LoadLibraryW},
    },
    core::{Error, HRESULT, Interface, PCSTR, Result, s, w},
};

const SOURCE: &str = include_str!("shader.hlsl");

type Compile = unsafe extern "system" fn(
    *const c_void,
    usize,
    PCSTR,
    *const c_void,
    *const c_void,
    PCSTR,
    PCSTR,
    u32,
    u32,
    *mut Option<ID3DBlob>,
    *mut Option<ID3DBlob>,
) -> HRESULT;

pub struct Shaders {
    pub vertex: ID3DBlob,
    pub pixel: ID3DBlob,
}

pub fn bytes(blob: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}

impl Shaders {
    pub fn compile() -> Result<Self> {
        // O compilador vem com o Windows, e quase todo jogo já o carrega.
        let compile: Compile = unsafe {
            let library = LoadLibraryW(w!("d3dcompiler_47.dll"))?;
            std::mem::transmute(GetProcAddress(library, s!("D3DCompile")).ok_or(E_FAIL)?)
        };
        let build = |entry: PCSTR, target: PCSTR| {
            let mut blob = None;
            unsafe {
                compile(
                    SOURCE.as_ptr().cast(),
                    SOURCE.len(),
                    PCSTR::null(),
                    ptr::null(),
                    ptr::null(),
                    entry,
                    target,
                    0,
                    0,
                    &mut blob,
                    ptr::null_mut(),
                )
            }
            .ok()?;
            blob.ok_or_else(|| Error::from(E_FAIL))
        };
        Ok(Self { vertex: build(s!("vertex"), s!("vs_5_0"))?, pixel: build(s!("pixel"), s!("ps_5_0"))? })
    }
}

/// Como esta tela espera as cores; os números são os de `shader.hlsl`.
pub fn space(chain: &IDXGISwapChain, format: DXGI_FORMAT) -> u32 {
    match format {
        DXGI_FORMAT_R8G8B8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => 1,
        DXGI_FORMAT_R16G16B16A16_FLOAT => 2,
        // O mesmo formato serve com e sem HDR; quem diz é o monitor.
        DXGI_FORMAT_R10G10B10A2_UNORM if monitor_is_hdr(chain) => 3,
        _ => 0,
    }
}

fn monitor_is_hdr(chain: &IDXGISwapChain) -> bool {
    let found = unsafe { chain.GetContainingOutput() }.and_then(|output| output.cast::<IDXGIOutput6>());
    let found = found.and_then(|output| unsafe { output.GetDesc1() });
    found.is_ok_and(|data| data.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020)
}
