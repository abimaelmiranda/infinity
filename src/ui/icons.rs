//! Ícones embutidos no executável. A origem e a licença de cada um estão em `assets/icons/LICENCAS.md`.
use crate::ui::view::style::Style;
use gpui::{Rgba, Svg, prelude::*, rgb, svg};
use infinity::{gamepad::Model, model::Source, tab::Tab};

/// Desenho de uma cor só, pintado na hora.
#[derive(Clone, Copy, PartialEq)]
pub struct Icon(&'static [u8]);

impl Icon {
    pub fn view(self, size: f32, color: Rgba, s: Style) -> Svg {
        svg().data(self.0).flex_none().size(s.px(size)).text_color(color)
    }
}

/// Um arquivo que não existe vira erro de compilação.
macro_rules! icons {
    ($($name:ident = $file:literal;)*) => {
        $(pub const $name: Icon = Icon(include_bytes!(concat!("../../assets/icons/", $file, ".svg")));)*
    };
}

icons! {
    ALL = "interface/all";
    INSTALLED = "interface/installed";
    FAVORITES = "interface/favorites";
    STEAM = "interface/steam";
    EPIC = "interface/epic";
    COMPUTER = "interface/computer";
    HIDDEN = "interface/hidden";
    STAR = "interface/star";
    CHECK = "interface/check";
    DOWN = "interface/down";
    UP = "interface/up";
    SHOP = "interface/shop";
    EMULATED = "interface/emulated";
    SEARCH = "interface/search";
}

pub fn of_tab(tab: Tab) -> Icon {
    match tab {
        Tab::Games => ALL,
        Tab::Favorites => FAVORITES,
        Tab::Installed => INSTALLED,
        Tab::Steam => STEAM,
        Tab::Epic => EPIC,
        Tab::Computer => COMPUTER,
        Tab::Emulated | Tab::Console(_) | Tab::Recompiled => EMULATED,
        Tab::Hidden => HIDDEN,
        Tab::Shop => SHOP,
    }
}

pub fn of_source(source: Source) -> Icon {
    match source {
        Source::Steam => STEAM,
        Source::Epic => EPIC,
        Source::Manual => COMPUTER,
    }
}

mod xbox {
    use super::Icon;
    icons! {
        A = "xbox/a"; B = "xbox/b"; X = "xbox/x"; Y = "xbox/y"; MENU = "xbox/menu";
        LB = "xbox/lb"; RB = "xbox/rb"; LT = "xbox/lt"; RT = "xbox/rt";
        SIDES = "xbox/sides"; DOWN = "xbox/down";
    }
}

mod playstation {
    use super::Icon;
    icons! {
        CROSS = "playstation/cross"; CIRCLE = "playstation/circle"; SQUARE = "playstation/square";
        TRIANGLE = "playstation/triangle"; OPTIONS = "playstation/options";
        L1 = "playstation/l1"; R1 = "playstation/r1"; L2 = "playstation/l2"; R2 = "playstation/r2";
        SIDES = "playstation/sides"; DOWN = "playstation/down";
    }
}

mod keyboard {
    use super::Icon;
    icons! {
        ENTER = "keyboard/enter"; ESCAPE = "keyboard/escape"; TAB = "keyboard/tab"; O = "keyboard/o";
        F = "keyboard/f"; M = "keyboard/m"; Q = "keyboard/q"; E = "keyboard/e";
        PAGE_UP = "keyboard/page-up"; PAGE_DOWN = "keyboard/page-down"; SLASH = "keyboard/slash";
        LEFT = "keyboard/left"; RIGHT = "keyboard/right"; DOWN = "keyboard/down";
    }
}

/// O que se aperta, sem dizer em qual aparelho.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Confirm,
    Back,
    Options,
    Favorite,
    Menu,
    /// O mesmo botão do menu, que fecha os painéis de uma vez.
    Close,
    Tabs,
    Sides,
    Jump,
    Down,
    Search,
    /// Maiúscula no teclado virtual, que só o controle usa.
    Shift,
    Symbols,
}

impl Press {
    /// Ícones no aparelho em uso, com a cor do botão quando ele tem uma. `None` é o teclado.
    /// Vazio quando o aparelho não tem como fazer isso.
    pub fn icons(self, pad: Option<Model>) -> Vec<(Icon, Option<Rgba>)> {
        let plain = |icons: &[Icon]| icons.iter().map(|icon| (*icon, None)).collect();
        let colored = |icon, color| vec![(icon, Some(rgb(color)))];
        match pad {
            None => plain(match self {
                Press::Confirm => &[keyboard::ENTER],
                Press::Back => &[keyboard::ESCAPE],
                Press::Options => &[keyboard::O],
                Press::Favorite => &[keyboard::F],
                Press::Menu => &[keyboard::M],
                Press::Close => &[keyboard::TAB],
                Press::Tabs => &[keyboard::Q, keyboard::E],
                Press::Sides => &[keyboard::LEFT, keyboard::RIGHT],
                Press::Jump => &[keyboard::PAGE_UP, keyboard::PAGE_DOWN],
                Press::Down => &[keyboard::DOWN],
                Press::Search => &[keyboard::SLASH],
                Press::Shift | Press::Symbols => &[],
            }),
            Some(Model::Xbox) => match self {
                Press::Confirm => colored(xbox::A, 0x6cbf4f),
                Press::Back => colored(xbox::B, 0xe8605a),
                Press::Options => colored(xbox::X, 0x4f9fe8),
                Press::Favorite => colored(xbox::Y, 0xe6b422),
                Press::Menu | Press::Close => plain(&[xbox::MENU]),
                Press::Tabs => plain(&[xbox::LB, xbox::RB]),
                Press::Shift => plain(&[xbox::LB]),
                Press::Symbols => plain(&[xbox::RB]),
                Press::Sides => plain(&[xbox::SIDES]),
                Press::Jump => plain(&[xbox::LT, xbox::RT]),
                Press::Down => plain(&[xbox::DOWN]),
                Press::Search => Vec::new(),
            },
            Some(Model::PlayStation) => match self {
                Press::Confirm => colored(playstation::CROSS, 0x6f9fe0),
                Press::Back => colored(playstation::CIRCLE, 0xe8605a),
                Press::Options => colored(playstation::SQUARE, 0xd67fbf),
                Press::Favorite => colored(playstation::TRIANGLE, 0x3fb894),
                Press::Menu | Press::Close => plain(&[playstation::OPTIONS]),
                Press::Tabs => plain(&[playstation::L1, playstation::R1]),
                Press::Shift => plain(&[playstation::L1]),
                Press::Symbols => plain(&[playstation::R1]),
                Press::Sides => plain(&[playstation::SIDES]),
                Press::Jump => plain(&[playstation::L2, playstation::R2]),
                Press::Down => plain(&[playstation::DOWN]),
                Press::Search => Vec::new(),
            },
        }
    }
}
