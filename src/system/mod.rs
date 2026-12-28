//! O que o Infinity pede ao sistema operacional. É o único lugar que conhece o Windows e o Linux.
//!
//! Cada arquivo desta pasta é um contrato: diz o que o app pode pedir e guarda a parte que vale em qualquer
//! sistema. Quem cumpre é a pasta do sistema, com um arquivo de mesmo nome.
//!
//! Para levar o app a outro sistema, crie a pasta dele ao lado de `windows` e escolha-a em `os`, logo abaixo: o
//! compilador lista o que falta. O que não existir lá responde `None`, `false` ou um erro que a pessoa entenda,
//! e a interface já sabe seguir sem aquilo.
pub mod browser;
pub mod clock;
pub mod compat;
pub mod crash;
pub mod desktop;
pub mod disks;
pub mod fps;
pub mod heat;
pub mod input;
pub mod installed;
pub mod language;
pub mod launchers;
mod nvidia;
pub mod overlay;
pub mod pad;
pub mod power;
pub mod process;
pub mod sensors;
pub mod startup;
pub mod vault;
pub mod volume;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
use windows as os;
#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("falta a pasta deste sistema em src/system; veja o comentário no topo de src/system/mod.rs");

use anyhow::Result;
use std::{ffi::OsStr, path::Path};

/// Como a pessoa chama o sistema, para os textos da tela.
pub const NAME: &str = os::NAME;

/// Finais de arquivo que a pessoa pode adicionar como jogo.
pub const RUNNABLE: &[&str] = os::RUNNABLE;

/// Reserva o nome para este processo até ele fechar; `false` se outro já o tem.
pub fn is_first(name: &str) -> bool {
    os::is_first(name)
}

/// Mostra a janela da cópia que já está aberta, achada pelo título.
pub fn bring_to_front(title: &str) {
    os::bring_to_front(title);
}

/// Caixa de erro do sistema, para quando a nossa janela não chegou a existir.
pub fn alert(title: &str, text: &str) {
    os::alert(title, text);
}

/// Abre arquivo, pasta, programa ou link. Devolve o número do processo quando um novo foi criado.
pub fn open(target: impl AsRef<OsStr>, args: &str, directory: Option<&Path>) -> Result<Option<u32>> {
    os::open(target.as_ref(), args, directory)
}

/// Se algum programa atende links como `steam://`.
pub fn has_protocol(scheme: &str) -> bool {
    os::has_protocol(scheme)
}

/// Mostra ou esconde o cursor sobre a janela. Só pode ser chamada pela thread da interface.
pub fn show_cursor(show: bool) {
    os::show_cursor(show);
}

/// Toca um arquivo WAV que já está na memória, sem esperar o fim. Um som novo corta o anterior.
pub fn play_wave(wave: &'static [u8]) {
    os::play_wave(wave);
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    #[test]
    fn so_o_primeiro_leva_o_nome() {
        let name = format!(r"infinity-teste@C:\Pasta\{}", std::process::id());
        assert!(super::is_first(&name));
        assert!(!super::is_first(&name));
    }

    /// Mantém a promessa do topo: fora da pasta de um sistema, ninguém fala com ele direto.
    #[test]
    fn o_sistema_fica_so_na_pasta_dele() {
        const MARKS: [&str; 10] = [
            "windows_sys",
            "webview2",
            "windows::Win32",
            "os::windows",
            "HKEY",
            "HWND",
            "hwnd",
            "libc::",
            "os::unix",
            "os::linux",
        ];
        fn check(dir: &Path, allowed: &[PathBuf]) {
            for entry in fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if allowed.contains(&path) || path.ends_with("system/mod.rs") {
                    continue;
                }
                if path.is_dir() {
                    check(&path, allowed);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    let text = fs::read_to_string(&path).unwrap();
                    let found = MARKS.iter().find(|mark| text.contains(**mark));
                    assert!(found.is_none(), "{} usa {}", path.display(), found.unwrap());
                }
            }
        }
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        check(&src, &["windows", "linux"].map(|os| src.join("system").join(os)));
    }
}
