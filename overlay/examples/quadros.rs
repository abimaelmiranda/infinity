//! Um "jogo" de mentira para testar o contador: `quadros 9`, `11` ou `12`, e os segundos que fica aberto.
//!
//! Com `simulada` no fim, o DirectX 12 roda no processador, com o validador do Windows ligado: um erro do módulo vira
//! uma mensagem, e não uma placa de vídeo travada. Teste sempre assim primeiro.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    jogo::run()
}

#[cfg(windows)]
mod jogo {
    use std::{
        mem::ManuallyDrop,
        time::{Duration, Instant},
    };
    use windows::{
        Win32::{
            Foundation::{E_FAIL, HMODULE, HWND, LPARAM, LRESULT, WPARAM},
            Graphics::{
                Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0},
                Direct3D9::*,
                Direct3D11::*,
                Direct3D12::*,
                Dxgi::{Common::*, *},
            },
            System::Threading::{CreateEventW, INFINITE, WaitForSingleObject},
            UI::WindowsAndMessaging::*,
        },
        core::{Interface, Result, w},
    };

    unsafe extern "system" fn answer(window: HWND, message: u32, a: WPARAM, b: LPARAM) -> LRESULT {
        if message == WM_CLOSE {
            std::process::exit(0);
        }
        unsafe { DefWindowProcW(window, message, a, b) }
    }

    pub fn run() -> Result<()> {
        let args: Vec<String> = std::env::args().collect();
        let kind = args.get(1).map_or("11", String::as_str);
        let simulated = args.iter().any(|arg| arg == "simulada");
        let seconds = args.get(2).and_then(|text| text.parse().ok()).unwrap_or(20);
        let window = unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(answer), lpszClassName: w!("quadros"), ..Default::default() };
            RegisterClassW(&class);
            let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
            CreateWindowExW(
                WS_EX_TOPMOST,
                w!("quadros"),
                w!("Quadros"),
                style,
                100,
                60,
                1280,
                760,
                None,
                None,
                None,
                None,
            )?
        };
        let started = Instant::now();
        let mut screen: Box<dyn FnMut([f32; 4], bool) -> Result<()>> = match kind {
            "9" => Box::new(with_9(window)?),
            "12" => Box::new(with_12(window, simulated)?),
            _ => Box::new(with_11(window)?),
        };
        let (mut resized, mut count, mut slowest) = (false, 0, Duration::ZERO);
        while started.elapsed() < Duration::from_secs(seconds) {
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
            let time = started.elapsed().as_secs_f32();
            // No meio do caminho muda a resolução, como um jogo faria: é onde um contador mal feito derruba tudo.
            let resize = !resized && time > seconds as f32 / 2.;
            resized |= resize;
            let before = Instant::now();
            screen([0.1 + 0.3 * (time.sin() * 0.5 + 0.5), 0.35, 0.55, 1.], resize)?;
            count += 1;
            slowest = slowest.max(before.elapsed());
        }
        println!("{count} quadros, o mais lento em {slowest:?}");
        Ok(())
    }

    unsafe fn print_problems(problems: &ID3D12InfoQueue) -> Result<()> {
        unsafe {
            for index in 0..problems.GetNumStoredMessages() {
                let mut size = 0;
                problems.GetMessage(index, None, &mut size)?;
                let mut room = vec![0u64; size.div_ceil(8)];
                let message = room.as_mut_ptr().cast::<D3D12_MESSAGE>();
                problems.GetMessage(index, Some(message), &mut size)?;
                let text = std::ffi::CStr::from_ptr((*message).pDescription.cast()).to_string_lossy();
                println!("validador {}: {text}", (*message).Severity.0);
            }
            problems.ClearStoredMessages();
        }
        Ok(())
    }

    fn with_9(window: HWND) -> Result<impl FnMut([f32; 4], bool) -> Result<()>> {
        let wanted = move |width, height| D3DPRESENT_PARAMETERS {
            BackBufferWidth: width,
            BackBufferHeight: height,
            BackBufferFormat: D3DFMT_X8R8G8B8,
            Windowed: true.into(),
            SwapEffect: D3DSWAPEFFECT_DISCARD,
            hDeviceWindow: window,
            PresentationInterval: D3DPRESENT_INTERVAL_ONE as u32,
            ..Default::default()
        };
        let mut device = None;
        unsafe {
            let direct = Direct3DCreate9(D3D_SDK_VERSION).ok_or(E_FAIL)?;
            let flags = D3DCREATE_HARDWARE_VERTEXPROCESSING as u32;
            direct.CreateDevice(0, D3DDEVTYPE_HAL, window, flags, &mut wanted(1264, 721), &mut device)?;
        }
        let device: IDirect3DDevice9 = device.ok_or(E_FAIL)?;
        Ok(move |color: [f32; 4], resize| unsafe {
            if resize {
                // Falha se alguém segurar a tela do jogo.
                device.Reset(&mut wanted(1600, 900))?;
            }
            let [red, green, blue, _] = color.map(|part| (part * 255.) as u32);
            device.Clear(
                0,
                std::ptr::null(),
                D3DCLEAR_TARGET as u32,
                0xff << 24 | red << 16 | green << 8 | blue,
                1.,
                0,
            )?;
            device.Present(std::ptr::null(), std::ptr::null(), HWND::default(), std::ptr::null())
        })
    }

    fn with_11(window: HWND) -> Result<impl FnMut([f32; 4], bool) -> Result<()>> {
        let mut wanted = DXGI_SWAP_CHAIN_DESC {
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            OutputWindow: window,
            Windowed: true.into(),
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            ..Default::default()
        };
        wanted.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
        let (mut chain, mut device, mut context) = (None, None, None);
        unsafe {
            D3D11CreateDeviceAndSwapChain(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                None,
                D3D11_SDK_VERSION,
                Some(&wanted),
                Some(&mut chain),
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
        }
        let (Some(chain), Some(device), Some(context)) = (chain, device, context) else { return Err(E_FAIL.into()) };
        Ok(move |color: [f32; 4], resize| unsafe {
            if resize {
                context.ClearState();
                chain.ResizeBuffers(0, 1600, 900, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            }
            let screen: ID3D11Texture2D = chain.GetBuffer(0)?;
            let mut target = None;
            device.CreateRenderTargetView(&screen, None, Some(&mut target))?;
            let target = target.ok_or(E_FAIL)?;
            context.ClearRenderTargetView(&target, &color);
            chain.Present(1, DXGI_PRESENT(0)).ok()
        })
    }

    fn with_12(window: HWND, simulated: bool) -> Result<impl FnMut([f32; 4], bool) -> Result<()>> {
        unsafe {
            let mut device: Option<ID3D12Device> = None;
            if simulated {
                let mut debug: Option<ID3D12Debug> = None;
                D3D12GetDebugInterface(&mut debug)?;
                let debug = debug.ok_or(E_FAIL)?;
                debug.EnableDebugLayer();
                debug.cast::<ID3D12Debug1>()?.SetEnableGPUBasedValidation(true);
                let adapter: IDXGIAdapter = CreateDXGIFactory1::<IDXGIFactory4>()?.EnumWarpAdapter()?;
                D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device)?;
            } else {
                D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device)?;
            }
            let device = device.ok_or(E_FAIL)?;
            let problems = device.cast::<ID3D12InfoQueue>().ok();
            println!("validador ligado: {}", problems.is_some());
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default())?;
            println!("fila do jogo {:?}", queue.as_raw());
            let factory: IDXGIFactory2 = CreateDXGIFactory1()?;
            let wanted = DXGI_SWAP_CHAIN_DESC1 {
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 3,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let chain: IDXGISwapChain3 = factory.CreateSwapChainForHwnd(&queue, window, &wanted, None, None)?.cast()?;
            let heap = D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                NumDescriptors: 1,
                ..Default::default()
            };
            let targets: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&heap)?;
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
            list.Close()?;
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let event = CreateEventW(None, false, false, None)?;
            let mut count = 0;
            Ok(move |color: [f32; 4], resize| {
                if resize {
                    chain.ResizeBuffers(0, 1600, 900, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                }
                let screen: ID3D12Resource = chain.GetBuffer(chain.GetCurrentBackBufferIndex())?;
                let target = targets.GetCPUDescriptorHandleForHeapStart();
                device.CreateRenderTargetView(&screen, None, target);
                allocator.Reset()?;
                list.Reset(&allocator, None)?;
                let change = |from, to| {
                    let change = D3D12_RESOURCE_TRANSITION_BARRIER {
                        pResource: std::mem::transmute_copy(&screen),
                        Subresource: 0,
                        StateBefore: from,
                        StateAfter: to,
                    };
                    list.ResourceBarrier(&[D3D12_RESOURCE_BARRIER {
                        Anonymous: D3D12_RESOURCE_BARRIER_0 { Transition: ManuallyDrop::new(change) },
                        ..Default::default()
                    }]);
                };
                change(D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET);
                list.ClearRenderTargetView(target, &color, None);
                change(D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT);
                list.Close()?;
                queue.ExecuteCommandLists(&[Some(list.cast()?)]);
                let shown = chain.Present(1, DXGI_PRESENT(0)).ok();
                if let Some(problems) = &problems {
                    print_problems(problems)?;
                }
                shown?;
                count += 1;
                queue.Signal(&fence, count)?;
                fence.SetEventOnCompletion(count, event)?;
                WaitForSingleObject(event, INFINITE);
                Ok(())
            })
        }
    }
}
