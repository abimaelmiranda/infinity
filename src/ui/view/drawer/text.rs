//! Título e explicação de cada painel.
use crate::ui::{
    Launcher,
    panels::{
        Panel,
        artwork::label,
        edit::Edit,
        explorer::Purpose,
        question::Question,
        recomps::{console_text, recomps_text},
        tuning::tuning_about,
    },
    view::text::{about, bytes, shorten},
};
use infinity::{
    store::Notice,
    system::{clock, power::Power},
    t,
};

impl Launcher {
    pub(super) fn panel_text(&self, panel: &Panel) -> (String, String) {
        let name = |id: &str| self.library.get(id).map(|game| game.title.clone()).unwrap_or_default();
        match panel {
            Panel::Menu { .. } => (t!("Menu").into(), String::new()),
            Panel::Downloads { .. } => (t!("Downloads").into(), self.download_summary()),
            Panel::DownloadAdd { .. } => (t!("Adicionar download").into(), String::new()),
            Panel::DownloadLink { .. } => (t!("Link ou magnet").into(), t!("Cole ou digite o endereço do arquivo ou magnet.").into()),
            Panel::DownloadItem { gid, .. } => self.download_item_text(gid),
            Panel::DownloadPreferences { .. } => (t!("Preferências de download").into(), t!("Os limites valem para os downloads de arquivos do Infinity.").into()),
            Panel::LibraryTools { .. } => (t!("Buscar e filtrar").into(), self.library_summary()),
            Panel::LibraryFilter { kind, .. } => (kind.label().into(), String::new()),
            Panel::Versions { id, .. } => (t!("Versão preferida").into(), name(id)),
            Panel::Collections { id, .. } => (t!("Coleções").into(), name(id)),
            Panel::Power { .. } => (t!("Energia").into(), String::new()),
            Panel::Metrics { .. } => (t!("O que o contador mostra").into(), String::new()),
            Panel::Emulators { .. } => (
                t!("Emuladores").into(),
                t!("Confirme em um console para baixar o emulador do projeto oficial, já em uma pasta própria.").into(),
            ),
            Panel::Emulator { system, .. } => self.emulator_text(system),
            Panel::Recomps { .. } => recomps_text(),
            Panel::RecompsOf { console, .. } => console_text(console),
            Panel::Recomp { recomp, .. } => self.recomp_text(recomp),
            Panel::Tuning { title, tuner, selected, .. } => (title.clone(), tuning_about(tuner, *selected)),
            Panel::Options { id, .. } => (name(id), String::new()),
            Panel::Pages { .. } => (
                t!("Páginas da web").into(),
                t!("No controle, o analógico esquerdo move o cursor e o direito rola a página.").into(),
            ),
            Panel::Address { .. } => (t!("Abrir uma página").into(), t!("Escreva um endereço ou o que quer buscar.").into()),
            Panel::AddMenu { .. } => (t!("Adicionar jogo").into(), t!("Você também pode arrastar um .exe para a janela.").into()),
            Panel::Execution { id, .. } => (t!("Opções de inicialização").into(), name(id)),
            Panel::Customize { id, .. } => (t!("Personalizar").into(), name(id)),
            Panel::Edit { id, field: Edit::Title, .. } => (t!("Nome").into(), name(id)),
            Panel::Edit { field: Edit::Collections, .. } => (t!("Coleções").into(), t!("Separe os nomes por vírgulas. Deixe vazio para remover todas as coleções.").into()),
            Panel::Edit { id, field: Edit::Args, .. } => (t!("Argumentos").into(), t!("Passados para {name}", name = name(id))),
            Panel::Edit { field: Edit::Execution(field), .. } => (field.label().into(), field.hint().into()),
            Panel::Edit { field: Edit::Fact(fact), .. } => (fact.label().into(), fact.hint().into()),
            Panel::Facts { id, .. } => (t!("Editar informações").into(), name(id)),
            Panel::Saves { id, list, .. } => {
                let text = if list.is_empty() {
                    t!("Nenhuma cópia ainda. O Infinity guarda uma quando o jogo fecha, se o save mudou.")
                } else {
                    t!("Confirme em uma cópia para voltar a ela. Ficam as dez mais novas.")
                };
                (t!("Saves de {name}", name = name(id)), text.into())
            }
            Panel::Candidates { found, .. } => {
                (t!("Encontrados no disco").into(), t!("{count} executáveis que podem ser jogos", count = found.len()))
            }
            Panel::Add { path, .. } => (t!("Adicionar jogo").into(), path.display().to_string()),
            Panel::Steam { .. } => (
                t!("Conectar Steam").into(),
                t!("No celular, abra o app da Steam, toque no Steam Guard e leia o código.").into(),
            ),
            Panel::Epic { .. } => (
                t!("Conectar Epic Games").into(),
                t!("Entre na sua conta na página que abriu no navegador. Depois do login aparece um texto com \
                 authorizationCode: copie a página toda (Ctrl+A, Ctrl+C), volte aqui e confirme.")
                    .into(),
            ),
            Panel::Confirm { what: Question::Game, id, .. } => {
                (t!("Remover {name}?", name = name(id)), t!("Remove só da biblioteca. Os arquivos do jogo ficam no disco.").into())
            }
            Panel::Confirm { what: Question::Files, id, .. } => {
                let Some(game) = self.library.get(id) else { return (String::new(), String::new()) };
                let notice = |notice| self.store(game).map_or("", |store| store.notice(notice, game));
                if !game.installed {
                    return (t!("Cancelar a instalação de {name}?", name = game.title), notice(Notice::Cancel).into());
                }
                let how = notice(Notice::Uninstall);
                (t!("Desinstalar {name}?", name = name(id)), t!("{how} O jogo continua na biblioteca.", how))
            }
            Panel::Confirm { what: Question::Recomp(recomp), .. } => self.uninstall_recomp_text(recomp),
            Panel::Confirm { what: Question::GridKey, .. } => {
                (t!("Apagar a chave do SteamGridDB?").into(), t!("A busca continua, pela página pública do site.").into())
            }
            Panel::Confirm { what: Question::Pages, .. } => (
                t!("Apagar os dados das páginas?").into(),
                t!("Você sai do Spotify e dos outros sites abertos aqui. As lojas continuam conectadas.").into(),
            ),
            Panel::Confirm { what: Question::Power(power), .. } => {
                let title = if *power == Power::Restart { t!("Reiniciar o PC?") } else { t!("Desligar o PC?") };
                (title.into(), self.power_warning())
            }
            Panel::Confirm { what: Question::AddHeat, .. } => {
                (t!("Medir a temperatura do processador?").into(), self.heat_explanation())
            }
            Panel::Confirm { what: Question::Tool(source), .. } => self.tool_question(*source),
            Panel::Confirm { what: Question::Reports, .. } => (
                t!("Relatórios de falha").into(),
                t!("Reúne as últimas falhas em um .zip e abre a pasta; nada é enviado sozinho. O arquivo traz a versão, o erro e onde ele aconteceu no programa. Senhas, contas e biblioteca não entram, mas o texto do erro pode citar um arquivo ou um jogo. Você pode ler tudo antes de enviar.")
                    .into(),
            ),
            Panel::Confirm { what: Question::Update, .. } => (
                t!("Reabrir no Infinity {version}?", version = self.updates.ready().unwrap_or_default()),
                t!("O app fecha, troca os arquivos e volta em alguns segundos. Seus jogos e ajustes ficam como estão. Se \
                 preferir depois, ele se atualiza sozinho na próxima vez que abrir.")
                    .into(),
            ),
            Panel::Confirm { what: Question::Inject(name), id, .. } => (
                t!("Injetar em jogo com anti-cheat?").into(),
                t!(
                    "{title} usa {name}. Ele pode fechar o jogo ou banir a sua conta por causa do contador. É por sua conta \
                     e risco.",
                    title = self.library.get(id).map(|game| game.title.as_str()).unwrap_or(t!("Este jogo")),
                    name,
                ),
            ),
            Panel::Confirm { what: Question::Restore(at), .. } => (
                t!("Voltar a esta cópia?").into(),
                t!(
                    "O save atual será substituído pelo de {date}. Ele é guardado antes, e você pode desfazer pela lista.",
                    date = clock::describe(*at),
                ),
            ),
            Panel::Confirm { what: Question::RemoveHeat(false), .. } => (
                t!("Parar de medir a temperatura?").into(),
                t!("Remove o ajudante do Infinity. O driver PawnIO continua no PC.").into(),
            ),
            Panel::Confirm { what: Question::RemoveHeat(true), .. } => (
                t!("Remover o driver PawnIO?").into(),
                t!("Outros programas de medição ou de ventoinhas podem usar o mesmo driver e param de funcionar.").into(),
            ),
            Panel::Files { purpose, trail, .. } => {
                let title = match purpose {
                    Purpose::Game => t!("Escolha o jogo").into(),
                    Purpose::TorrentFile => t!("Escolha o arquivo torrent").into(),
                    Purpose::DownloadDestination(_) => t!("Onde guardar o download?").into(),
                    Purpose::DownloadDefaultFolder => t!("Pasta padrão de download").into(),
                    Purpose::Entrypoint(_) => t!("Escolha o arquivo de início").into(),
                    Purpose::ExecutionPath(_, field) => field.label().into(),
                    Purpose::Folder => t!("Escolha a pasta").into(),
                    Purpose::Roms(_) => t!("Onde estão os jogos?").into(),
                    Purpose::Firmware(_) => t!("Escolha a BIOS").into(),
                    Purpose::Recomp(recomp) => t!("Escolha o seu {game}", game = recomp.game),
                    Purpose::Saves(_) => t!("Onde este jogo salva?").into(),
                    Purpose::Emulators => t!("Onde guardar os emuladores?").into(),
                    Purpose::Recomps => t!("Onde guardar as recompilações?").into(),
                    Purpose::Art(_, kind) => t!("Escolha a imagem ({art})", art = label(*kind)),
                };
                (title, trail.last().map_or(t!("Discos e pastas").into(), |dir| dir.display().to_string()))
            }
            Panel::Details { found, selected, searching, .. } => {
                let text = match found.get(*selected) {
                    Some(details) => {
                        let facts = [&details.genres, &details.developer, &shorten(&details.description, 260)]
                            .into_iter()
                            .filter(|text| !text.is_empty())
                            .cloned()
                            .collect::<Vec<_>>();
                        facts.join(" · ")
                    }
                    None if *searching => t!("Procurando na Steam e na IGN…").into(),
                    None => {
                        t!("Nenhuma informação encontrada para esse nome. Corrija o nome em Editar informações e tente de novo.").into()
                    }
                };
                (t!("Buscar informações").into(), text)
            }
            Panel::Identify { id, .. } if self.retro_system(id).is_some() => {
                (t!("Que jogo é este?").into(), t!("O nome é o que está no RetroAchievements.").into())
            }
            Panel::Identify { .. } => (
                t!("Que jogo é este?").into(),
                t!("As conquistas vêm da página do jogo na Steam. Você marca as que já fez.").into(),
            ),
            Panel::Retro { user: None, .. } => (
                t!("Conectar RetroAchievements").into(),
                t!("Conquistas para PlayStation 1 e 2, PSP, GameCube e Wii. A conta é gratuita. Escreva o seu nome de \
                 usuário no site; a senha não é pedida.")
                    .into(),
            ),
            Panel::Retro { user: Some(user), .. } => (
                t!("Chave de {user}", user),
                t!("Confirme com o campo vazio para abrir a página do site e copie a Web API Key. Cole aqui com Ctrl+V. \
                 Ela fica cifrada, com a senha no cofre do sistema.")
                    .into(),
            ),
            Panel::Key { .. } => (
                t!("Chave do SteamGridDB").into(),
                t!("Opcional: a busca já funciona sem ela. Confirme com o campo vazio para abrir a página da chave, \
                 depois cole aqui com Ctrl+V. Ela fica cifrada, com a senha no cofre do sistema.")
                    .into(),
            ),
            // Ocupam a tela inteira e escrevem o próprio título.
            Panel::Artwork { .. }
            | Panel::Setup { .. }
            | Panel::Settings { .. }
            | Panel::Page { .. }
            | Panel::Product { .. }
            | Panel::Web
            | Panel::Achievements { .. } => (String::new(), String::new()),
            Panel::Confirm { what: Question::Retro, .. } => (
                t!("Desconectar o RetroAchievements?").into(),
                t!("As conquistas continuam salvas no site, e o emulador não é desconectado.").into(),
            ),
            Panel::Confirm { .. } => {
                (t!("Desconectar a conta?").into(), t!("Os jogos já sincronizados continuam na biblioteca.").into())
            }
            Panel::Install { id, needed, .. } => (t!("Instalar {name}", name = name(id)), self.install_text(id, *needed)),
        }
    }

    fn install_text(&self, id: &str, needed: Option<u64>) -> String {
        if let Some((status, _)) = self.install_status(id) {
            let Some(download) = self.transfers.download(id).filter(|download| download.total > 0) else {
                return status;
            };
            let left = download.remaining().map(|left| t!(" · faltam {time}", time = about(left))).unwrap_or_default();
            return t!(
                "{status}\n{done} de {total}{left}",
                status,
                done = bytes(download.done()),
                total = bytes(download.total),
                left
            );
        }
        let space = needed.map(|needed| t!("A loja pede {space} livres. ", space = bytes(needed))).unwrap_or_default();
        let game = self.library.get(id);
        let notice = game.and_then(|game| Some(self.store(game)?.notice(Notice::Install, game))).unwrap_or_default();
        format!("{space}{notice}")
    }
}
