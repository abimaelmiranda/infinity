//! Abrir junto com o sistema, direto em tela cheia.
use super::os;
use anyhow::Result;
use std::{
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant},
};

/// Recebido só quando é o sistema que abre o app.
const FLAG: &str = "--inicio";
/// Quanto esperar pela rede logo depois de ligar o PC.
const PATIENCE: Duration = Duration::from_secs(60);

/// Foi o sistema que abriu o app, ao entrar na conta.
pub fn launched() -> bool {
    std::env::args().any(|arg| arg == FLAG)
}

/// Vale para este executável: se o app mudou de pasta, o registro antigo não conta.
pub fn enabled() -> bool {
    std::env::current_exe().is_ok_and(|exe| os::startup::enabled(&exe, FLAG))
}

pub fn set(on: bool) -> Result<()> {
    os::startup::set(&std::env::current_exe()?, FLAG, on)
}

/// Ao ligar o PC, o Wi-Fi demora alguns segundos. Volta quando há rede ou acaba a paciência.
pub fn wait_for_network() {
    let started = Instant::now();
    while started.elapsed() < PATIENCE && !reachable() {
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn reachable() -> bool {
    let addresses = ("store.steampowered.com", 443).to_socket_addrs();
    addresses.is_ok_and(|mut list| list.any(|to| TcpStream::connect_timeout(&to, Duration::from_secs(2)).is_ok()))
}
