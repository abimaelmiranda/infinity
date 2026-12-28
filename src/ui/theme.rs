//! Temas da interface. Nomes e desenhos próprios, no clima de consoles conhecidos.
use crate::ui::decor::Decor;
use gpui::{Rgba, rgb};
use infinity::later;

/// Como a tela inicial se organiza.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    /// Fileira de capas na horizontal.
    Row,
    /// Categorias na horizontal e jogos na vertical, cruzando no selecionado.
    Cross,
    /// Cada aba é uma lâmina; as outras ficam empilhadas nas laterais.
    Blades,
    /// Páginas de quadros largos, como canais de TV.
    Channels,
    /// Lista ao lado de um núcleo com a capa.
    Core,
    /// Faixa de ícones em cima e o jogo ocupando a tela.
    Strip,
}

impl Layout {
    /// Jogos em lista: cima e baixo escolhem o jogo, os lados trocam a aba.
    pub fn vertical(self) -> bool {
        matches!(self, Layout::Cross | Layout::Blades | Layout::Core)
    }
}

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub light: bool,
    pub ground: u32,
    pub panel: u32,
    pub tile: u32,
    pub text: u32,
    /// Texto secundário, ainda bem legível.
    pub soft: u32,
    pub muted: u32,
    pub accent: u32,
    pub radius: f32,
    pub display: &'static str,
    pub decor: Decor,
    pub layout: Layout,
}

pub const THEMES: [Theme; 6] = [
    Theme {
        id: "ferrugem",
        name: "Ferrugem",
        light: false,
        ground: 0x100e0d,
        panel: 0x1c1917,
        tile: 0x2a2523,
        text: 0xf5efe9,
        soft: 0xd0c6bd,
        muted: 0xa99f96,
        accent: 0xe2703a,
        radius: 8.,
        display: "Bahnschrift",
        decor: Decor::Sparks,
        layout: Layout::Row,
    },
    Theme {
        id: "lamina",
        name: "Lâmina 05",
        light: true,
        ground: 0xe4e8e6,
        panel: 0xf4f6f5,
        tile: 0xcdd4d0,
        text: 0x1d2521,
        soft: 0x37423c,
        muted: 0x5a665f,
        accent: 0x5b9a10,
        radius: 4.,
        display: "Segoe UI Semibold",
        decor: Decor::Blades,
        layout: Layout::Blades,
    },
    Theme {
        id: "mare",
        name: "Maré",
        light: false,
        ground: 0x061226,
        panel: 0x0c1d38,
        tile: 0x16294a,
        text: 0xf0f6ff,
        soft: 0xc3d3ea,
        muted: 0x8ea5c6,
        accent: 0x7fb8ff,
        radius: 3.,
        display: "Segoe UI Light",
        decor: Decor::Waves,
        layout: Layout::Cross,
    },
    Theme {
        id: "canal",
        name: "Canal 7",
        light: true,
        ground: 0xf2f5f7,
        panel: 0xffffff,
        tile: 0xd9e1e6,
        text: 0x34434d,
        soft: 0x4a5a65,
        muted: 0x64747f,
        accent: 0x168fb8,
        radius: 26.,
        display: "Segoe UI Semibold",
        decor: Decor::Lines,
        layout: Layout::Channels,
    },
    Theme {
        id: "reator",
        name: "Reator",
        light: false,
        ground: 0x050a05,
        panel: 0x0b140b,
        tile: 0x152215,
        text: 0xeaffe2,
        soft: 0xbddcb2,
        muted: 0x86a87b,
        accent: 0x9be22d,
        radius: 14.,
        display: "Bahnschrift",
        decor: Decor::Rings,
        layout: Layout::Core,
    },
    Theme {
        id: "aurora",
        name: "Aurora",
        light: false,
        ground: 0x05070d,
        panel: 0x141822,
        tile: 0x222836,
        text: 0xf6f8fc,
        soft: 0xcbd2df,
        muted: 0x97a1b4,
        accent: 0xe9eefa,
        radius: 18.,
        display: "Segoe UI Semilight",
        decor: Decor::Dust,
        layout: Layout::Strip,
    },
];

/// Centro dos anéis, em frações da janela; o layout põe a capa ali.
pub const CORE: (f32, f32) = (0.8, 0.5);

/// Cores oferecidas em "Cor principal".
pub const COLORS: [(&str, u32); 8] = [
    (later!("Laranja"), 0xe2703a),
    (later!("Vermelho"), 0xe5484d),
    (later!("Rosa"), 0xe667a8),
    (later!("Roxo"), 0x9a7bf0),
    (later!("Azul"), 0x4c9aff),
    (later!("Ciano"), 0x33bfd0),
    (later!("Verde"), 0x63c152),
    (later!("Amarelo"), 0xe8b931),
];

pub fn find(id: &str) -> &'static Theme {
    static LIST: [Theme; 6] = THEMES;
    LIST.iter().find(|theme| theme.id == id).unwrap_or(&LIST[0])
}

fn brightness(color: Rgba) -> f32 {
    0.299 * color.r + 0.587 * color.g + 0.114 * color.b
}

/// A outra ponta do degradê: uma cor vizinha com o mesmo brilho, para o texto continuar legível de um lado ao outro.
pub fn companion(color: Rgba) -> Rgba {
    const TURN: f32 = 0.62;
    /// Branco e cinza não têm vizinha: vão para o lilás.
    const LILAC: (f32, f32) = (0.02, 0.09);
    let level = brightness(color);
    // Tom e saturação à parte do brilho, no YIQ da TV antiga.
    let (i, q) =
        (0.596 * color.r - 0.274 * color.g - 0.322 * color.b, 0.211 * color.r - 0.523 * color.g + 0.312 * color.b);
    // As quentes vão do laranja para o rosa; as frias viram ao contrário, do verde para o turquesa e do azul para o
    // violeta. No outro sentido passariam por oliva.
    let (sin, cos) = if i > 0.12 { TURN } else { -TURN }.sin_cos();
    let (i, q) = if i.hypot(q) < 0.06 { LILAC } else { (i * cos - q * sin, i * sin + q * cos) };
    Rgba {
        r: (level + 0.956 * i + 0.621 * q).clamp(0., 1.),
        g: (level - 0.272 * i - 0.647 * q).clamp(0., 1.),
        b: (level - 1.106 * i + 1.703 * q).clamp(0., 1.),
        a: color.a,
    }
}

/// Preto ou branco, o que ler melhor sobre a cor.
pub fn ink_on(color: Rgba) -> Rgba {
    rgb(if brightness(color) > 0.52 { 0x12100f } else { 0xffffff })
}

/// Em fundo claro, uma cor clara demais some; escurece até destacar.
pub fn readable(color: Rgba, theme: &Theme) -> Rgba {
    const LIMIT: f32 = 0.5;
    let level = brightness(color);
    if !theme.light || level <= LIMIT {
        return color;
    }
    let factor = LIMIT / level;
    Rgba { r: color.r * factor, g: color.g * factor, b: color.b * factor, a: color.a }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todo_tema_e_cor_ficam_legiveis() {
        for theme in &THEMES {
            let distance = |color: u32| (brightness(rgb(color)) - brightness(rgb(theme.ground))).abs();
            assert!(distance(theme.text) > 0.6 && distance(theme.soft) > 0.5, "{}", theme.name);
            assert!(distance(theme.muted) > 0.4, "{}", theme.name);
            for (name, color) in COLORS.iter().chain(&[("tema", theme.accent)]) {
                let accent = readable(rgb(*color), theme);
                let contrast = (brightness(accent) - brightness(rgb(theme.ground))).abs();
                assert!(contrast > 0.3, "{} em {}", name, theme.name);
                for end in [accent, companion(accent)] {
                    let ink = (brightness(ink_on(accent)) - brightness(end)).abs();
                    assert!(ink > 0.4, "{} em {}: {ink}", name, theme.name);
                }
            }
        }
        assert_eq!(find("não existe").id, "ferrugem");
    }
}
