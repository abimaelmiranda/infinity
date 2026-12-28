//! Preferências com vários valores: confirmar passa para o próximo.
use crate::ui::{
    Launcher,
    panels::{
        Row,
        commands::{Command, Commands},
        row,
        settings::Switch,
        switch,
    },
    theme::{self, Layout},
};
use infinity::{
    language::{Language, translate},
    settings::{Accent, Buttons, CardSize, Corner, CounterPlace, CounterStyle, CoverShape, MenuStyle, RowPlace, Sort},
    t,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Language,
    Theme,
    Sort,
    Menus,
    Accent,
    Layout,
    Row,
    Size,
    Shape,
    Buttons,
    Counter,
    /// Por cima ou dentro do jogo.
    Place,
    Corner,
}

impl Launcher {
    pub(super) fn buttons_label(&self) -> &'static str {
        match self.settings.buttons {
            Buttons::Auto => t!("os do controle em uso"),
            Buttons::Xbox => "Xbox",
            Buttons::Playstation => "PlayStation",
        }
    }

    pub(super) fn look_commands(&self) -> Commands {
        let settings = &self.settings;
        let theme = theme::find(&settings.theme);
        let (color, name) = match settings.accent {
            Accent::Cover => (None, t!("tirada da capa do jogo")),
            Accent::Theme => (Some(theme.accent), t!("a do tema")),
            Accent::Color(color) => {
                let name = theme::COLORS
                    .iter()
                    .find(|(_, known)| *known == color)
                    .map_or(t!("outra"), |found| translate(found.0));
                (Some(color), name)
            }
        };
        let place = match settings.row {
            RowPlace::Top => t!("em cima"),
            RowPlace::Middle => t!("no meio"),
            RowPlace::Bottom => t!("embaixo"),
        };
        let size = match settings.card_size {
            CardSize::Small => t!("pequenas"),
            CardSize::Medium => t!("médias"),
            CardSize::Large => t!("grandes"),
        };
        let menus = match settings.menus {
            MenuStyle::Side => t!("na lateral"),
            MenuStyle::Modal => t!("no centro da tela"),
        };
        let language = settings.language.map_or(t!("o do sistema"), Language::label);
        let mut rows = vec![
            (Command::Cycle(Look::Language), row(t!("Idioma"), language)),
            (Command::Cycle(Look::Theme), row(t!("Tema"), theme.name)),
            (Command::Cycle(Look::Accent), Row { color, ..row(t!("Cor principal"), name) }),
            (Command::Cycle(Look::Menus), row(t!("Menus"), menus)),
        ];
        if theme.layout != Layout::Row {
            let layout = if settings.classic { t!("fileira de capas") } else { t!("o do tema") };
            rows.push((Command::Cycle(Look::Layout), row(t!("Layout"), layout)));
        }
        if self.layout() == Layout::Row {
            rows.push((Command::Cycle(Look::Row), row(t!("Posição dos jogos"), place)));
        }
        if matches!(self.layout(), Layout::Row | Layout::Strip) {
            rows.push((Command::Cycle(Look::Size), row(t!("Tamanho das capas"), size)));
        }
        if self.layout() == Layout::Cross {
            let shape = match settings.cover_shape {
                CoverShape::Square => t!("quadradas"),
                CoverShape::Tall => t!("em pé"),
                CoverShape::Wide => t!("deitadas, com o logo"),
            };
            rows.push((Command::Cycle(Look::Shape), row(t!("Formato das capas"), shape)));
        }
        rows.push((Command::Toggle(Switch::Background), switch(t!("Fundo animado"), settings.moving_background)));
        rows.push((Command::Toggle(Switch::Boot), switch(t!("Animação de abertura"), settings.boot_animation)));
        rows
    }

    pub fn cycle(&mut self, look: Look) {
        let settings = &mut self.settings;
        match look {
            Look::Language => {
                settings.language = match settings.language {
                    None => Some(Language::ALL[0]),
                    Some(current) => Language::ALL.into_iter().skip_while(|language| *language != current).nth(1),
                };
                settings.language.unwrap_or_else(Language::of_system).activate();
            }
            Look::Theme => {
                let index = theme::THEMES.iter().position(|theme| theme.id == settings.theme).unwrap_or(0);
                let next = (index + 1) % theme::THEMES.len();
                settings.theme = theme::THEMES[next].id.into();
                // Cada tema entra com a cara dele; o padrão acompanha as capas.
                settings.accent = if next == 0 { Accent::Cover } else { Accent::Theme };
            }
            Look::Sort => {
                settings.sort = match settings.sort {
                    Sort::Recent => Sort::Name,
                    Sort::Name => Sort::Recent,
                };
                self.reorder(None);
            }
            Look::Menus => {
                settings.menus = match settings.menus {
                    MenuStyle::Side => MenuStyle::Modal,
                    MenuStyle::Modal => MenuStyle::Side,
                };
            }
            Look::Accent => {
                let color =
                    |index: usize| theme::COLORS.get(index).map_or(Accent::Cover, |(_, color)| Accent::Color(*color));
                settings.accent = match settings.accent {
                    Accent::Cover => Accent::Theme,
                    Accent::Theme => color(0),
                    Accent::Color(current) => color(
                        theme::COLORS.iter().position(|(_, known)| *known == current).map_or(0, |index| index + 1),
                    ),
                };
            }
            Look::Layout => settings.classic = !settings.classic,
            Look::Counter => {
                settings.counter = match settings.counter {
                    CounterStyle::Off => CounterStyle::Fps,
                    CounterStyle::Fps => CounterStyle::Full,
                    CounterStyle::Full => CounterStyle::Off,
                };
            }
            Look::Place => {
                settings.counter_place = match settings.counter_place {
                    CounterPlace::Above => CounterPlace::Inside,
                    CounterPlace::Inside => CounterPlace::Above,
                };
            }
            Look::Corner => {
                settings.corner = match settings.corner {
                    Corner::TopLeft => Corner::TopRight,
                    Corner::TopRight => Corner::BottomRight,
                    Corner::BottomRight => Corner::BottomLeft,
                    Corner::BottomLeft => Corner::TopLeft,
                };
            }
            Look::Row => {
                settings.row = match settings.row {
                    RowPlace::Bottom => RowPlace::Middle,
                    RowPlace::Middle => RowPlace::Top,
                    RowPlace::Top => RowPlace::Bottom,
                };
            }
            Look::Size => {
                settings.card_size = match settings.card_size {
                    CardSize::Small => CardSize::Medium,
                    CardSize::Medium => CardSize::Large,
                    CardSize::Large => CardSize::Small,
                };
            }
            Look::Shape => {
                settings.cover_shape = match settings.cover_shape {
                    CoverShape::Square => CoverShape::Tall,
                    CoverShape::Tall => CoverShape::Wide,
                    CoverShape::Wide => CoverShape::Square,
                };
            }
            Look::Buttons => {
                settings.buttons = match settings.buttons {
                    Buttons::Auto => Buttons::Xbox,
                    Buttons::Xbox => Buttons::Playstation,
                    Buttons::Playstation => Buttons::Auto,
                };
            }
        }
        self.motion.list = self.scroll_target();
        self.report(self.storage.save_settings(&self.settings));
        if look == Look::Place && self.settings.counter_place == CounterPlace::Inside {
            self.notify_user(t!(
                "Vale para todos os jogos. Os que têm anti-cheat ficam no seguro até você escolher neles"
            ));
        }
        // O tema novo pode mostrar capas que o anterior não usava.
        if matches!(look, Look::Theme | Look::Layout | Look::Shape) && self.shows_squares() {
            self.download_art();
        }
    }
}
