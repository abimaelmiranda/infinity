//! Os painéis abertos, do mais antigo para o que está na frente.
use super::Panel;
use std::ops::{Deref, DerefMut};

#[derive(Default)]
pub struct Panels(Vec<Panel>);

impl Deref for Panels {
    type Target = Vec<Panel>;

    fn deref(&self) -> &Vec<Panel> {
        &self.0
    }
}

impl DerefMut for Panels {
    fn deref_mut(&mut self) -> &mut Vec<Panel> {
        &mut self.0
    }
}

impl Panels {
    /// Fecha tudo e abre só este.
    pub fn replace(&mut self, panel: Panel) {
        self.0 = vec![panel];
    }

    /// Jogo com a tela de detalhes aberta, mesmo que haja uma gaveta por cima.
    pub fn page(&self) -> Option<&str> {
        self.iter().find_map(|panel| match panel {
            Panel::Page { id, .. } => Some(id.as_str()),
            _ => None,
        })
    }

    /// Volta para a tela de detalhes ou, sem ela, para a biblioteca.
    pub fn close_drawers(&mut self) {
        self.retain(|panel| matches!(panel, Panel::Page { .. }));
    }

    /// Posição da tela cheia mais recente.
    pub fn screen(&self) -> Option<usize> {
        self.iter().rposition(Panel::is_screen)
    }

    /// Fecha as gavetas que estão sobre a tela cheia mais recente.
    pub fn back_to_screen(&mut self) {
        let screen = self.screen().unwrap_or(0);
        self.truncate(screen + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Panel {
        Panel::Page { id: "steam:1".into(), selected: 0, size: None }
    }

    #[test]
    fn gavetas_fecham_e_os_detalhes_ficam() {
        let mut panels = Panels::default();
        panels.push(page());
        panels.push(Panel::Options { id: "steam:1".into(), selected: 0 });
        assert_eq!(panels.page(), Some("steam:1"));
        panels.close_drawers();
        assert!(panels.len() == 1 && panels.page().is_some());
        panels.replace(Panel::Menu { selected: 0 });
        panels.close_drawers();
        assert!(panels.is_empty());
    }

    #[test]
    fn volta_ate_a_tela_mais_recente() {
        let mut panels = Panels::default();
        panels.push(page());
        panels.push(Panel::Settings { section: 0, inside: false, selected: 0 });
        panels.push(Panel::Menu { selected: 0 });
        assert_eq!(panels.screen(), Some(1));
        panels.back_to_screen();
        assert_eq!(panels.len(), 2);
    }
}
