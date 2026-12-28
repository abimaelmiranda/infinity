//! Entra no `Present`, a chamada com que o jogo entrega cada quadro pronto.
//!
//! Os endereços dela ficam em uma tabela, igual para todas as telas do processo. Criamos uma tela nossa, escondida, só
//! para achar a tabela, e trocamos ali o endereço. O código do jogo e o do DirectX não são alterados.
use crate::stage;
use std::{
    cell::Cell,
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        OnceLock,
        atomic::{AtomicPtr, Ordering::*},
    },
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HMODULE, HWND},
        Graphics::{
            Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0},
            Direct3D11::ID3D11Device,
            Direct3D12::{D3D12_COMMAND_QUEUE_DESC, ID3D12CommandQueue, ID3D12Device},
            Dxgi::{
                Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC},
                DXGI_PRESENT_TEST, DXGI_SWAP_CHAIN_DESC, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_DISCARD,
                DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIFactory2, IDXGISwapChain,
            },
        },
        System::{
            Diagnostics::Debug::ReadProcessMemory,
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect},
            Threading::GetCurrentProcess,
        },
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPED},
    },
    core::{GUID, HRESULT, Interface, PCSTR, PCWSTR, Result, s, w},
};

/// Lugar de cada chamada na tabela, que faz parte do contrato do DirectX e nunca muda.
const PRESENT: usize = 8;
const PRESENT1: usize = 22;
/// Até onde procurar a fila dentro da tela do DirectX 12.
const DEPTH: usize = 0x600;
/// Tamanho de um endereço: 4 bytes em um jogo de 32 bits, 8 nos outros.
const WORD: usize = size_of::<usize>();

type Present = unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT;
type Present1 = unsafe extern "system" fn(*mut c_void, u32, u32, *const c_void) -> HRESULT;

/// Uma tabela trocada, com os endereços que estavam nela.
struct Table {
    address: usize,
    present: Present,
    present1: Present1,
}

/// O bastante para as duas versões do DirectX, em ordem de chegada.
static TABLES: [OnceLock<Table>; 2] = [const { OnceLock::new() }; 2];

/// Onde a tela do DirectX 12 guarda a fila de comandos, e como reconhecer uma.
struct QueuePlace {
    offset: usize,
    table: usize,
}

static QUEUE: OnceLock<QueuePlace> = OnceLock::new();

/// Uma janela que nunca aparece: toda tela do DirectX precisa de uma.
pub struct Hidden(pub HWND);

impl Hidden {
    pub fn new() -> Result<Self> {
        let style = WINDOW_EX_STYLE(0);
        let window = unsafe {
            CreateWindowExW(style, w!("STATIC"), PCWSTR::null(), WS_OVERLAPPED, 0, 0, 8, 8, None, None, None, None)
        };
        window.map(Self)
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        _ = unsafe { DestroyWindow(self.0) };
    }
}

/// Uma função que o jogo já carregou.
pub fn function(module: PCWSTR, name: PCSTR) -> Result<unsafe extern "system" fn() -> isize> {
    unsafe { GetProcAddress(GetModuleHandleW(module)?, name) }.ok_or_else(|| E_FAIL.into())
}

pub fn with_d3d11() -> Result<()> {
    type Create = unsafe extern "system" fn(
        *mut c_void,
        D3D_DRIVER_TYPE,
        HMODULE,
        u32,
        *const D3D_FEATURE_LEVEL,
        u32,
        u32,
        *const DXGI_SWAP_CHAIN_DESC,
        *mut Option<IDXGISwapChain>,
        *mut Option<ID3D11Device>,
        *mut D3D_FEATURE_LEVEL,
        *mut *mut c_void,
    ) -> HRESULT;
    const SDK: u32 = 7;
    let window = Hidden::new()?;
    let mut wanted = DXGI_SWAP_CHAIN_DESC {
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 1,
        OutputWindow: window.0,
        Windowed: true.into(),
        SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
        ..Default::default()
    };
    wanted.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    let (mut chain, mut device) = (None, None);
    let null = std::ptr::null_mut();
    unsafe {
        let create: Create = std::mem::transmute(function(w!("d3d11.dll"), s!("D3D11CreateDeviceAndSwapChain"))?);
        let kind = D3D_DRIVER_TYPE_HARDWARE;
        let (levels, level) = (std::ptr::null(), std::ptr::null_mut());
        create(null, kind, HMODULE::default(), 0, levels, 0, SDK, &wanted, &mut chain, &mut device, level, null.cast())
            .ok()?;
        replace(&chain.ok_or(E_FAIL)?)
    }
}

pub fn with_d3d12() -> Result<()> {
    type CreateDevice =
        unsafe extern "system" fn(*mut c_void, D3D_FEATURE_LEVEL, *const GUID, *mut *mut c_void) -> HRESULT;
    type CreateFactory = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;
    let window = Hidden::new()?;
    unsafe {
        let create: CreateDevice = std::mem::transmute(function(w!("d3d12.dll"), s!("D3D12CreateDevice"))?);
        let mut raw = std::ptr::null_mut();
        create(std::ptr::null_mut(), D3D_FEATURE_LEVEL_11_0, &ID3D12Device::IID, &mut raw).ok()?;
        let device = ID3D12Device::from_raw(raw);
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default())?;
        let create: CreateFactory = std::mem::transmute(function(w!("dxgi.dll"), s!("CreateDXGIFactory1"))?);
        let mut raw = std::ptr::null_mut();
        create(&IDXGIFactory2::IID, &mut raw).ok()?;
        let factory = IDXGIFactory2::from_raw(raw);
        let wanted = DXGI_SWAP_CHAIN_DESC1 {
            Width: 8,
            Height: 8,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            ..Default::default()
        };
        let chain = factory.CreateSwapChainForHwnd(&queue, window.0, &wanted, None, None)?;
        let chain: IDXGISwapChain = chain.cast()?;
        // Sem saber onde está a fila não dá para desenhar no DirectX 12, mas os quadros ainda são contados.
        let wanted = queue.as_raw() as usize;
        let place = (0..DEPTH).step_by(WORD).find(|offset| peek(chain.as_raw() as usize + offset) == Some(wanted));
        if let (Some(offset), Some(table)) = (place, peek(wanted)) {
            _ = QUEUE.set(QueuePlace { offset, table });
        }
        replace(&chain)
    }
}

/// Lê um endereço que pode não existir, sem derrubar o jogo.
fn peek(address: usize) -> Option<usize> {
    let mut value = 0usize;
    let target = (&raw mut value).cast();
    let read = unsafe { ReadProcessMemory(GetCurrentProcess(), address as *const c_void, target, WORD, None) };
    read.is_ok().then_some(value)
}

/// A fila com que o jogo criou esta tela. O número a mais na conta impede que ela suma enquanto a usamos.
pub fn queue_of(chain: &IDXGISwapChain) -> Option<ID3D12CommandQueue> {
    let place = QUEUE.get()?;
    let queue = peek(chain.as_raw() as usize + place.offset)?;
    if peek(queue)? != place.table {
        return None;
    }
    let queue = queue as *mut c_void;
    unsafe { ID3D12CommandQueue::from_raw_borrowed(&queue) }.cloned()
}

unsafe fn replace(chain: &IDXGISwapChain) -> Result<()> {
    unsafe {
        let table = *chain.as_raw().cast::<*mut *mut c_void>();
        let address = table as usize;
        let known = |slot: &OnceLock<Table>| slot.get().is_some_and(|known| known.address == address);
        if TABLES.iter().any(known) {
            return Ok(());
        }
        let original = Table {
            address,
            present: std::mem::transmute::<*mut c_void, Present>(*table.add(PRESENT)),
            present1: std::mem::transmute::<*mut c_void, Present1>(*table.add(PRESENT1)),
        };
        // Guardado antes da troca: no instante seguinte o jogo já pode passar por aqui.
        let free = TABLES.iter().find(|slot| slot.get().is_none()).ok_or(E_FAIL)?;
        _ = free.set(original);
        swap(table.add(PRESENT), present as *mut c_void)?;
        swap(table.add(PRESENT1), present1 as *mut c_void)
    }
}

unsafe fn swap(slot: *mut *mut c_void, target: *mut c_void) -> Result<()> {
    unsafe {
        let mut before = PAGE_PROTECTION_FLAGS::default();
        VirtualProtect(slot.cast(), WORD, PAGE_READWRITE, &mut before)?;
        AtomicPtr::from_ptr(slot).store(target, SeqCst);
        VirtualProtect(slot.cast(), WORD, before, &mut before)
    }
}

fn original(chain: *mut c_void) -> Option<&'static Table> {
    let address = unsafe { *chain.cast::<usize>() };
    let found = TABLES.iter().filter_map(OnceLock::get).find(|table| table.address == address);
    found.or_else(|| TABLES[0].get())
}

thread_local! {
    /// Um `Present` pode chamar o outro por dentro; só o de fora é um quadro.
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// Desenha, e entrega o quadro ao DirectX.
pub fn around(draw: impl FnOnce(), forward: impl FnOnce() -> HRESULT) -> HRESULT {
    if INSIDE.replace(true) {
        return forward();
    }
    // Um erro nosso não pode sair daqui: derrubaria o jogo.
    _ = catch_unwind(AssertUnwindSafe(draw));
    let result = forward();
    INSIDE.set(false);
    result
}

fn draw(chain: *mut c_void, flags: u32) {
    // Uma pergunta do jogo, e não um quadro.
    if flags & DXGI_PRESENT_TEST.0 == 0 {
        stage::draw(chain);
    }
}

unsafe extern "system" fn present(chain: *mut c_void, interval: u32, flags: u32) -> HRESULT {
    let Some(table) = original(chain) else { return E_FAIL };
    around(|| draw(chain, flags), || unsafe { (table.present)(chain, interval, flags) })
}

unsafe extern "system" fn present1(chain: *mut c_void, interval: u32, flags: u32, more: *const c_void) -> HRESULT {
    let Some(table) = original(chain) else { return E_FAIL };
    around(|| draw(chain, flags), || unsafe { (table.present1)(chain, interval, flags, more) })
}
