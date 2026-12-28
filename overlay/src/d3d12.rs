//! O contador por cima de um quadro do DirectX 12.
use crate::{
    link::Picture,
    shader::{self, Shaders, bytes},
    stage::same,
};
use std::{ffi::c_void, mem::ManuallyDrop};
use windows::{
    Win32::{
        Foundation::{CloseHandle, E_FAIL, HANDLE, WAIT_OBJECT_0},
        Graphics::{
            Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob},
            Direct3D12::*,
            Dxgi::{
                Common::{DXGI_FORMAT, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC},
                IDXGISwapChain, IDXGISwapChain3,
            },
        },
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Threading::{CreateEventW, WaitForSingleObject},
        },
    },
    core::{HRESULT, Interface, Result, s, w},
};

/// Quadros que a placa pode estar desenhando ao mesmo tempo.
const TURNS: usize = 4;
/// Milissegundos até desistir deste quadro.
const WAIT: u32 = 50;

/// O que um quadro usa e só pode ser mexido depois que a placa terminar com ele.
struct Turn {
    allocator: ID3D12CommandAllocator,
    picture: Option<ID3D12Resource>,
    room: usize,
    turn: u32,
    /// O número que a cerca terá quando a placa terminar.
    done: u64,
}

pub struct Twelve {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    root: ID3D12RootSignature,
    shaders: Shaders,
    pipeline: Option<(DXGI_FORMAT, ID3D12PipelineState)>,
    list: ID3D12GraphicsCommandList,
    targets: ID3D12DescriptorHeap,
    step: usize,
    turns: Vec<Turn>,
    fence: ID3D12Fence,
    count: u64,
    event: HANDLE,
}

impl Twelve {
    pub fn new(device: ID3D12Device, queue: ID3D12CommandQueue) -> Result<Self> {
        let shaders = Shaders::compile()?;
        let heap = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            NumDescriptors: TURNS as u32,
            ..Default::default()
        };
        unsafe {
            let root = root_signature(&device)?;
            let turns: Result<Vec<Turn>> = (0..TURNS)
                .map(|_| {
                    let allocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
                    Ok(Turn { allocator, picture: None, room: 0, turn: 0, done: 0 })
                })
                .collect();
            let turns = turns?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &turns[0].allocator, None)?;
            list.Close()?;
            Ok(Self {
                targets: device.CreateDescriptorHeap(&heap)?,
                step: device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize,
                fence: device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?,
                event: CreateEventW(None, false, false, None)?,
                pipeline: None,
                count: 0,
                root,
                shaders,
                turns,
                list,
                device,
                queue,
            })
        }
    }

    pub fn is_for(&self, device: &ID3D12Device, queue: &ID3D12CommandQueue) -> bool {
        same(&self.device, device) && same(&self.queue, queue)
    }

    fn wait(&self, value: u64) -> bool {
        unsafe {
            self.fence.GetCompletedValue() >= value
                || (self.fence.SetEventOnCompletion(value, self.event).is_ok()
                    && WaitForSingleObject(self.event, WAIT) == WAIT_OBJECT_0
                    && self.fence.GetCompletedValue() >= value)
        }
    }

    fn pipeline(&mut self, format: DXGI_FORMAT) -> Result<ID3D12PipelineState> {
        if let Some((_, pipeline)) = self.pipeline.as_ref().filter(|(known, _)| *known == format) {
            return Ok(pipeline.clone());
        }
        let code = |blob: &ID3DBlob| {
            let bytes = bytes(blob);
            D3D12_SHADER_BYTECODE { pShaderBytecode: bytes.as_ptr().cast(), BytecodeLength: bytes.len() }
        };
        let mut wanted = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            // Emprestada, sem contar mais uma referência: a estrutura não a solta no fim.
            pRootSignature: unsafe { std::mem::transmute_copy(&self.root) },
            VS: code(&self.shaders.vertex),
            PS: code(&self.shaders.pixel),
            SampleMask: u32::MAX,
            RasterizerState: D3D12_RASTERIZER_DESC {
                FillMode: D3D12_FILL_MODE_SOLID,
                CullMode: D3D12_CULL_MODE_NONE,
                ..Default::default()
            },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        wanted.RTVFormats[0] = format;
        wanted.BlendState.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            // A opacidade da tela do jogo fica como estava.
            SrcBlendAlpha: D3D12_BLEND_ZERO,
            DestBlendAlpha: D3D12_BLEND_ONE,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
            ..Default::default()
        };
        // O formato só muda com a tela refeita, e aí o jogo já esperou a placa terminar.
        let pipeline: ID3D12PipelineState = unsafe { self.device.CreateGraphicsPipelineState(&wanted) }?;
        self.pipeline = Some((format, pipeline.clone()));
        Ok(pipeline)
    }

    pub fn draw(&mut self, chain: &IDXGISwapChain, picture: &Picture) -> Result<()> {
        let index = self.count as usize % TURNS;
        if !self.wait(self.turns[index].done) {
            return Ok(());
        }
        unsafe {
            let modern: IDXGISwapChain3 = chain.cast()?;
            let screen: ID3D12Resource = chain.GetBuffer(modern.GetCurrentBackBufferIndex())?;
            let about = screen.GetDesc();
            let Some((x, y)) = picture.origin(about.Width as u32, about.Height) else { return Ok(()) };
            let pipeline = self.pipeline(about.Format)?;
            let turn = &mut self.turns[index];
            if turn.turn != picture.turn || turn.picture.is_none() {
                upload(&self.device, turn, picture)?;
            }
            let source = turn.picture.as_ref().ok_or(E_FAIL)?.GetGPUVirtualAddress();
            let mut target = self.targets.GetCPUDescriptorHandleForHeapStart();
            target.ptr += index * self.step;
            self.device.CreateRenderTargetView(&screen, None, target);

            let list = &self.list;
            turn.allocator.Reset()?;
            list.Reset(&turn.allocator, &pipeline)?;
            transition(list, &screen, D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET);
            let (right, bottom) = (x + picture.width, y + picture.height);
            list.RSSetViewports(&[D3D12_VIEWPORT {
                TopLeftX: x as f32,
                TopLeftY: y as f32,
                Width: picture.width as f32,
                Height: picture.height as f32,
                MinDepth: 0.,
                MaxDepth: 1.,
            }]);
            list.RSSetScissorRects(&[windows::Win32::Foundation::RECT {
                left: x as i32,
                top: y as i32,
                right: right as i32,
                bottom: bottom as i32,
            }]);
            list.OMSetRenderTargets(1, Some(&target), false, None);
            list.SetGraphicsRootSignature(&self.root);
            let place = [x, y, picture.size(), shader::space(chain, about.Format)];
            list.SetGraphicsRoot32BitConstants(0, 4, place.as_ptr().cast(), 0);
            list.SetGraphicsRootShaderResourceView(1, source);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            list.DrawInstanced(3, 1, 0, 0);
            transition(list, &screen, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT);
            list.Close()?;
            self.queue.ExecuteCommandLists(&[Some(list.cast()?)]);
            self.count += 1;
            self.queue.Signal(&self.fence, self.count)?;
            self.turns[index].done = self.count;
        }
        Ok(())
    }
}

impl Drop for Twelve {
    fn drop(&mut self) {
        if self.wait(self.count) {
            _ = unsafe { CloseHandle(self.event) };
            return;
        }
        // A placa ainda usa isto; sumir com o que ela lê derrubaria o jogo. Melhor deixar na memória.
        for turn in self.turns.drain(..) {
            std::mem::forget(turn);
        }
        std::mem::forget((self.root.clone(), self.list.clone(), self.targets.clone(), self.fence.clone()));
        std::mem::forget(self.pipeline.take());
    }
}

/// Memória que o app escreve e a placa lê direto: a imagem é pequena e muda uma vez por segundo.
unsafe fn upload(device: &ID3D12Device, turn: &mut Turn, picture: &Picture) -> Result<()> {
    let size = size_of_val(picture.pixels.as_slice());
    unsafe {
        if turn.room < size {
            let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
            let wanted = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: size as u64,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_UNKNOWN,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                ..Default::default()
            };
            let mut made = None;
            device.CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &wanted,
                D3D12_RESOURCE_STATE_GENERIC_READ,
                None,
                &mut made,
            )?;
            (turn.picture, turn.room) = (made, size);
        }
        let buffer = turn.picture.as_ref().ok_or(E_FAIL)?;
        let mut target = std::ptr::null_mut();
        buffer.Map(0, None, Some(&mut target))?;
        std::ptr::copy_nonoverlapping(picture.pixels.as_ptr().cast::<u8>(), target.cast(), size);
        buffer.Unmap(0, None);
    }
    turn.turn = picture.turn;
    Ok(())
}

unsafe fn transition(
    list: &ID3D12GraphicsCommandList,
    screen: &ID3D12Resource,
    from: D3D12_RESOURCE_STATES,
    to: D3D12_RESOURCE_STATES,
) {
    let change = D3D12_RESOURCE_TRANSITION_BARRIER {
        // Emprestada, como em `pipeline`.
        pResource: unsafe { std::mem::transmute_copy(screen) },
        Subresource: 0,
        StateBefore: from,
        StateAfter: to,
    };
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 { Transition: ManuallyDrop::new(change) },
    };
    unsafe { list.ResourceBarrier(&[barrier]) };
}

unsafe fn root_signature(device: &ID3D12Device) -> Result<ID3D12RootSignature> {
    type Serialize = unsafe extern "system" fn(
        *const D3D12_ROOT_SIGNATURE_DESC,
        D3D_ROOT_SIGNATURE_VERSION,
        *mut Option<ID3DBlob>,
        *mut *mut c_void,
    ) -> HRESULT;
    let parameters = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: 4 },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_SRV,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: 0, RegisterSpace: 0 },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
    ];
    let wanted = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: parameters.len() as u32,
        pParameters: parameters.as_ptr(),
        ..Default::default()
    };
    unsafe {
        let library = GetModuleHandleW(w!("d3d12.dll"))?;
        let serialize: Serialize =
            std::mem::transmute(GetProcAddress(library, s!("D3D12SerializeRootSignature")).ok_or(E_FAIL)?);
        let mut blob = None;
        serialize(&wanted, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, std::ptr::null_mut()).ok()?;
        device.CreateRootSignature(0, bytes(&blob.ok_or(E_FAIL)?))
    }
}
