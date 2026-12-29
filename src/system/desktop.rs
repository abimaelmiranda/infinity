//! Janelas: a do jogo, para achar, trazer de volta e fechar, e as nossas, para ficarem por cima dele.
//!
//! O Wayland não deixa um programa ver as janelas dos outros. Lá, sem uma saída como o XWayland, nada é
//! encontrado: o jogo abre e conta tempo, mas sem o painel do Home.
use super::{os, process};
use anyhow::Result;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::time::{Duration, Instant};

/// Uma janela nossa, como o sistema a chama. Pode andar entre threads.
pub type Handle = os::desktop::Handle;

/// Por quanto tempo vigiar um jogo que recebeu o pedido de fechar.
const CLOSE_WATCH: Duration = Duration::from_secs(60);
const CLOSE_POLL: Duration = Duration::from_millis(250);
/// A janela que volta e fica esse tempo não é a de uma despedida.
const CLOSE_RETURN: Duration = Duration::from_secs(2);

/// Janela principal de um jogo e o processo dono dela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameWindow {
    window: os::desktop::Window,
    pub pid: u32,
}

impl GameWindow {
    /// A janela na frente, se for de um desses processos; senão, a maior deles.
    pub fn find(pids: &[u32]) -> Option<Self> {
        let ours = |window: &Self| pids.contains(&window.pid);
        if let Some(front) = os::desktop::front().and_then(Self::of).filter(ours) {
            return Some(front);
        }
        let windows = os::desktop::visible().into_iter().filter_map(Self::of).filter(ours);
        windows.filter(|game| game.window.area() > 0).max_by_key(|game| game.window.area())
    }

    fn of(window: os::desktop::Window) -> Option<Self> {
        Some(Self { window, pid: window.pid()? })
    }

    /// Traz para a frente. Alguns sistemas só obedecem se a janela da frente for nossa.
    pub fn focus(self) {
        self.window.focus();
    }

    /// Monitor em que ela está, com o número que o GPUI usa.
    pub fn monitor(self) -> Option<u64> {
        self.window.monitor()
    }

    pub fn exists(self) -> bool {
        self.window.exists()
    }

    /// Pede para fechar, como o X da janela, e fica de olho: o jogo ainda pode salvar ou perguntar, mas há os
    /// que destroem a janela e a criam de novo, sem nunca terminar.
    /// Bloqueia até o jogo decidir. `true` quando ele voltou e precisou ser encerrado.
    pub fn close_for_good(self) -> Result<bool> {
        let kind = self.window.kind();
        self.window.close();
        let asked = Instant::now();
        let mut back: Option<Instant> = None;
        while asked.elapsed() < CLOSE_WATCH {
            std::thread::sleep(CLOSE_POLL);
            // Com a mesma janela aberta, o jogo pode estar perguntando ou salvando.
            let again = !self.exists()
                && os::desktop::visible()
                    .into_iter()
                    .any(|window| window.pid() == Some(self.pid) && window.kind() == kind);
            match back {
                _ if !again => back = None,
                None => back = Some(Instant::now()),
                Some(since) if since.elapsed() >= CLOSE_RETURN => return self.kill().map(|()| true),
                Some(_) => {}
            }
        }
        Ok(false)
    }

    /// Encerra na hora, para jogos que ignoram o pedido.
    pub fn kill(self) -> Result<()> {
        process::kill(self.pid)
    }
}

/// Qual desses processos é o dono da janela na frente.
pub fn in_front(pids: &[u32]) -> Option<u32> {
    os::desktop::front().and_then(os::desktop::Window::pid).filter(|pid| pids.contains(pid))
}

/// Monitor da janela que está na frente, com o número que o GPUI usa. `None` quando não dá para saber.
pub fn front_monitor() -> Option<u64> {
    os::desktop::front_monitor()
}

/// `None` em um sistema de janelas que o app não conhece.
pub fn handle(window: &impl HasWindowHandle) -> Option<Handle> {
    let handle: RawWindowHandle = window.window_handle().ok()?.as_raw();
    os::desktop::handle(handle)
}

/// Esta janela nossa é a que está na frente.
pub fn has_focus(window: Handle) -> bool {
    os::desktop::has_focus(window)
}

/// Devolve o teclado a esta janela, depois de ele estar em uma página da web dentro dela.
pub fn take_focus(window: Handle) {
    os::desktop::take_focus(window);
}

/// Põe por cima das outras uma janela nossa que acabou de abrir.
pub fn come_forward(window: Handle) {
    os::desktop::come_forward(window);
}

/// Deixa um programa que abrimos ir para a frente. Só vale enquanto a janela da frente é nossa.
pub fn give_way(pid: u32) {
    os::desktop::give_way(pid);
}

/// Estica uma janela nossa até as bordas do monitor, por cima das outras.
pub fn fill_monitor(window: Handle) {
    os::desktop::fill_monitor(window);
}

/// Deixa uma janela nossa só para olhar: o mouse passa direto e ela nunca pega o foco do jogo.
pub fn make_ghost(window: Handle) {
    os::desktop::make_ghost(window);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Abre uma janela pelo PowerShell e espera ela aparecer.
    #[cfg(windows)]
    fn start(script: &str) -> (std::process::Child, GameWindow) {
        let script = format!("Add-Type -AssemblyName System.Windows.Forms; {script}");
        let child = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &script]).spawn();
        let child = child.unwrap();
        let window = loop {
            std::thread::sleep(Duration::from_millis(200));
            let forms = os::desktop::visible().into_iter().filter(|window| window.kind().starts_with("WindowsForms"));
            if let Some(found) = forms.filter_map(GameWindow::of).find(|window| window.pid == child.id()) {
                break found;
            }
        };
        (child, window)
    }

    /// O LARP só escuta o X da janela; um `WM_CLOSE` direto tira a tela cheia e ele continua aberto.
    #[test]
    #[cfg(windows)]
    #[ignore = "mostra janelas na tela"]
    fn fecha_quem_so_escuta_o_x_e_quem_nao_tem_borda() {
        let like_larp = "Add-Type -ReferencedAssemblies System.Windows.Forms -TypeDefinition 'using System; \
             using System.Windows.Forms; public class Larp : Form { protected override void WndProc(ref Message m) { \
             if (m.Msg == 0x112 && ((int)m.WParam & 0xFFF0) == 0xF060) Environment.Exit(7); \
             if (m.Msg != 0x10) base.WndProc(ref m); } }'; [void](New-Object Larp).ShowDialog()";
        let borderless = "$f = New-Object Windows.Forms.Form; $f.FormBorderStyle = 'None'; [void]$f.ShowDialog()";
        for (script, code) in [(like_larp, 7), (borderless, 0)] {
            let (mut child, window) = start(script);
            window.window.close();
            let asked = Instant::now();
            let status = loop {
                match child.try_wait().unwrap() {
                    Some(status) => break status.code(),
                    None if asked.elapsed() > Duration::from_secs(10) => break None,
                    None => std::thread::sleep(CLOSE_POLL),
                }
            };
            _ = child.kill();
            assert_eq!(status, Some(code), "{script}");
        }
    }

    /// Abre janelas de verdade por alguns segundos.
    #[test]
    #[cfg(windows)]
    #[ignore = "mostra janelas na tela"]
    fn encerra_quem_volta_e_respeita_quem_pergunta() {
        let back = "while ($true) { $f = New-Object Windows.Forms.Form; [void]$f.ShowDialog() }";
        let asks =
            "$f = New-Object Windows.Forms.Form; $f.Add_FormClosing({ $_.Cancel = $true }); [void]$f.ShowDialog()";
        let (mut asking, window) = start(asks);
        let watching = std::thread::spawn(move || window.close_for_good());
        let (mut returning, window) = start(back);
        assert!(window.close_for_good().unwrap());
        returning.wait().unwrap();
        std::thread::sleep(Duration::from_secs(5));
        assert!(asking.try_wait().unwrap().is_none() && !watching.is_finished(), "não pode encerrar quem pergunta");
        asking.kill().unwrap();
        asking.wait().unwrap();
    }

    #[test]
    fn processo_sem_janela_nao_vira_jogo() {
        assert_eq!(GameWindow::find(&[]), None);
    }
}
