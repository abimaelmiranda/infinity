//! O contador por cima de um quadro do DirectX 11.
use crate::{
    link::Picture,
    shader::{self, Shaders, bytes},
    stage::same,
};
use windows::{
    Win32::{
        Foundation::E_FAIL,
        Graphics::{
            Direct3D::{D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D11_SRV_DIMENSION_BUFFEREX},
            Direct3D11::*,
            Dxgi::{Common::DXGI_FORMAT_R32_TYPELESS, IDXGISwapChain},
        },
    },
    core::{Interface, Result},
};

pub struct Eleven {
    device: ID3D11Device,
    context: ID3D11DeviceContext1,
    /// O nosso estado, à parte do estado do jogo: a troca de um pelo outro é uma chamada só.
    state: ID3DDeviceContextState,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    blend: ID3D11BlendState,
    place: ID3D11Buffer,
    picture: Option<ID3D11ShaderResourceView>,
    turn: u32,
}

fn made<T>(value: Option<T>) -> Result<T> {
    value.ok_or_else(|| E_FAIL.into())
}

impl Eleven {
    pub fn new(device: ID3D11Device) -> Result<Self> {
        let shaders = Shaders::compile()?;
        let (mut state, mut vertex, mut pixel, mut blend, mut place) = (None, None, None, None, None);
        let mix = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D11_BLEND_ONE,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            // A opacidade da tela do jogo fica como estava.
            SrcBlendAlpha: D3D11_BLEND_ZERO,
            DestBlendAlpha: D3D11_BLEND_ONE,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let mut mixing = D3D11_BLEND_DESC::default();
        mixing.RenderTarget[0] = mix;
        let constants = D3D11_BUFFER_DESC {
            ByteWidth: 16,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..Default::default()
        };
        let context = unsafe {
            let level = device.GetFeatureLevel();
            if level.0 < D3D_FEATURE_LEVEL_11_0.0 {
                return Err(E_FAIL.into());
            }
            let alone = device.GetCreationFlags() & D3D11_CREATE_DEVICE_SINGLETHREADED.0 != 0;
            let flags = if alone { D3D11_1_CREATE_DEVICE_CONTEXT_STATE_SINGLETHREADED.0 as u32 } else { 0 };
            let modern: ID3D11Device1 = device.cast()?;
            modern.CreateDeviceContextState(
                flags,
                &[level],
                D3D11_SDK_VERSION,
                &ID3D11Device1::IID,
                None,
                Some(&mut state),
            )?;
            device.CreateVertexShader(bytes(&shaders.vertex), None, Some(&mut vertex))?;
            device.CreatePixelShader(bytes(&shaders.pixel), None, Some(&mut pixel))?;
            device.CreateBlendState(&mixing, Some(&mut blend))?;
            device.CreateBuffer(&constants, None, Some(&mut place))?;
            device.GetImmediateContext()?.cast()?
        };
        Ok(Self {
            context,
            state: made(state)?,
            vertex: made(vertex)?,
            pixel: made(pixel)?,
            blend: made(blend)?,
            place: made(place)?,
            picture: None,
            turn: 0,
            device,
        })
    }

    pub fn is_for(&self, device: &ID3D11Device) -> bool {
        same(&self.device, device)
    }

    fn upload(&mut self, picture: &Picture) -> Result<()> {
        let wanted = D3D11_BUFFER_DESC {
            ByteWidth: size_of_val(picture.pixels.as_slice()) as u32,
            Usage: D3D11_USAGE_IMMUTABLE,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            MiscFlags: D3D11_RESOURCE_MISC_BUFFER_ALLOW_RAW_VIEWS.0 as u32,
            ..Default::default()
        };
        let data = D3D11_SUBRESOURCE_DATA { pSysMem: picture.pixels.as_ptr().cast(), ..Default::default() };
        let raw = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R32_TYPELESS,
            ViewDimension: D3D11_SRV_DIMENSION_BUFFEREX,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                BufferEx: D3D11_BUFFEREX_SRV {
                    FirstElement: 0,
                    NumElements: picture.pixels.len() as u32,
                    Flags: D3D11_BUFFEREX_SRV_FLAG_RAW.0 as u32,
                },
            },
        };
        let (mut buffer, mut view) = (None, None);
        unsafe {
            self.device.CreateBuffer(&wanted, Some(&data), Some(&mut buffer))?;
            self.device.CreateShaderResourceView(&made(buffer)?, Some(&raw), Some(&mut view))?;
        }
        (self.picture, self.turn) = (view, picture.turn);
        Ok(())
    }

    pub fn draw(&mut self, chain: &IDXGISwapChain, picture: &Picture) -> Result<()> {
        if self.picture.is_none() || self.turn != picture.turn {
            self.upload(picture)?;
        }
        let context = &self.context;
        unsafe {
            // Nada disto é guardado: uma referência esquecida impediria o jogo de mudar a resolução.
            let screen: ID3D11Texture2D = chain.GetBuffer(0)?;
            let mut about = D3D11_TEXTURE2D_DESC::default();
            screen.GetDesc(&mut about);
            let Some((x, y)) = picture.origin(about.Width, about.Height) else { return Ok(()) };
            let mut target = None;
            self.device.CreateRenderTargetView(&screen, None, Some(&mut target))?;
            let place = [x, y, picture.size(), shader::space(chain, about.Format)];
            let area = D3D11_VIEWPORT {
                TopLeftX: x as f32,
                TopLeftY: y as f32,
                Width: picture.width as f32,
                Height: picture.height as f32,
                MinDepth: 0.,
                MaxDepth: 1.,
            };
            let mut before = None;
            context.SwapDeviceContextState(&self.state, Some(&mut before));
            context.UpdateSubresource(&self.place, 0, None, place.as_ptr().cast(), 0, 0);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.vertex, None);
            context.PSSetShader(&self.pixel, None);
            context.PSSetConstantBuffers(0, Some(&[Some(self.place.clone())]));
            context.PSSetShaderResources(0, Some(std::slice::from_ref(&self.picture)));
            context.OMSetBlendState(&self.blend, None, u32::MAX);
            context.OMSetRenderTargets(Some(&[target]), None);
            context.RSSetViewports(Some(&[area]));
            context.Draw(3, 0);
            context.OMSetRenderTargets(None, None);
            context.SwapDeviceContextState(before.as_ref(), None);
        }
        Ok(())
    }
}
