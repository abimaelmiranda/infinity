//! O módulo que o Infinity põe dentro do jogo para desenhar o contador nele, mesmo em tela cheia exclusiva.
//!
//! É código rodando no processo de outro programa. Por isso ele é pequeno, não abre arquivo nem rede, não lê nada do
//! jogo além da imagem que vai para a tela, e na dúvida deixa o jogo seguir sem o contador. Também não se esconde: tem o
//! nome dele, e quem quiser o encontra na lista de módulos.
#![cfg(windows)]
mod d3d11;
mod d3d12;
#[cfg(target_arch = "x86")]
mod d3d9;
mod hook;
mod link;
mod protocol;
mod shader;
mod stage;

use std::{ffi::c_void, time::Duration};
use windows::{
    Win32::{
        Foundation::HMODULE,
        System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleHandleW},
    },
    core::{BOOL, PCWSTR, w},
};

const ATTACH: u32 = 1;
const POLL: Duration = Duration::from_millis(500);
/// Quanto esperar o jogo carregar o DirectX.
const PATIENCE: u32 = 240;

#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HMODULE, reason: u32, _: *const c_void) -> BOOL {
    if reason == ATTACH {
        _ = unsafe { DisableThreadLibraryCalls(module) };
        // Aqui dentro o Windows ainda está carregando o módulo: o trabalho fica para outra thread.
        std::thread::spawn(|| _ = std::panic::catch_unwind(attach));
    }
    true.into()
}

fn loaded(name: PCWSTR) -> bool {
    unsafe { GetModuleHandleW(name) }.is_ok()
}

fn attach() {
    let Some(link) = link::open() else { return };
    link.set_state(protocol::WAITING);
    // Cada DirectX, os arquivos que mostram que o jogo o usa, e como entrar nele.
    let mut kinds: Vec<Kind> = vec![
        (vec![w!("d3d12.dll"), w!("dxgi.dll")], hook::with_d3d12),
        (vec![w!("d3d11.dll"), w!("dxgi.dll")], hook::with_d3d11),
        #[cfg(target_arch = "x86")]
        (vec![w!("d3d9.dll")], d3d9::hook),
    ];
    let mut ready = false;
    for _ in 0..PATIENCE {
        // Só mexe no que o jogo já usa; nada é carregado por nossa causa.
        kinds.retain(|(files, enter)| {
            let present = files.iter().all(|name| loaded(*name));
            if present && enter().is_ok() {
                ready = true;
                link.set_state(protocol::HOOKED);
            }
            !present
        });
        if kinds.is_empty() {
            break;
        }
        std::thread::sleep(POLL);
    }
    if !ready {
        link.set_state(protocol::FAILED);
    }
}

type Kind = (Vec<PCWSTR>, fn() -> windows::core::Result<()>);
