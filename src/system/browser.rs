//! Uma página da web presa a uma janela nossa. Tudo aqui roda na thread da janela, e as respostas chegam por
//! eventos. No Linux, o motor é o WebKitGTK.
use super::{desktop::Handle, os};
use anyhow::Result;
use std::path::Path;

/// Se o app já sabe mostrar páginas neste sistema.
pub const SUPPORTED: bool = os::browser::SUPPORTED;

pub enum Event {
    /// A página está na tela.
    Ready,
    Title(String),
    Address(String),
    /// Clique em um campo de texto.
    Field,
    /// Esc no teclado.
    Leave,
    Fullscreen,
    /// Uma janelinha da página abriu ou fechou.
    Popup,
    /// O texto da página esperada; veja [`Visit::awaited`].
    Text(String),
    /// Os cookies de [`Visit::forget`] foram apagados.
    Forgotten,
    Failed(String),
}

/// Só vale por HTTPS e no próprio `host`; os scripts da página não o leem, e ele não vai para o disco.
pub struct Cookie {
    pub host: &'static str,
    pub name: &'static str,
    pub value: String,
}

#[derive(Default)]
pub struct Visit {
    pub url: String,
    /// Não deixa nada no disco.
    pub private: bool,
    /// A página pode ler o controle, menos com um campo de texto em uso. Sem isto, ele é só do app.
    pub reads_pad: bool,
    /// Início do endereço que interessa: ao chegar nele, o texto da página vem em [`Event::Text`].
    pub awaited: Option<&'static str>,
    /// Entram antes de a página abrir.
    pub cookies: Vec<Cookie>,
    /// Em vez de abrir uma página, apaga os cookies destes sites e de seus subdomínios.
    pub forget: &'static [&'static str],
}

/// Fechar é soltar: os processos da página terminam junto.
pub struct Browser(os::browser::Browser);

impl Browser {
    /// `window` é a janela que vai mostrar a página, e `folder`, onde ficam os dados dela.
    /// O que seria outra janela abre no mesmo lugar. A página não baixa arquivos e não recebe permissões, como câmera e
    /// localização.
    pub fn open(window: Handle, folder: &Path, visit: Visit, send: impl Fn(Event) + 'static) -> Result<Self> {
        os::browser::Browser::open(window, folder, visit, send).map(Self)
    }

    /// Lugar na janela, em pixels: esquerda, topo, direita e base. `true` se o lugar mudou.
    pub fn place(&self, edges: [i32; 4]) -> bool {
        self.0.place(edges)
    }

    /// Escondida, a página continua viva e tocando, com menos memória.
    pub fn show(&self, visible: bool) {
        self.0.show(visible);
    }

    /// O que for digitado passa a ir para a página.
    pub fn focus(&self) {
        self.0.focus();
    }

    /// Deixa à vista o campo em uso, depois que a página encolheu.
    pub fn reveal_field(&self) {
        self.0.reveal_field();
    }

    /// Volta uma página, ou fecha a janelinha; `false` se esta é a primeira.
    pub fn back(&self) -> bool {
        self.0.back()
    }

    /// Fecha a janelinha que a página abriu; `false` se não há.
    pub fn close_popup(&self) -> bool {
        self.0.close_popup()
    }

    pub fn forward(&self) {
        self.0.forward();
    }

    pub fn is_playing(&self) -> bool {
        self.0.is_playing()
    }
}
