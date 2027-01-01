# Guia do Infinity

[English](guide.md) · **Português**

O que cada parte faz e onde fica. A apresentação está no [README](../README.pt-BR.md).

[Controles](#controles) ·
[Primeiro início](#primeiro-início) ·
[Instalar e atualizar](#instalar-e-atualizar) ·
[De onde vêm os jogos](#de-onde-vêm-os-jogos) ·
[Loja](#loja) ·
[Instalar jogos](#instalar-jogos) ·
[Downloads](#downloads) ·
[Capas e informações](#capas-e-informações) ·
[Saves](#saves) ·
[Conquistas](#conquistas) ·
[Emuladores](#emuladores) ·
[Recompilações](#recompilações) ·
[Botão Home](#botão-home) ·
[Desempenho](#desempenho) ·
[Teclado virtual](#teclado-virtual) ·
[Páginas da web](#páginas-da-web) ·
[Ligar e desligar](#ligar-e-desligar) ·
[Configurações e temas](#configurações-e-temas) ·
[Idiomas](#idiomas) ·
[Dados](#dados) ·
[Relatórios de falha](#relatórios-de-falha)

## Controles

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

O DualSense e o DualShock 4 fazem aqui tudo o que um controle de Xbox faz, com cabo ou Bluetooth: X é o A, círculo é o B,
quadrado é o X, triângulo é o Y e PS é o Home. O Infinity só os escuta, pela [SDL](https://www.libsdl.org), então a luz,
a vibração e os gatilhos continuam com o jogo. Por Bluetooth, a bateria só aparece depois que um jogo ou a Steam liga o
modo completo do controle. Esse suporte é novo e ainda não foi testado com um controle de verdade.

## Primeiro início

Um assistente em seis passos, todo no controle: idioma, pastas dos emuladores e das recompilações, contas, tema, últimos
detalhes (saves, início com o Windows, tradução das descrições) e o que trazer primeiro. Cada passo dá para seguir sem
mudar nada, e Start pula tudo. Fechar no meio traz o assistente de volta na próxima vez. Para refazer, Configurações >
Sobre.

## Instalar e atualizar

São dois arquivos, e nenhum pede administrador:

- `Infinity-Instalador.exe` mostra a licença, pergunta a pasta e instala, com a cara do app e pelo controle também.
  Sugere uma pasta `Infinity` em cada disco do PC, a do disco com mais espaço primeiro, e nunca usa uma que já tenha
  outras coisas. Se o Infinity já está instalado, vai direto para a atualização, no mesmo lugar, e mantém os dados.
- `Infinity-win-Portable.zip` é a mesma coisa sem instalar: extraia onde quiser.

Nos dois, Configurações > Sobre procura, baixa e aplica as versões novas. Ao abrir, o Infinity só avisa que existe uma;
dá para desligar ali mesmo.

A lista de emuladores e recompilações se atualiza sozinha ao abrir, sem versão nova do app: vem do
[infinity-deps](https://github.com/abimaelmiranda/infinity-deps). Desligar a procura de versões também desliga essa. Um
item com **atualize o Infinity** precisa de uma versão mais nova do app.

## De onde vêm os jogos

- **Steam**, sem login: instalados, já jogados e o tempo de jogo, lidos do cliente local.
- **Steam**, com login por QR code: a biblioteca inteira da conta. A sessão se renova sozinha.
- **Epic Games**, sem login: instalados pelo launcher. Com login, feito dentro do app: a biblioteca inteira.
- **Fora das lojas**: menu > Adicionar jogo escolhe um arquivo de início (`.exe`, `.cmd`, `.bat` ou `.sh` no Linux) ou procura em pastas; também dá para arrastar um
  arquivo compatível para a janela. O nome é procurado na Steam, no SteamGridDB e na IGN, então jogo que não está na Steam também
  ganha capa e descrição.
  Para trocar o arquivo de um jogo manual já cadastrado, use Opções > Personalizar > Opções de inicialização > Trocar arquivo de início. O histórico e o nome são mantidos.

### Organizar jogos

Menu > Buscar e filtrar reúne a busca, coleções, gênero, plataforma, situação e agrupamento das versões das lojas.
Os filtros podem ser combinados e o cabeçalho sinaliza quando estão ativos. Limpar filtros e busca volta à biblioteca completa.
Crie ou associe coleções a um jogo em Personalizar > Editar informações > Coleções. Marque as existentes ou crie e edite os nomes separados por vírgulas.
Os jogos da Steam e da Epic com a mesma identificação compatível aparecem juntos quando o agrupamento está ligado; cada loja
mantém sua própria ficha, e as abas de loja continuam mostrando suas versões. Em Personalizar > Versão preferida, escolha
qual versão aparece na biblioteca geral. O painel de busca também mostra o total de jogos e o tempo jogado registrado.

### Opções de inicialização

Em Personalizar > Opções de inicialização, os jogos abertos por um arquivo próprio podem escolher o arquivo de início,
argumentos, pasta de trabalho, variáveis de ambiente (`NOME=valor | OUTRA=valor`) e um programa auxiliar antes e depois do jogo.
Os `.cmd` e `.bat` abrem sem janela de terminal no Windows por padrão. Ligue Mostrar console do script se precisar interagir com ele.
Os caminhos são escolhidos pelo navegador do Infinity, com opção de voltar ao padrão. O auxiliar abre separadamente;
o segundo abre quando o jogo termina e pôde ser acompanhado. As variáveis valem para os processos abertos pelo perfil.
No Linux, escolha execução automática, nativa ou Proton, e a pasta de uma versão instalada do Proton, se quiser.
Jogos que abrem pelo cliente da loja mantêm a forma de execução da loja; atalhos `.lnk` e `.url` não aceitam o ambiente personalizado no Windows.

Mais lojas estão por vir.

## Loja

A aba Loja busca um jogo na Steam e na Epic e mostra o preço de cada uma, com desconto. Na página do jogo, escolha a
loja: a página dela abre dentro do Infinity, e ao sair a biblioteca sincroniza para mostrar o que foi comprado. X abre a
mesma página no programa da loja, ou no navegador; Configurações > Páginas da web > Comprar jogos troca qual vem
primeiro. A página já abre na conta que está conectada no app. O pagamento é sempre com a loja: o Infinity não lê cartão
nem senha. Com as páginas da web desligadas, vale só o caminho de fora. A busca da Epic usa o endereço do site dela, que
não é uma API pública e pode mudar.

## Instalar jogos

Confirme um jogo não instalado e escolha o disco. O progresso aparece no próprio Infinity.

- **Steam**: escolha a biblioteca (disco) no próprio Infinity. A Steam reabre sem janela com `+app_install`, e o
  progresso vem dos arquivos que ela grava enquanto baixa. Se ela não aceitar o pedido, abre a janela de instalação
  normal.
- **Epic Games**: escolha o disco e o Infinity baixa pelo [Legendary](https://github.com/legendary-gl/legendary), sem o
  launcher da Epic. O jogo vai para `X:\Epic Games` e também abre, atualiza e desinstala por aqui. Fechar o Infinity
  interrompe o download; instalar de novo no mesmo disco continua de onde parou. Os pré-requisitos do jogo, como o
  Visual C++, não são instalados.

Opções do jogo > Desinstalar apaga o jogo pela Steam, também sem janela; um download em andamento tem Cancelar
instalação. Um jogo instalado pelo Epic Games Launcher é removido na biblioteca dele, que o Infinity abre.

O que for instalado ou removido direto na loja aparece aqui sozinho.

### Legendary

O Infinity oferece baixá-lo no assistente do primeiro início, em Configurações > Contas e ao instalar um jogo da Epic.
Vem da [página oficial](https://github.com/legendary-gl/legendary/releases), na versão 0.21.1, a que testamos, e só fica
no disco se o SHA-256 conferir. Vai para a [pasta de dados](#dados). Ele é GPL-3.0 e roda como programa separado. Sem
ele, os jogos da Epic dependem do launcher.

## Downloads

Menu > Downloads reúne as instalações das lojas, emuladores, recompilações e os arquivos da fila. O motor de arquivos e torrents é o
[aria2](https://github.com/aria2/aria2), um programa livre separado. No Windows, escolha Baixar motor aria2 para instalá-lo com a verificação
do SHA-256 fixado; o pacote ocupa cerca de 2,5 MB. No Linux, instale `aria2` pelo gerenciador de pacotes do sistema. O Infinity usa uma conexão
RPC local com chave aleatória, sem expor o controle pela rede.

- Adicionar download aceita URL HTTP/HTTPS, link magnet ou arquivo `.torrent`. Em Preferências > Pasta padrão de download, escolha um destino fixo para pular a seleção a cada download. Use Perguntar a cada download para voltar à escolha manual; o Infinity lembra a última pasta usada.
- Abra um item para ver o andamento, conexões de um torrent e velocidade, pausar, retomar, tentar novamente ou abrir a pasta.
  Remover da lista cancela a tarefa e retira o registro; os arquivos ficam no disco.
- A fila continua na próxima abertura, e os arquivos incompletos usam os controles de retomada do aria2. O histórico de itens terminados fica na pasta de dados.
- Preferências reúne o número de downloads simultâneos, os limites globais de download e upload, pausa/retomada da fila e seeding dos novos torrents até 1:1. O padrão termina após o download; durante a transferência o torrent pode enviar partes.
- As instalações de jogos mantêm as ações oferecidas por cada loja. Os limites próprios do aria2 não controlam a velocidade da Steam ou da Epic.

HTTP usa até oito conexões por servidor quando há suporte a ranges e espaço suficiente para dividir o arquivo. A retomada usa o arquivo de controle do motor; se o servidor não aceitar a retomada, o motor avisa em vez de sobrescrever o arquivo.
Os links adicionados ficam localmente na fila para que possam ser retomados. O Infinity nunca abre automaticamente os arquivos baixados.

## Capas e informações

Opções do jogo > Ver detalhes abre uma tela cheia com a descrição inteira, tempo de jogo, última vez, desenvolvedora,
lançamento, tamanho em disco, pasta e o download em andamento. Para cima e para baixo rolam a descrição.

Opções do jogo > Personalizar > Trocar capa, fundo ou logo abre um carrossel com o que a loja, o SteamGridDB e a IGN
têm, ou um arquivo do PC. Gênero, ano e descrição vêm da Steam (em português) e da IGN, sozinhos ou em Buscar
informações. O SteamGridDB funciona sem chave; com uma chave gratuita, usa a API oficial.

Opções do jogo > Personalizar > Editar informações corrige à mão o nome, a descrição, o gênero, a desenvolvedora, a
publicadora e a data. O que foi corrigido não muda ao sincronizar, e Desfazer as mudanças busca o original de novo.

Descrições que só existem em inglês podem ser traduzidas, no assistente do primeiro início ou em Configurações >
Biblioteca. O tradutor (23 MB) funciona no próprio PC, sem conta e sem enviar nada. Desligar devolve os textos originais
e apaga o tradutor. O modelo é o do Firefox, da Mozilla, baixado de uma
[cópia no nosso repositório](https://github.com/abimaelmiranda/infinity/releases/tag/tradutor-enpt-3.0); o motor é o
[fxtranslate](https://crates.io/crates/fxtranslate). Os dois usam a licença MPL 2.0.

## Saves

Quando um jogo de fora da Steam fecha, o Infinity guarda uma cópia do save, se ele mudou. Os da Steam ficam de fora,
porque ela costuma guardar na nuvem; os emulados também, porque o save é do emulador. Opções do jogo > Saves mostra as
cópias, guarda uma na hora e volta a qualquer uma, com o jogo fechado. O save que estava no lugar é guardado antes,
então dá para desfazer. Ficam as dez mais novas de cada jogo, até uns 2 GB. Para desligar: Configurações > Biblioteca.

Onde cada jogo salva vem da lista do [Ludusavi](https://github.com/mtkennerly/ludusavi-manifest), feita da PCGamingWiki.
São uns 2 MB, baixados na primeira cópia e depois uma vez por mês; a procura é no próprio PC. Se um jogo não está nela,
escolha a pasta em Saves > Pasta do save. Saves no registro do Windows ainda não são guardados.

## Conquistas

A tela de detalhes mostra as conquistas de cada jogo, com título e descrição em português, ícone e quantos jogadores já
têm. A lista é pública na Steam. Nos jogos dela, o que saiu vem do que o cliente guarda no PC, com data, ou da conta
conectada. Nos jogos de fora, diga qual é o jogo e marque as conquistas à mão: não há como ler isso dos saves de forma
geral, porque cada jogo grava do seu jeito. O Infinity nunca desbloqueia nada na Steam.

Nos emulados de PlayStation 1 e 2, PSP, GameCube e Wii, elas vêm do RetroAchievements, em inglês. Conecte em
Configurações > Contas, com o nome de usuário e a Web API Key do site; a senha não é pedida. Quem desbloqueia é o
emulador, então entre com a mesma conta nos ajustes dele. O jogo é achado pelo nome, e X troca se não for o certo. Sem a
conta, esses jogos seguem marcados à mão, como os de Game Boy, GBA e DS, cujos emuladores não avisam o site.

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
emuladores ficam em `Emuladores`, na primeira pasta `Games` ou `Jogos` do PC, e os jogos em
`Emuladores\Jogos\<console>`, ou em outras pastas escolhidas. Trocar a dos emuladores não move os que já estão
instalados. BIOS, firmware e jogos não são baixados: use os seus. Atualizar mantém saves e configurações. O PCSX2 já
entra com o controle mapeado e sem o assistente inicial.

### Ajustes

PCSX2 e PPSSPP têm uma linha **Ajustes** no menu do console: resolução, filtros, sincronia, desempenho e afins, sem
abrir a janela do emulador. O app muda só a linha pedida no arquivo de configuração, então o que ele não conhece fica
como está. O emulador precisa estar fechado, porque ele regrava o arquivo ao sair.

## Recompilações

Menu > Recompilações lista jogos de console que a comunidade refez como programas de PC, sem emulador, separados
por console. Cada um mostra o que precisa da sua cópia do jogo, em que sistema funciona e a página
oficial. Nenhum jogo é distribuído.

**Instalar** baixa a última versão do projeto oficial, confere o SHA-256 publicado pelo GitHub e põe o jogo na
biblioteca. Fica em `Recomps`, na primeira pasta `Games` ou `Jogos` do PC, ou em outra escolhida, e atualizar mantém o
que o jogo gravou ali. A maioria pede a sua cópia ao abrir pela primeira vez; alguns a pedem já na instalação, como o
inFAMOUS 2 e o Ratchet & Clank: Tools of Destruction, que são montados ali mesmo, e o God of War III e o The Order: 1886, que já abrem configurados. O primeiro
inFAMOUS abre o instalador do próprio projeto, que baixa ferramentas da Microsoft e pode pedir permissão ao Windows; ao
terminar, o jogo entra na biblioteca.

**Desinstalar**, no menu do projeto ou nas opções do jogo, pede confirmação e apaga a pasta dele, com os saves que
estiverem nela. O jogo sai da biblioteca. O inFAMOUS fica fora dessa pasta, então os arquivos dele continuam no PC.

**Opções da recompilação**, nas opções do jogo, muda sem abrir o jogo o que mais importa em cada projeto: modo de tela,
resolução, limite de quadros e qualidade da imagem. O resto fica como está. Alguns projetos só criam o arquivo de
ajustes na primeira vez, e o app pede para abrir o jogo antes. No God of War III, no The Order: 1886 e no primeiro
inFAMOUS, que abrem direto no jogo, **Todas as opções** abre a janela do próprio projeto. O GoW Native PC, do primeiro
God of War, só se ajusta por ele mesmo.

A classificação segue a ideia da lista do RPCS3. **Jogável** exige uma prova de que alguém foi até o fim, que a tela
abre: o projeto diz, um jogador relatou ou há um recorde da campanha feito no próprio port. **Entra no jogo** é o resto:
roda, mas o final ainda não foi confirmado.

## Botão Home

Com um jogo aberto pelo Infinity, o Home do controle abre um painel por cima dele: voltar, volume, contador de
desempenho, biblioteca, fechar, tempo jogado, relógio, bateria e downloads. Sem jogo, traz a biblioteca para a frente. O painel é uma janela comum, sem
injetar nada no jogo; em tela cheia exclusiva o jogo pode minimizar. O painel abre no monitor do jogo.

Alguns jogos leem o controle mesmo sem estar na frente, e só pausados param de responder junto com o painel. Por isso os
que não vieram de uma loja, emulados ou não, pausam sozinhos quando nenhum anti-cheat é encontrado. Os das lojas só
pausam se você pedir. A escolha fica no próprio painel, vale por jogo e não serve para jogo online.

Em Configurações > Controle dá para tirar o botão da Steam e da Game Bar, e devolver. Não precisa de administrador.

## Desempenho

Durante o jogo, o painel do Home mostra temperatura, uso, memória e consumo da placa de vídeo (NVIDIA, pela NVML do
driver), uso do processador e memória, com o gráfico do último minuto. A temperatura do processador é opcional, como
explicado abaixo. Em Configurações > Desempenho há também um contador no canto da tela, que não recebe cliques e some
quando outro programa vem para a frente. O painel do Home também o liga e desliga, sem sair do jogo. Ele mostra só o FPS ou as linhas marcadas ali: FPS, média, 1% pior, tempo de
quadro, uso, temperatura, memória, consumo e ventoinha da placa, uso e temperatura do processador, memória e hora.

No modo seguro, o FPS vem dos avisos de quadro do Windows (ETW), sem entrar no jogo. O Windows só os entrega ao grupo
"Usuários de log de desempenho"; Medir FPS pede para entrar nele, uma vez, e vale depois de sair da conta e entrar de
novo. Para desfazer, em um PowerShell de administrador: `Remove-LocalGroupMember -SID S-1-5-32-559 -Member
$env:USERNAME`.

### Modo do contador

Em Configurações > Desempenho > Modo do contador, para todos os jogos, ou nas opções de um jogo, só para ele:

- **Seguro**, o padrão: uma janela por cima. Não toca no jogo, mas não aparece em tela cheia exclusiva.
- **Injetado**: um módulo nosso entra no jogo e desenha o contador em cada quadro. Aparece em tela cheia exclusiva e
  mede o FPS sem a permissão do Windows. Vale para DirectX 11 e 12, e para DirectX 9 em jogos de 32 bits, incluindo os
  de DirectX 8 com um conversor para o 9. Nos outros, o contador volta sozinho para o seguro e avisa.

Um anti-cheat pode fechar o jogo ou banir a conta por causa de um módulo desses. O Infinity procura os mais conhecidos
na pasta do jogo e, se achar um, fica no seguro até a pessoa escolher o injetado naquele jogo e confirmar. Não achar não
é garantia de que não exista. O módulo não se esconde de ninguém, não abre arquivo nem rede, e usá-lo é por conta e
risco de quem liga.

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

## Teclado virtual

Com o controle em uso, qualquer campo de texto abre um teclado na tela. LB é o Shift, que vale para a próxima letra, e
RB troca para os símbolos. X apaga, Y dá espaço, Start termina e B fecha. Cada tecla mostra o seu botão. Ao tocar em uma
tecla do teclado de verdade, o virtual sai.

## Páginas da web

Menu > Páginas da web abre Spotify, YouTube, Twitch ou um endereço escrito, dentro do app. No controle, o analógico
esquerdo move o cursor, o direito rola, e o teclado virtual abre ao clicar em um campo (ou no Y). Ao sair, uma página
que está tocando continua no fundo; as outras fecham. O login da Epic usa a mesma tela.

Usa o WebView2, o motor do Edge que já vem no Windows. Fechada, a página não deixa nenhum processo. Aberta, um site como
o Spotify usa uns 650 MB. Vem ligado; Configurações > Páginas da web desliga tudo e apaga logins e cookies. Downloads e
pedidos de câmera, microfone, localização e notificações são recusados.

## Ligar e desligar

Em Configurações > Som e tela, "Iniciar com o Windows" abre o Infinity em tela cheia assim que você entra na sua conta.
Ele espera a rede subir antes de sincronizar. O registro aponta para o executável em uso: se ele mudar de pasta, ligue
de novo. Menu > Energia suspende (ou hiberna, se o PC não suspende), reinicia e desliga.

## Configurações e temas

Menu > Configurações: contas, biblioteca, abas, aparência, controle, desempenho, páginas da web, som e tela, e sobre. Em
Biblioteca ficam a ordem dos jogos (mais recentes ou de A a Z), os ocultos e o que é buscado sozinho. As abas começam em
Jogos, Favoritos e Loja; Instalados, Steam, Epic, Meu PC e Emulados são opcionais. Em Aparência ficam o tema, a cor
principal, os menus na lateral ou no centro da tela, a posição da fileira, o tamanho das capas e as animações. O rodapé
mostra os botões do aparelho em uso: teclado, Xbox ou PlayStation. Cada tema tem o próprio layout: Ferrugem (fileira),
Lâmina 05 (abas em lâminas), Maré (categorias em cruz), Canal 7 (quadros em páginas), Reator (lista e núcleo) e Aurora
(faixa de ícones e o jogo na tela inteira). A opção Layout usa a fileira em qualquer um deles. O fundo de cada tema se
move: ondas no Maré, anéis no Reator, faíscas no Ferrugem, poeira de luz no Aurora, lâminas no Lâmina 05 e a varredura
de TV no Canal. Ele para com um jogo aberto ou com o app atrás de outra janela, e desliga em Aparência > Fundo animado.

O que está escolhido e o fundo têm um degradê, da cor principal para uma vizinha calculada a partir dela. Vale também
para a cor escolhida por você.

No Maré, as capas podem ser quadradas, em pé ou deitadas com o logo, em Configurações > Aparência.

No Aurora e no Maré com capas quadradas, elas vêm do SteamGridDB já desenhadas nesse formato, e só são baixadas quando
um desses temas está em uso. Sem uma, a capa comum é cortada. Dá para trocar em Opções > Personalizar > Trocar capa
quadrada.

## Idiomas

Português, inglês e espanhol. O app segue o idioma do sistema, e dá para fixar outro em Configurações > Aparência >
Idioma. Os textos que vêm das lojas também são pedidos nesse idioma; os que já estavam na biblioteca ficam como estão.
Os preços usam o país da configuração regional do sistema e os valores retornados por cada loja. Ofertas com moedas diferentes não são comparadas como se tivessem o mesmo valor.

## Dados

Ficam na pasta `dados`, dentro da pasta do Infinity, instalado ou portátil. Atualizar e instalar por cima não mexem
nela. Um executável solto, como o do `cargo run`, não tem pasta própria e usa `%APPDATA%\Infinity`; a variável
`INFINITY_HOME` troca a pasta. No Linux é a pasta de dados do usuário.

Desinstalar apaga a pasta inteira, com a biblioteca e os logins. As cópias dos saves ficam, em
`Documentos\Infinity\saves`. O ajudante da temperatura sai antes, em Configurações > Desempenho. As chaves dos logins
valem para o lugar da pasta: ao mudar o portátil de lugar, entre de novo nas contas.

As cópias dos saves são arquivos `.zip` comuns, em `saves`. As sessões das contas são cifradas em AES-256-GCM
(`sessions\*.enc`) e a chave fica no Gerenciador de Credenciais do Windows. Com a compra dentro do Infinity, o login
vale também para a página da loja. O da Epic fica no perfil das páginas (`web`), cifrado pelo WebView2, e a página da
Steam recebe um acesso de um dia, que não vai para o disco. Desconectar a conta apaga os dois. Com a compra no programa
da loja, o login da Epic abre em modo privado e só o cofre o guarda. O Legendary só recebe o token de acesso da Epic,
que dura poucas horas, em um arquivo apagado logo depois do login.

Na primeira vez que o app instalado abre, ele traz para a pasta dele o que estiver em `%APPDATA%\Infinity`, ou em
`%APPDATA%\PlayRust`, o nome antigo, com capas, ajustes e logins.

## Relatórios de falha

Se o Infinity fechar por erro, ele guarda o que aconteceu em `falhas`, na [pasta de dados](#dados), e avisa quando abrir
de novo. Ficam as três falhas mais recentes, cada uma com um texto e um retrato do programa (`.dmp`).

Nada é enviado sozinho. Para mandar, Configurações > Sobre > Relatórios de falha junta tudo em `Infinity-falhas.zip` e
abre a pasta. Anexe o arquivo em um [relato no GitHub](https://github.com/abimaelmiranda/infinity/issues), lembrando que
os relatos são públicos.

O arquivo leva a versão, o erro e o caminho dele no programa. O conteúdo da memória fica de fora, porque ali pode haver
uma senha ou uma sessão, e o nome da sua pasta pessoal é trocado por `~`. O texto do erro pode citar um arquivo ou um
jogo; leia antes de mandar. Algumas falhas em que o Windows encerra o programa na hora não deixam registro.

Em Configurações > Abas, ative abas individuais por console (PS2, PS4 etc.) ou a aba Recompilações. Todas começam desativadas.
