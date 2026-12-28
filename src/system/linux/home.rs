//! O botão Home. O Linux entrega o controle a qualquer programa, com ou sem foco.
use anyhow::Result;
use gilrs::{Button, EventType, Gilrs};
use std::time::Duration;

pub fn watch(send: impl Fn() -> bool) {
    let Ok(mut gilrs) = Gilrs::new() else { return };
    loop {
        let event = gilrs.next_event_blocking(Some(Duration::from_secs(60)));
        if event.is_some_and(|event| matches!(event.event, EventType::ButtonPressed(Button::Mode, _))) && !send() {
            return;
        }
    }
}

pub fn is_shared() -> bool {
    false
}

pub fn share(_on: bool) -> Result<()> {
    Ok(())
}
