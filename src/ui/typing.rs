//! Texto digitado, em qualquer campo do app. Vem do teclado de verdade ou, com o controle na mão, do virtual.
//!
//! Um campo novo só precisa aparecer em [`Launcher::typed`]; o teclado virtual se abre sozinho para ele.
use crate::ui::{
    Launcher,
    keyboard::{Key, Keyboard},
    panels::Panel,
};
use gpui::{Bounds, Context, Pixels, Point, UTF16Selection, Window};
use infinity::{
    gamepad::{Action, Model},
    sound::Cue,
    system::input::{self, Key as Press},
};
use std::ops::Range;

/// O que vem do Windows, com acentos e teclas mortas. O cursor fica sempre no fim.
impl gpui::EntityInputHandler for Launcher {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let units: Vec<u16> = self.typed()?.encode_utf16().collect();
        Some(String::from_utf16_lossy(units.get(range)?))
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let end = self.typed()?.encode_utf16().count();
        Some(UTF16Selection { range: end..end, reversed: false })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, new: &str, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.typed() {
            text.extend(new.chars().filter(|c| !c.is_control()));
            self.text_changed();
            cx.notify();
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        _: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

impl Launcher {
    /// O campo que recebe o texto agora.
    pub fn typed(&mut self) -> Option<&mut String> {
        let in_shop = self.in_shop();
        match self.panels.last_mut() {
            Some(panel) => panel.text_mut(),
            None if in_shop => self.shop.typing.then_some(&mut self.shop.query),
            None => self.searching.then_some(&mut self.query),
        }
    }

    pub fn text_changed(&mut self) {
        if !self.panels.is_empty() {
            self.search_matches();
        } else if self.in_shop() {
            self.search_shops();
        } else {
            self.selected = 0;
            self.order.clear();
            self.reorder(None);
            self.motion.list = 0.;
        }
    }

    pub fn start_search(&mut self) {
        if self.in_shop() {
            self.shop.typing = true;
            return;
        }
        self.searching = true;
        if !self.grid {
            self.set_grid(true);
        }
    }

    /// Termina a digitação de uma busca e deixa os resultados.
    pub fn leave_field(&mut self) {
        self.searching = false;
        if self.in_shop() {
            self.shop.leave_field();
        }
    }

    /// Ação vinda do controle: um campo aberto com ele na mão ganha o teclado virtual.
    pub fn pad_action(&mut self, action: Action, model: Model, window: &mut Window, cx: &mut Context<Self>) {
        let arrived = self.pad.replace(model).is_none();
        self.hide_cursor = true;
        let before = self.field();
        if arrived && before.is_some() && self.keyboard.is_none() {
            // Estava digitando no teclado e pegou o controle.
            self.open_keyboard();
            return cx.notify();
        }
        self.act(action, window, cx);
        if self.on_web() {
            // O teclado da página abre por outro caminho.
            return;
        }
        let after = self.field();
        if after.is_none() {
            self.keyboard = None;
        } else if after != before {
            self.open_keyboard();
        }
    }

    /// Identifica o campo aberto pela altura em que ele está na pilha de painéis.
    fn field(&mut self) -> Option<usize> {
        self.typed().is_some().then_some(self.panels.len())
    }

    pub fn open_keyboard(&mut self) {
        self.keyboard = Some(Keyboard::default());
        self.cue(Cue::Open);
    }

    pub fn keyboard_action(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let Some(keyboard) = &mut self.keyboard else { return };
        let key = match action {
            Action::Confirm => keyboard.current(),
            Action::Options => Key::Erase,
            Action::Favorite => Key::Space,
            Action::Menu => Key::Done,
            // Os botões de cima e os gatilhos: aqui não há abas nem letras para pular.
            Action::PreviousTab | Action::PreviousLetter => Key::Shift,
            Action::NextTab | Action::NextLetter => Key::Symbols,
            Action::Back => {
                self.keyboard = None;
                if self.panels.is_empty() {
                    self.leave_field();
                }
                return;
            }
            _ => return keyboard.step(action),
        };
        self.press_key(key, window, cx);
    }

    pub fn press_key(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        let Some(keyboard) = &mut self.keyboard else { return };
        match key {
            Key::Shift => keyboard.upper = !keyboard.upper,
            Key::Symbols => keyboard.symbols = !keyboard.symbols,
            Key::Char(c) => {
                // Como nos celulares, a maiúscula vale para uma letra só.
                keyboard.upper = false;
                self.put(c);
            }
            Key::Space => self.put(' '),
            Key::Erase if self.on_web() => self.write_on_page(|| input::press(Press::Backspace)),
            Key::Erase => self.write(|text| _ = text.pop()),
            Key::Done => self.finish_typing(window, cx),
        }
    }

    fn put(&mut self, c: char) {
        if self.on_web() {
            return self.write_on_page(|| input::write(c));
        }
        self.write(|text| text.push(c));
    }

    fn write(&mut self, change: impl FnOnce(&mut String)) {
        if let Some(text) = self.typed() {
            change(text);
            self.text_changed();
        }
    }

    fn finish_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keyboard = None;
        match self.panels.last() {
            None => self.leave_field(),
            Some(Panel::Web) => self.write_on_page(|| input::press(Press::Enter)),
            // Só têm o campo: terminar de escrever já é confirmar.
            Some(Panel::Edit { .. } | Panel::Key { .. } | Panel::Retro { .. } | Panel::Address { .. }) => {
                self.confirm_panel(window, cx)
            }
            Some(_) => {}
        }
    }
}
