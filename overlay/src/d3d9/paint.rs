//! O contador por cima de um quadro do DirectX 9.
//!
//! Nada fica guardado entre um quadro e outro. Neste DirectX, qualquer objeto nosso seguraria o dispositivo do jogo, que
//! não conseguiria mudar a resolução nem fechar direito.
use crate::link::{self, Picture};
use std::{
    ffi::c_void,
    sync::{Mutex, PoisonError},
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, RECT},
        Graphics::Direct3D9::*,
    },
    core::{Interface, Result},
};

/// Quadros seguidos com erro até o contador desistir, em vez de pesar em cada um.
const FAILURES: u32 = 120;
/// Saídas de imagem que um jogo pode usar ao mesmo tempo.
const TARGETS: u32 = 4;

#[derive(Default)]
struct Stage {
    picture: Picture,
    failures: u32,
}

static STAGE: Mutex<Option<Stage>> = Mutex::new(None);

/// Um quadro pronto, antes de ir para o monitor.
pub fn draw(raw: *mut c_void) {
    let Some(link) = link::get() else { return };
    let Some(device) = (unsafe { IDirect3DDevice9::from_raw_borrowed(&raw) }) else { return };
    let mut stage = STAGE.lock().unwrap_or_else(PoisonError::into_inner);
    let stage = stage.get_or_insert_default();
    // Fora da tela cheia o jogo perde a placa por um tempo; não é um erro.
    if unsafe { device.TestCooperativeLevel() }.is_err() {
        return;
    }
    let Ok(screen) = (unsafe { device.GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO) }) else { return };
    let mut about = D3DSURFACE_DESC::default();
    if unsafe { screen.GetDesc(&mut about) }.is_err() {
        return;
    }
    link.frame();
    link.seen(about.Height);
    if stage.failures > FAILURES || !link.refresh(&mut stage.picture) {
        return;
    }
    let Some(origin) = stage.picture.origin(about.Width, about.Height) else { return };
    match paint(device, &screen, &stage.picture, origin) {
        Ok(()) => {
            stage.failures = 0;
            link.drew();
        }
        Err(_) => stage.failures += 1,
    }
}

fn paint(device: &IDirect3DDevice9, screen: &IDirect3DSurface9, picture: &Picture, (x, y): (u32, u32)) -> Result<()> {
    unsafe {
        let texture = upload(device, picture)?;
        // Guarda tudo o que o jogo configurou; só as saídas de imagem ficam de fora dele.
        let before = device.CreateStateBlock(D3DSBT_ALL)?;
        let targets: Vec<_> = (0..TARGETS).map(|index| device.GetRenderTarget(index).ok()).collect();
        let depth = device.GetDepthStencilSurface().ok();

        device.BeginScene()?;
        let drawn = configure(device, screen, &texture).and_then(|()| quad(device, picture, x, y));
        let ended = device.EndScene();

        for (index, target) in (0..).zip(&targets) {
            // A primeira não pode ficar vazia.
            if index > 0 || target.is_some() {
                _ = device.SetRenderTarget(index, target.as_ref());
            }
        }
        _ = device.SetDepthStencilSurface(depth.as_ref());
        before.Apply()?;
        drawn.and(ended)
    }
}

unsafe fn upload(device: &IDirect3DDevice9, picture: &Picture) -> Result<IDirect3DTexture9> {
    // A versão estendida não tem a memória que o Windows cuida sozinho.
    let extended = device.cast::<IDirect3DDevice9Ex>().is_ok();
    let (usage, pool) = if extended { (D3DUSAGE_DYNAMIC as u32, D3DPOOL_DEFAULT) } else { (0, D3DPOOL_MANAGED) };
    let mut texture = None;
    unsafe {
        let (width, height) = (picture.width, picture.height);
        let none = std::ptr::null_mut();
        device.CreateTexture(width, height, 1, usage, D3DFMT_A8R8G8B8, pool, &mut texture, none)?;
        let texture = texture.ok_or(E_FAIL)?;
        let mut room = D3DLOCKED_RECT::default();
        let flags = if extended { D3DLOCK_DISCARD as u32 } else { 0 };
        texture.LockRect(0, &mut room, std::ptr::null::<RECT>(), flags)?;
        for (index, line) in picture.pixels.chunks_exact(width as usize).enumerate() {
            let target = room.pBits.cast::<u8>().offset(index as isize * room.Pitch as isize).cast::<u32>();
            for (column, pixel) in line.iter().enumerate() {
                // Aqui o vermelho e o azul trocam de lugar.
                let swapped = pixel & 0xff00_ff00 | (pixel & 0xff) << 16 | (pixel >> 16) & 0xff;
                target.add(column).write(swapped);
            }
        }
        texture.UnlockRect(0)?;
        Ok(texture)
    }
}

/// Só a imagem, sem nada do que o jogo deixou ligado.
unsafe fn configure(device: &IDirect3DDevice9, screen: &IDirect3DSurface9, texture: &IDirect3DTexture9) -> Result<()> {
    /// Vermelho, verde e azul: a opacidade da tela do jogo fica como estava.
    const COLORS: u32 = 7;
    let states = [
        (D3DRS_ZENABLE, 0),
        (D3DRS_STENCILENABLE, 0),
        (D3DRS_ALPHATESTENABLE, 0),
        (D3DRS_SCISSORTESTENABLE, 0),
        (D3DRS_LIGHTING, 0),
        (D3DRS_FOGENABLE, 0),
        (D3DRS_SRGBWRITEENABLE, 0),
        (D3DRS_SEPARATEALPHABLENDENABLE, 0),
        (D3DRS_CLIPPLANEENABLE, 0),
        (D3DRS_COLORWRITEENABLE, COLORS),
        (D3DRS_CULLMODE, D3DCULL_NONE.0 as u32),
        (D3DRS_FILLMODE, D3DFILL_SOLID.0 as u32),
        (D3DRS_ALPHABLENDENABLE, 1),
        (D3DRS_BLENDOP, D3DBLENDOP_ADD.0 as u32),
        (D3DRS_SRCBLEND, D3DBLEND_ONE.0 as u32),
        (D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA.0 as u32),
    ];
    let from_texture = [
        (0, D3DTSS_COLOROP, D3DTOP_SELECTARG1.0 as u32),
        (0, D3DTSS_COLORARG1, D3DTA_TEXTURE),
        (0, D3DTSS_ALPHAOP, D3DTOP_SELECTARG1.0 as u32),
        (0, D3DTSS_ALPHAARG1, D3DTA_TEXTURE),
        (0, D3DTSS_TEXCOORDINDEX, 0),
        (0, D3DTSS_TEXTURETRANSFORMFLAGS, 0),
        (1, D3DTSS_COLOROP, D3DTOP_DISABLE.0 as u32),
        (1, D3DTSS_ALPHAOP, D3DTOP_DISABLE.0 as u32),
    ];
    let sampling = [
        (D3DSAMP_MINFILTER, D3DTEXF_POINT.0 as u32),
        (D3DSAMP_MAGFILTER, D3DTEXF_POINT.0 as u32),
        (D3DSAMP_MIPFILTER, D3DTEXF_NONE.0 as u32),
        (D3DSAMP_ADDRESSU, D3DTADDRESS_CLAMP.0 as u32),
        (D3DSAMP_ADDRESSV, D3DTADDRESS_CLAMP.0 as u32),
        (D3DSAMP_SRGBTEXTURE, 0),
    ];
    unsafe {
        device.SetRenderTarget(0, screen)?;
        for index in 1..TARGETS {
            _ = device.SetRenderTarget(index, None);
        }
        device.SetDepthStencilSurface(None)?;
        device.SetVertexShader(None)?;
        device.SetPixelShader(None)?;
        device.SetFVF(D3DFVF_XYZRHW | D3DFVF_TEX1)?;
        device.SetTexture(0, texture)?;
        for (state, value) in states {
            device.SetRenderState(state, value)?;
        }
        for (stage, state, value) in from_texture {
            device.SetTextureStageState(stage, state, value)?;
        }
        for (state, value) in sampling {
            device.SetSamplerState(0, state, value)?;
        }
    }
    Ok(())
}

unsafe fn quad(device: &IDirect3DDevice9, picture: &Picture, x: u32, y: u32) -> Result<()> {
    // Meio ponto para trás: neste DirectX o centro do ponto fica no canto.
    let (left, top) = (x as f32 - 0.5, y as f32 - 0.5);
    let (right, bottom) = (left + picture.width as f32, top + picture.height as f32);
    // Lugar na tela, profundidade, escala e lugar na imagem.
    let corners: [[f32; 6]; 4] = [
        [left, top, 0., 1., 0., 0.],
        [right, top, 0., 1., 1., 0.],
        [left, bottom, 0., 1., 0., 1.],
        [right, bottom, 0., 1., 1., 1.],
    ];
    unsafe { device.DrawPrimitiveUP(D3DPT_TRIANGLESTRIP, 2, corners.as_ptr().cast(), size_of_val(&corners[0]) as u32) }
}
