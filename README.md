# Infinity

Biblioteca de jogos com cara de console para Windows, em Rust e GPUI. A versão para [Linux](#linux) está a caminho.

## Usar

```powershell
cargo run --release              # tela cheia
cargo run --release -- --janela  # em janela
```

O contador injetado usa dois módulos ao lado do `infinity.exe`, um para jogos de 64 bits e outro para os de 32. Sem eles,
a opção não aparece ou não vale para aquele jogo. Para compilar os dois:

```powershell
rustup target add i686-pc-windows-msvc   # uma vez
.\tools\modulo.ps1 -Final
```

| Controle | Teclado | Ação |
| --- | --- | --- |
| A | Enter | Jogar, instalar ou confirmar |
| B | Esc | Voltar |
| X | O | Opções do jogo |
| Y | F | Favoritar |
| Start | M | Menu |
| LB / RB | Q / E | Trocar de aba |
| LT / RT | PgUp / PgDn | Pular 5 jogos; na grade, uma letra ou duas linhas |
| ↓ | ↓ | Ver todos em grade |
| | / ou Ctrl+F | Buscar |
| | F11 | Tela cheia |
| Home | | Painel do jogo, ou trazer a biblioteca |

## Primeiro início

Um assistente em seis passos, todo no controle: idioma, pastas dos emuladores e das recompilações, contas, tema, últimos
detalhes (saves, início com o Windows, tradução das descrições) e o que trazer primeiro. Cada passo dá para seguir sem
mudar nada, e Start pula tudo. Fechar no meio traz o assistente de volta na próxima vez. Para refazer, Configurações >
Sobre.

## Instalar e atualizar

O [Velopack](https://velopack.io) monta tudo de uma vez, sem pedir administrador:

- `Infinity-win-Setup.exe` instala e cria os atalhos. Vai para `%LOCALAPPDATA%\Infinity`; para outro lugar, abra pelo
  terminal com `--installto D:\Infinity`.
- `Infinity-win-Portable.zip` é a mesma coisa sem instalar: extraia onde quiser.

Nos dois, Configurações > Sobre procura, baixa e aplica as versões novas. Ao abrir, o Infinity só avisa que existe uma;
dá para desligar ali mesmo.

Para montar os arquivos, com o `vpk` instalado e os módulos do contador compilando (acima):

```powershell
dotnet tool install --global vpk --version 1.2.161   # uma vez
.\tools\instalador.ps1 -Repositorio https://github.com/abimaelmiranda/infinity
```

O endereço é de onde o app instalado busca versões novas; sem ele, a opção não aparece. Publique no GitHub Releases o que
sair em `target\instalador`. O número da versão é o do `Cargo.toml`. Um final como em
`1.0.0-teste.1` marca uma versão de teste: publique-a como *pre-release*, e só quem já usa uma versão de teste a recebe.
Os arquivos não são assinados, então o Windows avisa
que não conhece quem os fez.

## De onde vêm os jogos

- **Steam**, sem login: instalados, já jogados e o tempo de jogo, lidos do cliente local.
- **Steam**, com login por QR code: a biblioteca inteira da conta.
- **Epic Games**, sem login: instalados pelo launcher. Com login, feito dentro do app: a biblioteca inteira.
- **Fora das lojas**: menu > Adicionar jogo escolhe um executável ou procura em pastas; também dá para arrastar um
  `.exe` para a janela.
  O nome é procurado na Steam, no SteamGridDB e na IGN, então jogo que não está na Steam também ganha capa e descrição.

## Loja

A aba Loja busca um jogo na Steam e na Epic e mostra o preço de cada uma, com desconto. Na página do jogo, escolha a
loja: a página dela abre dentro do Infinity, e ao sair a biblioteca sincroniza para mostrar o que foi comprado. X abre a
mesma página no programa da loja, ou no navegador; Configurações > Páginas da web > Comprar jogos troca qual vem
primeiro. A página já abre na conta que está conectada no app. O pagamento é sempre com a loja: o Infinity não lê
cartão nem senha. Com as páginas da web desligadas, vale só o caminho de fora. A busca da Epic usa o endereço do site
dela, que não é uma API pública e pode mudar.

## Teclado virtual

Com o controle em uso, qualquer campo de texto abre um teclado na tela. LB é o Shift, que vale para a próxima letra, e
RB troca para os símbolos. X apaga, Y dá espaço, Start termina e B fecha. Cada tecla mostra o seu botão. Ao tocar em uma
tecla do teclado de verdade, o virtual sai.

## Páginas da web

Menu > Páginas da web abre Spotify, YouTube, Twitch ou um endereço escrito, dentro do app. No controle, o analógico
esquerdo move o cursor, o direito rola, e o teclado virtual abre ao clicar em um campo (ou no Y). Ao sair, uma página
que está tocando continua no fundo; as outras fecham. O login da Epic usa a mesma tela.

Usa o WebView2, o motor do Edge que já vem no Windows. Fechada, a página não deixa nenhum processo. Aberta, um site como
o Spotify usa uns 650 MB. Vem ligado; Configurações > Páginas da web desliga tudo e apaga logins e cookies.
Downloads e pedidos de câmera, microfone, localização e notificações são recusados.

## Instalar

Confirme um jogo não instalado. Quem baixa é sempre o cliente da loja.

- **Steam**: escolha a biblioteca (disco) no próprio Infinity. A Steam reabre sem janela com `+app_install`, como no
  Hatband, e o progresso vem dos arquivos que ela grava enquanto baixa. Se ela não aceitar o pedido, abre a janela de
  instalação normal.
- **Epic Games**: escolha o disco e o Infinity baixa pelo [Legendary](https://github.com/legendary-gl/legendary), sem
  o launcher da Epic. O jogo vai para `X:\Epic Games` e também abre, atualiza e desinstala por aqui. Fechar o Infinity
  interrompe o download; instalar de novo no mesmo disco continua de onde parou. Os pré-requisitos do jogo, como o
  Visual C++, não são instalados.

Opções do jogo > Desinstalar apaga o jogo pela Steam, também sem janela; um download em andamento tem Cancelar
instalação. Um jogo instalado pelo Epic Games Launcher é removido na biblioteca dele, que o Infinity abre.

O que for instalado ou removido direto na loja aparece aqui sozinho.

### Legendary

Baixe o `legendary_windows_x64.exe` da [página oficial](https://github.com/legendary-gl/legendary/releases) e salve como
`legendary.exe` na [pasta de dados](#dados), ou em `vendor` ao lado do código. Testado com a versão 0.21.1. Ele é
GPL-3.0 e roda como programa separado. Sem ele, os jogos da Epic voltam a depender do launcher.

## Capas e informações

Opções do jogo > Ver detalhes abre uma tela cheia com a descrição inteira, tempo de jogo, última vez, desenvolvedora,
lançamento, tamanho em disco, pasta e o download em andamento. Para cima e para baixo rolam a descrição.

Opções do jogo > Personalizar > Trocar capa, fundo ou logo abre um carrossel com o que a loja, o SteamGridDB e a IGN
têm, ou um arquivo do PC. Gênero, ano e descrição vêm da Steam (em português) e da IGN, sozinhos ou em Buscar
informações. O SteamGridDB funciona sem chave; com uma chave gratuita, usa a API oficial.

Opções do jogo > Personalizar > Editar informações corrige à mão o nome, a descrição, o gênero, a desenvolvedora, a
publicadora e a data. O que foi corrigido não muda ao sincronizar, e Desfazer as mudanças busca o original de novo.

Descrições que só existem em inglês podem ser traduzidas, no assistente do primeiro início ou em Configurações >
Biblioteca. O tradutor (23 MB, o mesmo do Firefox) funciona no próprio PC, sem conta e sem enviar nada. Desligar devolve os textos originais e apaga o tradutor. O motor é o
[fxtranslate](https://crates.io/crates/fxtranslate), sob a licença MPL 2.0.

## Saves

Quando um jogo de fora da Steam fecha, o Infinity guarda uma cópia do save, se ele mudou. Os da Steam ficam de fora,
porque ela costuma guardar na nuvem; os emulados também, porque o save é do emulador. Opções do jogo > Saves mostra as
cópias, guarda uma na hora e volta a qualquer uma, com o jogo fechado. O save que estava no lugar é guardado antes,
então dá para desfazer. Ficam as dez mais novas de cada jogo, até uns 2 GB. Para desligar: Configurações > Biblioteca.

Onde cada jogo salva vem da lista do [Ludusavi](https://github.com/mtkennerly/ludusavi-manifest), feita da PCGamingWiki.
São uns 2 MB, baixados na primeira cópia e depois uma vez por mês; a procura é no próprio PC. Se um jogo não está nela,
escolha a pasta em Saves > Pasta do save. Saves no registro do Windows ainda não são guardados.

## Ligar e desligar

Em Configurações > Som e tela, "Iniciar com o Windows" abre o Infinity em tela cheia assim que você entra na sua conta.
Ele espera a rede subir antes de sincronizar. O registro aponta para o executável em uso: se ele mudar de pasta, ligue
de novo. Menu > Energia suspende (ou hiberna, se o PC não suspende), reinicia e desliga.

## Botão Home

Com um jogo aberto pelo Infinity, o Home do controle abre um painel por cima dele: voltar, volume, biblioteca, fechar,
tempo jogado, relógio, bateria e downloads. Sem jogo, traz a biblioteca para a frente. O painel é uma janela comum, sem
injetar nada no jogo; em tela cheia exclusiva o jogo pode minimizar. Pausar o jogo com o painel aberto é uma escolha
por jogo e não serve para jogo online. O botão é lido pelo XInput; controles da Sony ainda não têm suporte ao Home.

Em Configurações > Controle dá para tirar o botão da Steam e da Game Bar, e devolver. Não precisa de administrador.

## Conquistas

A tela de detalhes mostra as conquistas de cada jogo, com título e descrição em português, ícone e quantos jogadores já
têm. A lista é pública na Steam. Nos jogos dela, o que saiu vem do que o cliente guarda no PC, com data, ou da conta
conectada. Nos jogos de fora, diga qual é o jogo e marque as conquistas à mão: não há como ler isso dos saves de forma
geral, porque cada jogo grava do seu jeito. O Infinity nunca desbloqueia nada na Steam.

Nos emulados de PlayStation 1 e 2, PSP, GameCube e Wii, elas vêm do RetroAchievements, em inglês. Conecte em
Configurações > Contas, com o nome de usuário e a Web API Key do site; a senha não é pedida. Quem desbloqueia é o
emulador, então entre com a mesma conta nos ajustes dele. O jogo é achado pelo nome, e X troca se não for o certo.
Sem a conta, esses jogos seguem marcados à mão, como os de Game Boy, GBA e DS, cujos emuladores não avisam o site.

## Emuladores

Menu > Emuladores instala um emulador por console com um toque, sempre do projeto oficial e em uma pasta própria, com
saves e configurações dentro dela:

| Console | Emulador | Precisa de |
| --- | --- | --- |
| PlayStation | DuckStation | BIOS |
| PlayStation 2 | PCSX2 | BIOS |
| PlayStation 3 | RPCS3 | firmware oficial (`PS3UPDAT.PUP`) |
| PlayStation 4 | shadPS4 | |
| PSP | PPSSPP | |
| Game Boy e GBA | mGBA | |
| Nintendo DS | melonDS | |
| GameCube e Wii | Dolphin | |
| Xbox 360 | Xenia Canary | |

O SHA-256 publicado pelo GitHub é conferido antes de instalar; o Dolphin sai do próprio site, que não publica um. Os
emuladores ficam em `Emuladores`, na primeira pasta `Games` ou `Jogos` do PC, ou na pasta que você escolher antes do primeiro, e os jogos em `Emuladores\Jogos\<console>`
ou em outra pasta escolhida. BIOS, firmware e jogos não são baixados: use os seus. Atualizar mantém saves e
configurações. O PCSX2 já entra com o controle mapeado (`assets/emulators/PCSX2.ini`) e sem o assistente inicial.

### Ajustes

PCSX2 e PPSSPP têm uma linha **Ajustes** no menu do console: resolução, filtros, sincronia, desempenho e afins, sem
abrir a janela do emulador. O app muda só a linha pedida no arquivo de configuração, então o que ele não conhece fica
como está. O emulador precisa estar fechado, porque ele regrava o arquivo ao sair.

Os emuladores não contam quais opções têm, então a lista é nossa e fica em `assets/emulators/ajustes`, com a versão em
que foi conferida. Este teste compara a lista com o código da versão mais nova de cada projeto e diz o que sumiu:

```powershell
cargo test --lib lista_bate_com_a_versao_nova -- --ignored --nocapture
```

## Idiomas

Português, inglês e espanhol. O app segue o idioma do sistema, e dá para fixar outro em Configurações > Aparência >
Idioma. Os textos que vêm das lojas também são pedidos nesse idioma; os que já estavam na biblioteca ficam como estão.
Os preços saem sempre em reais.

O português está no código, dentro de `t!("…")`, e serve de chave. As traduções ficam em `assets/languages`, um arquivo
por língua. `cargo test traducoes_estao_completas` diz o que falta e o que sobra.

## Recompilações

Menu > Recompilações lista jogos de console que a comunidade refez como programas de PC, sem emulador. Cada um mostra o
que precisa da sua cópia do jogo, em que sistema funciona e a página oficial. Nenhum jogo é distribuído.

**Instalar** baixa a última versão do projeto oficial, confere o SHA-256 publicado pelo GitHub e põe o jogo na
biblioteca. Fica em `Recomps`, na primeira pasta `Games` ou `Jogos` do PC, ou em outra escolhida antes da primeira, e atualizar mantém o que o jogo gravou ali. A
maioria pede a sua cópia ao abrir pela primeira vez; alguns a pedem já na instalação. O inFAMOUS
abre o instalador do próprio projeto, que baixa ferramentas da Microsoft e pode pedir permissão ao Windows; ao terminar,
o jogo entra na biblioteca.

São duas classes. **Dá para zerar** exige uma prova, que a tela abre: o projeto diz, um jogador relatou ou há um recorde
da campanha feito no próprio port. O resto fica **em avaliação**, mesmo quando já é jogável.

### Somar um jogo

Cada jogo é um arquivo em `assets/recomps`, e o nome do arquivo é o identificador dele. A compilação junta e comprime
todos em um só, de uns 3 KB, dentro do executável. Copie um dos arquivos e troque os dados, sem mexer no código. Sem
`proof`, ele entra em avaliação. Atualize `checked` com o dia em que conferiu.

`install` é a receita. Sem ela, só aparece a página do projeto:

```json
"install": {
  "steps": [
    { "do": "download", "package": "opengoal-windows" },
    { "do": "run", "program": "extractor.exe", "args": ["{jogo}", "--extract", "--game", "jak1"] }
  ],
  "file": ["iso"],
  "program": "gk.exe",
  "args": "--game jak1 --portable"
}
```

| Passo | O que faz |
| --- | --- |
| `download` | baixa o .zip da última versão que tenha `package` no nome, confere e abre na pasta do jogo; `sha256` é para versões antigas, em que o GitHub não informa um, e `beta` aceita versões de teste |
| `setup` | baixa o instalador .exe do projeto, abre e espera a pessoa terminar; `into` é a pasta que ele sugere, a partir da pasta pessoal |
| `copy` | copia o arquivo que a pessoa escolheu para `to` |
| `run` | roda um programa ou script `.ps1` que veio no pacote e espera; o que ele escreve fica em `instalacao.log` |

`file` são as extensões do arquivo que a pessoa escolhe, e `{jogo}` é o caminho dele. `program` e `args` abrem o jogo. Os
caminhos partem da pasta do jogo e não saem dela. O trabalho mostrado na tela ("um toque", "pede o arquivo do jogo",
"abre o instalador do projeto") vem dos passos. `shares` aponta outro jogo que já vem no mesmo programa. Para conferir se as receitas ainda acham
os pacotes:

```powershell
cargo test --lib as_receitas_acham_o_pacote -- --ignored --nocapture
```

E para instalar uma de verdade em uma pasta de teste:

```powershell
$env:INFINITY_RECOMPS = "mario-64"; $env:INFINITY_RECOMPS_DIR = "C:\temp\Recomps"
cargo test --lib instala_de_verdade -- --ignored --nocapture
```

## Desempenho

Durante o jogo, o painel do Home mostra temperatura, uso, memória e consumo da placa de vídeo (NVIDIA, pela NVML do
driver), uso do processador e memória, com o gráfico do último minuto. A temperatura do processador é opcional, como
explicado abaixo. Em Configurações > Desempenho há também um contador no canto da tela, que não recebe cliques e some
quando outro programa vem para a frente. Ele mostra só o FPS ou as linhas marcadas ali: FPS, média, 1% pior, tempo de
quadro, uso, temperatura, memória, consumo e ventoinha da placa, uso e temperatura do processador, memória e hora.

No modo seguro, o FPS vem dos avisos de quadro do Windows (ETW), sem entrar no jogo. O Windows só os entrega ao grupo "Usuários de log
de desempenho"; Medir FPS pede para entrar nele, uma vez, e vale depois de sair da conta e entrar de novo. Para
desfazer, em um PowerShell de administrador: `Remove-LocalGroupMember -SID S-1-5-32-559 -Member $env:USERNAME`.

### Modo do contador

Em Configurações > Desempenho > Modo do contador, para todos os jogos, ou nas opções de um jogo, só para ele:

- **Seguro**, o padrão: uma janela por cima. Não toca no jogo, mas não aparece em tela cheia exclusiva.
- **Injetado**: um módulo nosso entra no jogo e desenha o contador em cada quadro. Aparece em tela cheia exclusiva e mede
  o FPS sem a permissão do Windows. Vale para DirectX 11 e 12, e para DirectX 9 em jogos de 32 bits, incluindo os de
  DirectX 8 com um conversor para o 9. Nos outros, o contador volta sozinho para o seguro e avisa.

Um anti-cheat pode fechar o jogo ou banir a conta por causa de um módulo desses. O Infinity procura os mais conhecidos na
pasta do jogo e, se achar um, fica no seguro até a pessoa escolher o injetado naquele jogo e confirmar. Não achar não é
garantia de que não exista. O módulo não se esconde de ninguém, não abre arquivo nem rede, e usá-lo é por conta e risco de
quem liga.

### Temperatura do processador

O Windows só deixa ler esse sensor com um driver e permissão de administrador. Em Configurações > Desempenho > Medir
temperatura do processador, o Infinity instala o [PawnIO](https://pawnio.eu), aberto e assinado, se ele ainda não
estiver no PC, e o `infinity-sensores.exe`, um ajudante que só lê a temperatura. O pedido de administrador aparece uma
vez.

Os jogos abertos pelo Infinity herdariam a permissão dele, por isso ele continua sem ser administrador. O ajudante fica
em `Program Files\Infinity Sensores`, abre por uma tarefa agendada quando um jogo começa, fecha com ele e não recebe
ordens: só informa um número. Desligar ali remove o ajudante e a tarefa. O driver sai à parte, em Remover o driver
PawnIO, porque outros programas podem usá-lo. Por enquanto funciona em processadores Ryzen. Alguns anti-cheats já
reclamaram do PawnIO.

## Configurações

Menu > Configurações: contas, biblioteca, abas, aparência, controle, desempenho, páginas da web, som e tela, e sobre. Em
Biblioteca ficam a ordem dos jogos (mais recentes ou de A a Z), os ocultos e o que é buscado sozinho. As abas começam em
Jogos, Favoritos e Loja; Instalados, Steam, Epic, Meu PC e Emulados são opcionais. Em Aparência ficam o tema, a cor
principal, os menus na lateral ou no centro da tela, a posição da fileira, o tamanho das capas e as animações.
O rodapé mostra os botões do aparelho em uso: teclado, Xbox ou PlayStation. Cada tema tem o próprio layout:
Ferrugem (fileira), Lâmina 05 (abas em lâminas), Maré (categorias em cruz), Canal 7 (quadros em páginas), Reator (lista
e núcleo) e Aurora (faixa de ícones e o jogo na tela inteira). A opção Layout usa a fileira em qualquer um deles. O
fundo de cada tema se move: ondas no Maré, anéis no Reator, faíscas no Ferrugem, poeira de luz no Aurora, lâminas no
Lâmina 05 e a varredura de TV no Canal. Ele para com um jogo aberto ou com o app atrás de outra janela, e desliga em
Aparência > Fundo animado.

O que está escolhido e o fundo têm um degradê, da cor principal para uma vizinha calculada a partir dela (`companion`, em
`src/ui/theme.rs`). Vale também para a cor escolhida por você.

Para criar um tema, acrescente um item em `THEMES`, em `src/ui/theme.rs`. No Maré, as capas podem ser
quadradas, em pé ou deitadas com o logo, em Configurações > Aparência.

No Aurora e no Maré com capas quadradas, elas vêm do SteamGridDB já desenhadas nesse formato, e só são baixadas quando
um desses temas está em uso. Sem uma, a capa comum é cortada. Dá para trocar em Opções > Personalizar > Trocar capa
quadrada.

## Dados

Ficam na pasta `dados`, dentro da pasta do Infinity, instalado ou portátil. Atualizar e instalar por cima não mexem nela.
Um executável solto, como o do `cargo run`, não tem pasta própria e usa `%APPDATA%\Infinity`; a variável `INFINITY_HOME`
troca a pasta. No Linux é a pasta de dados do usuário.

Desinstalar apaga a pasta inteira, com a biblioteca e os logins. As cópias dos saves ficam, em `Documentos\Infinity\saves`.
O ajudante da temperatura sai antes, em Configurações > Desempenho. As chaves dos logins valem para o lugar da pasta: ao
mudar o portátil de lugar, entre de novo nas contas.

As cópias dos saves são arquivos `.zip` comuns,
em `saves`. As sessões das contas são cifradas em AES-256-GCM (`sessions\*.enc`) e a chave fica no Gerenciador de
Credenciais do Windows, como no Hatband. Com a compra dentro do Infinity, o login vale também para a página da loja. O
da Epic fica no perfil das páginas (`web`), cifrado pelo WebView2, e a página da Steam recebe um acesso de um dia, que
não vai para o disco. Desconectar a conta apaga os dois. Com a compra no programa da loja, o login da Epic abre em modo
privado e só o cofre o guarda. O Legendary só recebe o token de acesso da Epic, que dura poucas horas, em um arquivo
apagado logo depois do login.

Na primeira vez que o app instalado abre, ele traz para a pasta dele o que estiver em `%APPDATA%\Infinity`, ou em
`%APPDATA%\PlayRust`, o nome antigo, com capas, ajustes e logins (`src/storage/former.rs`).

## Linux

O app inteiro compila para o Linux, mas ainda **não rodou em um**. O que é do sistema está em `src/system/linux`, com os
mesmos arquivos de `src/system/windows`; um teste garante que ninguém fora dali fale com um sistema direto.

- **Escrito, falta testar**: Steam do sistema ou em Flatpak, jogos da Epic pelo Legendary, controle e botão Home, cofre
  (Secret Service), volume (PipeWire), discos, energia, início automático, uso e temperatura do PC.
- **Jogos de Windows**: abrem com o Proton pelo [UMU](https://github.com/Open-Wine-Components/umu-launcher), cada um com o
  próprio prefixo. O app usa o GE-Proton mais novo que achar na Steam; sem nenhum, o UMU baixa o dele.
- **Falta fazer**: achar a janela do jogo (e, com ela, o painel do Home), páginas da web, FPS e emuladores.

Para usar, o sistema precisa ter `umu-run`, `legendary`, `secret-tool`, `wpctl`, `pw-play` e `xdg-utils`.

## Código

As regras de organização e o vocabulário para quem vem de C# ou Java estão em [AGENTS.md](AGENTS.md); o que vem depois,
em [IDEIAS.md](IDEIAS.md).

- `src/*.rs`, `src/steam`, `src/epic`: núcleo, sem interface.
- `src/store.rs`: o `trait Store`, que cada loja implementa em seu `client.rs`. Para somar uma loja, crie o módulo dela,
  um item em `Source` e uma linha em `Stores::open`; a conta e a aba são ligadas em `accounts.rs` e `tab.rs`.
- `src/settings.rs` e `tab.rs`: preferências e abas.
- `src/shop`: busca nas lojas. Cada uma implementa o `trait Shop`; `matching.rs` junta o mesmo jogo de lojas diferentes.
- `src/install.rs` e `src/update.rs`: onde o app instalado mora, o que ele faz ao ser instalado e removido, e as versões
  novas. `src/ui/update.rs` mostra. O `main` começa por `install::answer_installer`.
- `src/web`: páginas da web, e o controle como mouse e teclado nelas. `src/ui/web` abre, mostra e fecha.
- `src/ui/mod.rs`: o estado. `messages.rs` recebe o que as threads mandam; `browse.rs`, `input.rs`, `typing.rs`,
  `playing.rs` e `shop.rs` mudam o estado. `keyboard.rs` são as teclas do teclado virtual.
- `src/ui/transfers.rs`, `job.rs`, `motion.rs` e `panels/stack.rs`: downloads, buscas em segundo plano, animações e
  painéis abertos, cada um com seu estado.
- `src/system`: tudo que o app pede ao sistema operacional: cofre, janelas, processos, controle, volume, FPS, energia,
  início automático, motor das páginas da web, jogos de Windows em outro sistema. Cada arquivo é um contrato, e as
  pastas `windows` e `linux` o cumprem.
- `src/system/heat.rs` e `src/bin/infinity-sensores.rs`: a temperatura do processador e o ajudante que a lê. O módulo
  que ele carrega no driver está em `assets/pawnio`.
- `src/home.rs`: quem responde ao botão Home. `src/ui/overlay.rs` é o painel que ele abre.
- `src/achievements.rs`: o que as conquistas têm em comum. `src/steam/achievements.rs` e `src/retro.rs` buscam a lista e o
  progresso na Steam e no RetroAchievements.
- `src/language`: o idioma da interface, as macros `t!` e `later!` e o teste das traduções.
- `src/translate`: baixa o tradutor, reconhece o inglês e traduz as descrições. `src/ui/translation.rs` cuida
  da fila.
- `overlay`: o módulo que entra no jogo, um projeto à parte. `hook.rs` acha o quadro, `stage.rs` decide quem desenha e até
  quando, `d3d11.rs` e `d3d12.rs` desenham, e `d3d9` faz tudo isso para o DirectX 9. `protocol.rs` é a memória dividida
  com o app, que está em `src/system/overlay.rs`. `src/ui/injection.rs` decide quando entrar e quando desistir.
  Mexeu nele? `tools/modulo.ps1` e `cargo test --lib desenha_em -- --include-ignored`, antes com
  `QUADROS="12 simulada"`: assim um erro vira mensagem do validador, e não uma placa de vídeo travada.
- `src/anticheat.rs`: reconhece um anti-cheat pelos arquivos do jogo.
- `src/saves`: a lista de onde os jogos salvam (`list.rs`), a procura no disco (`locate.rs`) e as cópias (`archive.rs`).
  `src/ui/panels/saves.rs` mostra e restaura.
- `src/emulators`: catálogo, instalação, jogos e ajustes dos emuladores.
- `src/recomps`: o catálogo de recompilações, que o `build.rs` monta com os arquivos de `assets/recomps`. `recipe.rs` são
  os passos que uma receita pode ter, e `install.rs` os executa.
- `src/package`: baixar, conferir e abrir um pacote do GitHub, para emuladores e recompilações.
- `src/ui/monitor.rs`: junta as medições do PC e os quadros durante o jogo.
- `src/ui/panels`: o que cada painel oferece e faz (configurações, instalar, contas, arquivos, artes, informações).
- `src/ui/panels/setup.rs` e `src/ui/view/setup.rs`: o assistente do primeiro início, com os passos em `Step`.
- `src/ui/view`: só desenho. `layouts` tem um arquivo por layout de tema, e `launch.rs` é a transição ao abrir um jogo.
- `src/ui/theme.rs`, `decor.rs` e `images.rs`: temas, fundos animados e cache de imagens.
- `src/ui/icons.rs` e `assets/icons`: ícones, embutidos no executável; a origem de cada um está em `LICENCAS.md`.
- `cargo fmt` e `cargo clippy --all-targets` antes de cada commit; o estilo está em `rustfmt.toml`.
- `cargo run --example downloads`: mostra o progresso que a Steam está gravando.
- `cargo run --example scan`: mostra no terminal o que a sincronização encontra.
- `cargo run --example controle`: mostra o que chega do controle.
- `INFINITY_STEAM`: usa outra pasta como se fosse a da Steam, para testar sem mexer na de verdade.
- `INFINITY_LEGENDARY`: usa outro executável no lugar do Legendary.
- `INFINITY_UPDATES`: pasta ou endereço de onde o app instalado busca versões novas, no lugar do repositório.
- `tools/instalador.ps1`: monta o instalador, o portátil e o pacote de atualização.
- `tools/captura.ps1`: abre em janela, manda teclas e salva capturas.
