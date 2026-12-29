//! Fechar o jogo pelo painel do Home: primeiro com um pedido e, se ele não obedecer, à força.
use crate::ui::{Launcher, Msg};
use infinity::{sound::Cue, system::desktop::GameWindow, t};
use std::time::{Duration, Instant};

/// Depois disso, um jogo que ignorou o pedido pode ser encerrado à força.
const PATIENCE: Duration = Duration::from_secs(5);
/// Um pedido mais velho que isso foi recusado dentro do jogo; o próximo começa do zero.
const FORGET: Duration = Duration::from_secs(60);

/// Fechar pede confirmação, e só depois de esperar oferece a força.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Closing {
    No,
    Asked,
    Sent(Instant),
}

impl Closing {
    /// O pedido continua valendo quando o painel fecha e abre de novo.
    pub fn since(asked: Option<Instant>) -> Self {
        asked.filter(|asked| asked.elapsed() < FORGET).map_or(Closing::No, Closing::Sent)
    }

    pub fn is_stuck(self) -> bool {
        matches!(self, Closing::Sent(since) if since.elapsed() >= PATIENCE)
    }
}

impl Launcher {
    pub fn close_game(&mut self) {
        self.cue(Cue::Confirm);
        let (Some(overlay), Some(running)) = (&mut self.overlay, &mut self.running) else { return };
        // O jogo pode ter trocado de janela desde que o painel abriu.
        overlay.game = overlay.game.filter(|game| game.exists()).or_else(|| GameWindow::find(&running.pids));
        let Some(game) = overlay.game else { return };
        match overlay.closing {
            Closing::No => overlay.closing = Closing::Asked,
            Closing::Asked => {
                // Parado ele não veria o pedido.
                overlay.frozen = None;
                let now = Instant::now();
                (overlay.closing, running.asked_to_close) = (Closing::Sent(now), Some(now));
                let title = running.title.clone();
                self.background(move |_, tx| {
                    let notice = match game.close_for_good() {
                        Ok(true) => t!("{title} não fechou como esperado e foi encerrado", title),
                        Ok(false) => return,
                        Err(error) => format!("{error:#}"),
                    };
                    _ = tx.send_blocking(Msg::Notice(notice));
                });
            }
            closing if closing.is_stuck() => self.report(game.kill()),
            Closing::Sent(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pedido_antigo_e_esquecido() {
        let ago = |seconds| Instant::now().checked_sub(Duration::from_secs(seconds));
        assert_eq!(Closing::since(None), Closing::No);
        assert!(!Closing::since(ago(1)).is_stuck());
        assert!(Closing::since(ago(10)).is_stuck());
        assert_eq!(Closing::since(ago(61)), Closing::No);
    }
}
