//! O programa à parte que uma loja usa para instalar os jogos por aqui, como o Legendary na Epic.
use crate::ui::{
    Launcher, Msg,
    panels::{Panel, Row, commands::Command, question::Question, row},
    plain,
    view::text::bytes,
};
use infinity::{model::Source, package::Outcome, store::Tool, t};

/// Como o download aparece em `Transfers`.
const TRANSFER: &str = "ferramenta";

impl Launcher {
    /// O que falta para instalar os jogos desta loja sem o programa dela.
    fn missing_tool(&self, source: Source) -> Option<Tool> {
        self.stores.of(source)?.tool().filter(|tool| !tool.ready)
    }

    /// A linha das contas. Fica lá depois de pronto, para a lista não mudar de lugar sob a mão da pessoa.
    pub fn tool_command(&self, source: Source) -> Option<(Command, Row)> {
        let tool = self.stores.of(source)?.tool()?;
        let label = t!("Baixar os jogos da {store} por aqui", store = source.label());
        let detail = if tool.ready { t!("pronto").into() } else { self.tool_status(tool) };
        Some((Command::Tool(source), row(label, detail)))
    }

    /// A linha do painel de instalar um jogo; `None` quando não falta nada.
    pub fn tool_offer(&self, source: Source) -> Option<Row> {
        Some(row(t!("Baixar por aqui"), self.tool_status(self.missing_tool(source)?)))
    }

    fn tool_status(&self, tool: Tool) -> String {
        match self.install_status(TRANSFER) {
            Some((status, _)) => status,
            None => t!("com o {tool}, {size}", tool = tool.name, size = bytes(tool.size)),
        }
    }

    /// Explica e pergunta; durante o download, para.
    pub fn choose_tool(&mut self, source: Source) {
        if self.missing_tool(source).is_some() && !self.transfers.stop(TRANSFER) {
            self.ask(Question::Tool(source), "");
        }
    }

    pub fn tool_question(&self, source: Source) -> (String, String) {
        let Some(tool) = self.missing_tool(source) else { return Default::default() };
        let store = source.label();
        let title = t!("Baixar o {tool}?", tool = tool.name);
        let text = t!(
            "Com ele, o Infinity instala, atualiza e abre os jogos da {store} sem o launcher dela. É um programa livre, \
             de outro projeto, e vem da página oficial no GitHub: {size}.",
            store,
            size = bytes(tool.size)
        );
        (title, text)
    }

    pub fn add_tool(&mut self, source: Source) {
        let (stores, cancel) = (self.stores.clone(), self.transfers.begin(TRANSFER));
        self.background(move |_, tx| {
            let Some(store) = stores.of(source) else { return };
            let mut notify = |download| _ = tx.send_blocking(Msg::Progress(TRANSFER.into(), download));
            let result = plain(store.add_tool(&cancel, &mut notify));
            _ = tx.send_blocking(Msg::ToolReady(source, result));
        });
    }

    pub fn tool_ready(&mut self, source: Source, result: Result<Outcome, String>) {
        self.transfers.finish(TRANSFER);
        let store = source.label();
        match result {
            Ok(Outcome::Cancelled) => return self.notify_user(t!("Download cancelado")),
            Ok(_) => self.notify_user(t!("Pronto: os jogos da {store} já podem ser instalados por aqui", store)),
            Err(problem) => return self.notify_user(problem),
        }
        // Quem estava instalando um jogo já pode escolher o disco.
        if let Some(Panel::Install { id, .. }) = self.panels.last()
            && self.library.get(id).is_some_and(|game| game.source == source)
        {
            let id = id.clone();
            self.panels.pop();
            self.open_install(id);
        }
        self.sync(source);
    }
}
