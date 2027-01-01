//! O que fica em volta da biblioteca: abas, relógio, dicas, avisos, abertura e tela de lançamento.
use crate::ui::{
    Launcher,
    icons::Press,
    panels::{Panel, setup::Step},
    theme::Layout,
    view::style::{MARGIN, Style},
};
use gpui::{Context, Div, div, prelude::*, rgb};
use infinity::{gamepad::Model, settings::Buttons, sound::Cue, system::clock, t, tab::Tab};

impl Launcher {
    pub fn top_bar(&self, s: Style, cx: &mut Context<Self>) -> Div {
        let tabs = div().flex().gap(s.px(36.)).children(self.tabs().into_iter().enumerate().map(|(index, tab)| {
            let active = tab == self.tab;
            div()
                .id(("aba", index))
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap(s.px(6.))
                .font_family(s.theme.display)
                .text_size(s.px(24.))
                .text_color(rgb(if active { s.theme.text } else { s.theme.soft }))
                .child(tab.label())
                .child(div().h(s.px(3.)).w_full().when(active, |d| d.bg(s.glow())))
                .on_click(cx.listener(move |launcher, _, _, cx| launcher.click_tab(tab, cx)))
        }));
        div()
            .absolute()
            .top(s.px(44.))
            .left(s.px(MARGIN))
            .right(s.px(MARGIN))
            .flex()
            .items_center()
            .justify_between()
            .child(tabs)
            .children((self.settings.filters.count() > 0 && !matches!(self.tab, Tab::Hidden | Tab::Shop)).then(|| {
                div()
                    .id("filtros-ativos")
                    .cursor_pointer()
                    .px(s.px(10.))
                    .text_size(s.px(20.))
                    .text_color(s.accent)
                    .child(self.filter_badge())
                    .on_click(cx.listener(|launcher, _, _, cx| {
                        launcher.open_library_tools();
                        cx.notify();
                    }))
            }))
            .child(self.clock(s))
    }

    pub fn click_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.set_tab(tab);
        self.cue(Cue::Move);
        cx.notify();
    }

    /// O que está acontecendo, data e hora.
    pub fn clock(&self, s: Style) -> Div {
        let (time, date) = clock::read();
        let activity = match (&self.running, self.syncing > 0, self.downloading.is_running()) {
            (Some(running), _, _) if running.started => t!("Jogando {title}", title = running.title),
            (Some(running), _, _) => t!("Abrindo {title}…", title = running.title),
            (_, true, _) => t!("Sincronizando…").into(),
            (_, _, true) => t!("Baixando capas…").into(),
            _ if self.downloads.snapshot.items.iter().any(|item| {
                matches!(
                    item.status,
                    infinity::download_center::Status::Active | infinity::download_center::Status::Seeding
                )
            }) =>
            {
                self.download_badge()
            }
            _ => String::new(),
        };
        div()
            .flex()
            .items_center()
            .gap(s.px(28.))
            .child(
                div().text_size(s.px(20.)).text_color(rgb(s.theme.muted)).max_w(s.px(420.)).truncate().child(activity),
            )
            .child(div().text_size(s.px(20.)).text_color(rgb(s.theme.soft)).child(date))
            .child(div().font_family(s.theme.display).text_size(s.px(30.)).child(time))
    }

    pub fn hints(&self, s: Style) -> Div {
        let play = self.focused().map_or(t!("Jogar"), |game| self.play_label(game));
        let launching = self.running.as_ref().is_some_and(|running| !running.dismissed);
        let list: Vec<(Press, &str)> = match self.panels.last() {
            _ if self.overlay.is_some() => vec![(Press::Confirm, t!("Escolher")), (Press::Back, t!("Voltar ao jogo"))],
            _ if launching => vec![(Press::Back, t!("Voltar à biblioteca"))],
            // Os outros botões aparecem nas próprias teclas.
            _ if self.keyboard.is_some() => {
                vec![(Press::Confirm, t!("Digitar")), (Press::Back, t!("Fechar o teclado"))]
            }
            Some(Panel::Web) => self.web_hints(),
            Some(Panel::Product { .. }) => self.product_hints(),
            Some(Panel::Epic { .. }) => {
                vec![
                    (Press::Confirm, t!("Usar o que copiei")),
                    (Press::Options, t!("Abrir a página de novo")),
                    (Press::Back, t!("Voltar")),
                ]
            }
            Some(Panel::Steam { error: None, .. }) => vec![(Press::Back, t!("Cancelar"))],
            Some(Panel::Files { .. }) => vec![
                (Press::Confirm, t!("Abrir")),
                (Press::Back, t!("Voltar")),
                (Press::Jump, t!("Pular 10")),
                (Press::Close, t!("Fechar")),
            ],
            Some(Panel::Page { selected, .. }) => vec![
                (Press::Confirm, if *selected == 0 { play } else { t!("Confirmar") }),
                (Press::Options, t!("Opções")),
                (Press::Favorite, t!("Favoritar")),
                (Press::Back, t!("Voltar")),
            ],
            Some(Panel::Achievements { id, selected }) => {
                let item = self.achievements.list.get(*selected);
                let (by_hand, can_identify) = (self.marks_by_hand(id), self.can_identify(id));
                let confirm = match item {
                    Some(item) if self.achievements.is_veiled(item) => Some(t!("Ver o que é")),
                    Some(item) if by_hand && self.achievements.unlocked.contains_key(&item.id) => Some(t!("Desmarcar")),
                    Some(_) if by_hand => Some(t!("Marcar")),
                    None if can_identify => Some(t!("Escolher o jogo")),
                    _ => None,
                };
                let confirm = confirm.map(|text| (Press::Confirm, text));
                let change = (can_identify && item.is_some()).then_some((Press::Options, t!("Trocar o jogo")));
                confirm.into_iter().chain(change).chain([(Press::Back, t!("Voltar"))]).collect()
            }
            Some(Panel::Setup { step, .. }) => {
                let back = (*step != Step::Language || self.settings.welcomed).then_some((Press::Back, t!("Voltar")));
                let skip = (*step != Step::Ready).then_some((Press::Menu, t!("Pular tudo")));
                [(Press::Confirm, t!("Confirmar"))].into_iter().chain(back).chain(skip).collect()
            }
            Some(Panel::Tuning { .. }) => vec![(Press::Sides, t!("Mudar")), (Press::Back, t!("Voltar"))],
            Some(Panel::Edit { .. }) => {
                vec![(Press::Confirm, t!("Salvar")), (Press::Sides, t!("Mover o cursor")), (Press::Back, t!("Voltar"))]
            }
            Some(Panel::Artwork { .. }) => vec![(Press::Confirm, t!("Usar esta")), (Press::Back, t!("Voltar"))],
            Some(_) => vec![(Press::Confirm, t!("Confirmar")), (Press::Back, t!("Voltar"))],
            None if self.in_shop() => self.shop_hints(),
            None if self.searching => vec![(Press::Confirm, t!("Ver resultados")), (Press::Back, t!("Cancelar busca"))],
            None if self.order.is_empty() => vec![(Press::Menu, t!("Menu")), (Press::Tabs, t!("Trocar aba"))],
            None => vec![
                (Press::Confirm, play),
                (Press::Options, t!("Opções")),
                (Press::Favorite, t!("Favoritar")),
                (Press::Menu, t!("Menu")),
                if !self.grid && self.layout().vertical() {
                    (Press::Sides, t!("Trocar aba"))
                } else {
                    (Press::Tabs, t!("Trocar aba"))
                },
                match self.layout() {
                    _ if self.jumps_letters() => (Press::Jump, t!("Pular letra")),
                    _ if self.grid => (Press::Jump, t!("Pular 2 linhas")),
                    Layout::Channels => (Press::Jump, t!("Trocar página")),
                    _ => (Press::Jump, t!("Pular 5")),
                },
                match self.layout() {
                    _ if self.grid => (Press::Back, t!("Início")),
                    Layout::Row | Layout::Strip => (Press::Down, t!("Ver todos")),
                    _ => (Press::Search, t!("Buscar")),
                },
            ],
        };
        hint_bar(list, self.shown_pad(), s)
    }

    /// De que controle são os botões mostrados. A escolha das configurações não vale para o teclado.
    pub(super) fn shown_pad(&self) -> Option<Model> {
        self.pad.map(|model| match self.settings.buttons {
            Buttons::Auto => model,
            Buttons::Xbox => Model::Xbox,
            Buttons::Playstation => Model::PlayStation,
        })
    }

    fn web_hints(&self) -> Vec<(Press, &'static str)> {
        let outside = self.web.way_out().map(|label| (Press::Options, label));
        if self.pad.is_none() {
            return vec![(Press::Back, t!("Sair da página"))];
        }
        let list = [
            (Press::Confirm, t!("Clicar")),
            (Press::Favorite, t!("Teclado")),
            (Press::Back, t!("Voltar")),
            (Press::Tabs, t!("Página anterior ou seguinte")),
            (Press::Menu, t!("Sair da página")),
        ];
        list.into_iter().chain(outside).collect()
    }

    pub fn toast_view(&self, s: Style) -> Option<Div> {
        let (text, _) = self.toast.as_ref()?;
        Some(
            div().absolute().bottom(s.px(84.)).w_full().flex().justify_center().child(
                div()
                    .max_w(s.px(1100.))
                    .px(s.px(28.))
                    .py(s.px(14.))
                    .rounded(s.px(8.))
                    .bg(rgb(s.theme.text))
                    .text_color(rgb(s.theme.ground))
                    .child(text.clone()),
            ),
        )
    }
}

/// O que cada botão faz, no rodapé, com o desenho do aparelho em uso.
pub(super) fn hint_bar(list: Vec<(Press, &str)>, pad: Option<Model>, s: Style) -> Div {
    let hints = list.into_iter().map(|(press, label)| (press.icons(pad), label.to_string()));
    div()
        .absolute()
        .bottom(s.px(22.))
        .left(s.px(MARGIN))
        .flex()
        .gap(s.px(28.))
        .text_size(s.px(20.))
        .text_color(rgb(s.theme.soft))
        .children(hints.filter(|(icons, _)| !icons.is_empty()).map(|(icons, label)| {
            let icons = icons.into_iter().map(|(icon, color)| icon.view(44., color.unwrap_or(rgb(s.theme.text)), s));
            div().flex().items_center().gap(s.px(6.)).child(div().flex().children(icons)).child(label)
        }))
}
