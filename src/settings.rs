//! O que a pessoa escolhe nas configurações.
use crate::{home::Rivals, language::Language, model::LibraryFilter, t, tab::Tab};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Passou pelo assistente do primeiro início. Um arquivo de antes dele não tem este campo, e é de quem já usa o app.
    #[serde(default = "already")]
    pub welcomed: bool,
    pub sounds: bool,
    /// Dos textos do app; `None` segue o sistema.
    pub language: Option<Language>,
    /// Abrir em tela cheia.
    pub fullscreen: bool,
    pub boot_animation: bool,
    /// O desenho de fundo do tema se move.
    pub moving_background: bool,
    pub sync_on_start: bool,
    /// Procurar versões novas do app ao abrir.
    pub check_updates: bool,
    /// Buscar gênero, ano e descrição sozinho.
    pub details: bool,
    /// Completar no SteamGridDB a arte que a loja não tem.
    pub steamgriddb: bool,
    pub ign: bool,
    /// Traduzir para o português as descrições em inglês.
    pub translate: bool,
    /// Páginas da web dentro do app.
    pub web: bool,
    /// Comprar na página da loja dentro do app, em vez do programa dela.
    pub buy_inside: bool,
    /// Abas do alto. "Jogos" está sempre lá, mesmo fora da lista.
    pub tabs: Vec<Tab>,
    pub sort: Sort,
    pub filters: LibraryFilter,
    pub group_versions: bool,
    /// Último destino escolhido para começar o navegador de pastas.
    pub download_folder: Option<PathBuf>,
    /// Destino fixo, quando a pessoa prefere não escolher a cada download.
    pub download_default_folder: Option<PathBuf>,
    pub menus: MenuStyle,
    pub theme: String,
    pub accent: Accent,
    /// Usa a fileira de capas em qualquer tema.
    pub classic: bool,
    pub row: RowPlace,
    pub card_size: CardSize,
    /// Formato das capas no layout em cruz.
    pub cover_shape: CoverShape,
    pub buttons: Buttons,
    /// Guarda uma cópia dos saves quando um jogo de fora da Steam fecha.
    pub backup_saves: bool,
    /// O Home do controle abre o painel do jogo ou traz a biblioteca.
    pub home_button: bool,
    /// Quem respondia ao Home antes de só o Infinity responder, para devolver igual.
    pub home_before: Option<Rivals>,
    /// Medições sobre o jogo.
    pub counter: CounterStyle,
    pub corner: Corner,
    /// Por cima ou dentro do jogo; cada jogo pode ter a sua escolha.
    pub counter_place: CounterPlace,
    /// O que o contador completo mostra.
    pub metrics: Vec<Metric>,
    /// Pasta dos emuladores; `None` até o primeiro ser instalado.
    pub emulators: Option<PathBuf>,
    /// Pasta das recompilações; `None` até a primeira ser instalada.
    pub recomps: Option<PathBuf>,
    /// Pasta de jogos escolhida para cada console.
    pub roms: BTreeMap<String, PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            welcomed: false,
            language: None,
            sounds: true,
            fullscreen: true,
            boot_animation: true,
            moving_background: true,
            sync_on_start: true,
            check_updates: true,
            details: true,
            steamgriddb: true,
            ign: true,
            translate: false,
            backup_saves: true,
            web: true,
            buy_inside: true,
            tabs: vec![Tab::Games, Tab::Favorites, Tab::Shop],
            sort: Sort::Recent,
            filters: LibraryFilter::default(),
            group_versions: true,
            download_folder: None,
            download_default_folder: None,
            menus: MenuStyle::Side,
            theme: "ferrugem".into(),
            accent: Accent::Cover,
            classic: false,
            row: RowPlace::Bottom,
            card_size: CardSize::Medium,
            cover_shape: CoverShape::Wide,
            buttons: Buttons::Auto,
            home_button: true,
            home_before: None,
            counter: CounterStyle::Off,
            corner: Corner::TopRight,
            counter_place: CounterPlace::Above,
            metrics: Metric::USUAL.to_vec(),
            emulators: None,
            recomps: None,
            roms: BTreeMap::new(),
        }
    }
}

fn already() -> bool {
    true
}

/// Ordem dos jogos na biblioteca.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    /// Os últimos jogados ou adicionados primeiro.
    Recent,
    Name,
}

/// Onde os menus aparecem.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuStyle {
    /// Gaveta à direita, da altura da tela.
    Side,
    /// Janela no centro.
    Modal,
}

/// De onde vem a cor de destaque.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    /// Muda com a capa do jogo selecionado.
    Cover,
    Theme,
    Color(u32),
}

/// Onde fica a fileira de jogos na tela inicial.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowPlace {
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardSize {
    Small,
    Medium,
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverShape {
    Square,
    /// A capa inteira, em pé.
    Tall,
    /// O fundo do jogo com o logo por cima, deitado.
    Wide,
}

/// Botões mostrados quando se usa um controle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Buttons {
    /// Os do controle em uso.
    Auto,
    Xbox,
    /// Também para quando o Steam ou o DS4Windows apresenta um DualSense como Xbox.
    Playstation,
}

/// O que o contador mostra durante o jogo.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CounterStyle {
    Off,
    Fps,
    Full,
}

/// Como o contador é desenhado.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CounterPlace {
    /// Em uma janela por cima. Não toca no jogo.
    Above,
    /// Por um módulo dentro do jogo.
    Inside,
}

/// Uma linha do contador completo.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    Fps,
    AverageFps,
    /// O 1% de quadros mais lentos.
    LowFps,
    FrameTime,
    GpuUsage,
    GpuTemperature,
    VideoMemory,
    GpuPower,
    GpuFan,
    Cpu,
    CpuTemperature,
    Memory,
    Clock,
}

impl Metric {
    /// Na ordem em que aparecem.
    pub const ALL: [Self; 13] = [
        Self::Fps,
        Self::AverageFps,
        Self::LowFps,
        Self::FrameTime,
        Self::GpuUsage,
        Self::GpuTemperature,
        Self::VideoMemory,
        Self::GpuPower,
        Self::GpuFan,
        Self::Cpu,
        Self::CpuTemperature,
        Self::Memory,
        Self::Clock,
    ];
    const USUAL: [Self; 7] = [
        Self::Fps,
        Self::GpuUsage,
        Self::GpuTemperature,
        Self::VideoMemory,
        Self::Cpu,
        Self::CpuTemperature,
        Self::Memory,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps => "FPS",
            Self::AverageFps => t!("FPS médio"),
            Self::LowFps => t!("FPS nos piores momentos (1%)"),
            Self::FrameTime => t!("Tempo de cada quadro"),
            Self::GpuUsage => t!("Uso da placa de vídeo"),
            Self::GpuTemperature => t!("Temperatura da placa de vídeo"),
            Self::VideoMemory => t!("Memória de vídeo"),
            Self::GpuPower => t!("Consumo da placa de vídeo"),
            Self::GpuFan => t!("Ventoinha da placa de vídeo"),
            Self::Cpu => t!("Uso do processador"),
            Self::CpuTemperature => t!("Temperatura do processador"),
            Self::Memory => t!("Memória do PC"),
            Self::Clock => t!("Hora"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assistente_e_so_para_quem_chega() {
        assert!(!Settings::default().welcomed);
        let old: Settings = serde_json::from_str(r#"{"sounds": false}"#).unwrap();
        assert!(old.welcomed, "quem já usava o app não passa por ele");
        let halfway = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!serde_json::from_str::<Settings>(&halfway).unwrap().welcomed, "fechou no meio: continua na próxima");
    }
}
