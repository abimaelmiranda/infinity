//! Mostra por alguns segundos o que chega do controle, para achar drift ou botão trocado.
//! O Windows só entrega os eventos a uma janela em foco; no terminal, deixe-o na frente.
use std::time::{Duration, Instant};

fn main() {
    let Ok(mut gilrs) = gilrs::Gilrs::new() else { return println!("sem suporte a controle") };
    for (_, pad) in gilrs.gamepads() {
        println!("{} ({:?})", pad.name(), pad.power_info());
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(8) {
        if let Some(event) = gilrs.next_event_blocking(Some(Duration::from_millis(200))) {
            println!("{:>5} ms  {:?}", start.elapsed().as_millis(), event.event);
        }
    }
}
