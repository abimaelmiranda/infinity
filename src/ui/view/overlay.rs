//! Desenho do painel sobre o jogo.
use crate::ui::{
    Launcher,
    closing::Closing,
    overlay::Choice,
    theme::ink_on,
    view::{
        library::bar,
        style::{MARGIN, Style, alpha},
        text::played,
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, Context, Div, FontWeight, MouseButton, ObjectFit, Window, div, ease_out_quint,
    linear_color_stop, linear_gradient, prelude::*, rgb,
};
use infinity::{
    gamepad::Action,
    model::{ArtKind, now},
    system::{self, clock},
    t,
};
use std::time::Duration;

const WIDTH: f32 = 760.;

impl Launcher {
    pub fn overlay_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.overlay.as_ref()?;
        system::show_cursor(!self.hide_cursor);
        let s = self.style(window);
        let ground = rgb(s.theme.ground);
        let quick = |millis| Animation::new(Duration::from_millis(millis)).with_easing(ease_out_quint());
        let panel = div()
            .absolute()
            .left_0()
            .h_full()
            .w(s.px(WIDTH))
            .bg(alpha(rgb(s.theme.panel), 0.97))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .px(s.px(64.))
            .py(s.px(56.))
            .flex()
            .flex_col()
            .justify_between()
            .child(self.overlay_game(s))
            .child(self.overlay_choices(s, cx))
            .child(self.overlay_status(s));
        Some(
            div()
                .size_full()
                .relative()
                .overflow_hidden()
                .text_color(rgb(s.theme.text))
                .font_family(super::BODY)
                .text_size(s.px(22.))
                .on_mouse_move(cx.listener(|launcher, _, _, cx| {
                    if std::mem::take(&mut launcher.hide_cursor) {
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|launcher, _, _, cx| launcher.overlay_action(Action::Back, cx)),
                )
                .child(
                    div()
                        .absolute()
                        .size_full()
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(alpha(ground, 0.85), 0.35),
                            linear_color_stop(alpha(ground, 0.3), 1.),
                        ))
                        .with_animation("véu do jogo", quick(260), |d, t| d.opacity(t)),
                )
                .child(panel.with_animation("painel do jogo", quick(320), move |d, t| d.left(s.px(-WIDTH * (1. - t)))))
                .children(self.monitor_cards(s).map(|cards| {
                    cards
                        .absolute()
                        .left(s.px(WIDTH + MARGIN / 2.))
                        .right(s.px(MARGIN / 2.))
                        .bottom(s.px(120.))
                        .with_animation("medições", quick(420), |d, t| d.opacity(t))
                }))
                .child(self.hints(s).left(s.px(WIDTH + MARGIN / 2.)))
                .children(self.toast_view(s))
                .into_any_element(),
        )
    }

    fn overlay_game(&mut self, s: Style) -> Div {
        let Some(running) = &self.running else { return div() };
        let (title, since) = (running.title.clone(), running.since);
        let game = self.library.get(&running.id).cloned();
        let session = now().saturating_sub(since);
        let total = game.as_ref().map_or(0, |game| game.playtime_secs) + session;
        let cover = self.picture(&game.and_then(|game| game.art.cover), ArtKind::Cover);
        let fact = |label: &'static str, value: String| {
            div()
                .flex()
                .gap(s.px(10.))
                .child(div().text_color(rgb(s.theme.muted)).child(label))
                .child(div().child(value))
        };
        div()
            .flex()
            .gap(s.px(32.))
            .children(cover.map(|image| {
                div()
                    .flex_none()
                    .w(s.px(170.))
                    .h(s.px(255.))
                    .rounded(s.px(s.theme.radius))
                    .overflow_hidden()
                    .child(image.size_full().object_fit(ObjectFit::Cover))
            }))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(s.px(12.))
                    .child(
                        div()
                            .font_family(s.theme.display)
                            .font_weight(FontWeight::BOLD)
                            .text_size(s.px(42.))
                            .line_height(s.px(58.))
                            .line_clamp(3)
                            .child(title),
                    )
                    .child(fact(t!("Agora"), played(session.max(1))))
                    .child(fact(t!("No total"), played(total.max(1)))),
            )
    }

    fn overlay_choices(&self, s: Style, cx: &mut Context<Self>) -> Div {
        let Some(overlay) = &self.overlay else { return div() };
        let list = Choice::LIST.into_iter().enumerate().map(|(index, choice)| {
            let active = index == overlay.selected;
            let ink = if active { ink_on(s.accent) } else { rgb(s.theme.text) };
            let (label, detail) = match choice {
                Choice::Resume => (t!("Voltar ao jogo"), String::new()),
                Choice::Volume => {
                    (t!("Volume"), overlay.volume.map_or(t!("sem saída de som").into(), |v| format!("{v}%")))
                }
                Choice::Freeze => {
                    (t!("Pausar o jogo com o painel aberto"), if self.freezes() { t!("sim") } else { t!("não") }.into())
                }
                Choice::Counter => (t!("Contador de desempenho"), self.counter_label().into()),
                Choice::Library => (t!("Ir para a biblioteca"), String::new()),
                Choice::Close => match overlay.closing {
                    _ if overlay.game.is_none() => (t!("Fechar o jogo"), t!("janela não encontrada").into()),
                    Closing::No => (t!("Fechar o jogo"), String::new()),
                    Closing::Asked => (t!("Confirme para fechar"), t!("o que não foi salvo se perde").into()),
                    closing if closing.is_stuck() => (t!("Forçar o fechamento"), t!("ele não respondeu").into()),
                    Closing::Sent(_) => (t!("Fechando…"), String::new()),
                },
            };
            let volume = overlay.volume.filter(|_| choice == Choice::Volume);
            div()
                .id(("escolha", index))
                .cursor_pointer()
                .h(s.px(76.))
                .px(s.px(24.))
                .flex()
                .items_center()
                .justify_between()
                .gap(s.px(20.))
                .rounded(s.px(s.theme.radius))
                .text_color(ink)
                .when(active, |d| d.bg(s.glow()))
                .when(!active, |d| d.hover(|d| d.bg(s.veil(0x12))))
                .child(div().flex_none().text_size(s.px(26.)).child(label))
                .children(volume.map(|level| {
                    let track = div().flex_1().h(s.px(8.)).rounded_full().bg(alpha(ink, 0.25));
                    track.child(div().h_full().w(gpui::relative(f32::from(level) / 100.)).rounded_full().bg(ink))
                }))
                .child(div().flex_none().text_size(s.px(20.)).text_color(alpha(ink, 0.75)).child(detail))
                .on_click(cx.listener(move |launcher, _, _, cx| launcher.overlay_click(index, cx)))
        });
        div().flex().flex_col().gap(s.px(6.)).children(list)
    }

    /// Relógio, bateria e o download em andamento.
    fn overlay_status(&self, s: Style) -> Div {
        let (time, date) = clock::read();
        let battery = self.overlay.as_ref().and_then(|overlay| overlay.battery);
        let download = self.library.games.iter().find_map(|game| {
            let (status, fraction) = self.install_status(&game.id)?;
            Some((game.title.clone(), status, fraction))
        });
        div()
            .flex()
            .flex_col()
            .gap(s.px(24.))
            .children(download.map(|(title, status, fraction)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(s.px(8.))
                    .child(div().truncate().child(title))
                    .child(bar(fraction, s))
                    .child(div().text_size(s.px(18.)).text_color(rgb(s.theme.muted)).child(status))
            }))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(div().font_family(s.theme.display).text_size(s.px(52.)).line_height(s.px(56.)).child(time))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_end()
                            .text_color(rgb(s.theme.muted))
                            .child(date)
                            .children(battery.map(|level| t!("Bateria do controle {level}", level))),
                    ),
            )
    }
}
