<div align="center">

[English](README.md) · **Português**

<img src="docs/images/icon.png" width="88" alt="">

# Infinity

**Todos os seus jogos em um lugar só, com cara de console.**

As suas lojas, jogos avulsos, emuladores e recompilações, do sofá e pelo controle.<br>
Livre, de código aberto e feito para ser multiplataforma. Por enquanto, só testado no Windows.

[Telas](#telas) · [Temas](#temas) · [Instalar](#instalar) · [Avisos](#avisos) · [Guia completo](docs/guide.pt-BR.md)

</div>

![Tela inicial do Infinity, com a fileira de jogos e a arte do jogo escolhido ao fundo](docs/images/pt-BR/home.webp)

## O que ele faz

- **Junta as suas lojas.** Steam e Epic Games já são suportadas, e mais estão por vir. Também aceita qualquer jogo do PC.
  Capas, logos e descrições chegam sozinhos.
- **Instala sem abrir a loja.** Escolha o disco e acompanhe o download ali mesmo.
- **Gerencia downloads.** Arquivos HTTP e torrents, com fila persistente, pausa e retomada, junto às instalações de jogos.
- **Compara preços.** Busca em todas as lojas suportadas de uma vez; a página da escolhida abre dentro do app.
- **Instala emuladores com um toque.** Nove, do PlayStation ao Xbox 360, sempre do projeto oficial.
- **Encontra recompilações.** Jogos de console refeitos pela comunidade como programas de PC, com a classificação
  de cada uma.
- **Cuida dos saves.** Guarda cópias dos jogos sem save na nuvem da loja, e volta a qualquer uma.
- **Mostra conquistas.** Dos jogos de PC e, nos emulados, do RetroAchievements.
- **Acompanha o jogo.** O botão Home abre um painel por cima, com volume, bateria e desempenho; o contador de FPS é
  opcional.
- **Funciona todo no controle.** Com teclado virtual, sons, tela cheia ao ligar o PC e até Spotify e YouTube.

Em português, inglês e espanhol.

## Telas

| | |
| --- | --- |
| ![Capas em grade](docs/images/pt-BR/library.webp)<br>**Biblioteca** em grade | ![Página do Cyberpunk 2077, com tempo de jogo e descrição](docs/images/pt-BR/details.webp)<br>**Detalhes** de cada jogo |
| ![Busca por Hades com o preço de cada loja](docs/images/pt-BR/store.webp)<br>**Loja** com os preços lado a lado | ![Lista de conquistas com a porcentagem de jogadores](docs/images/pt-BR/achievements.webp)<br>**Conquistas** |
| ![Lista de consoles e seus emuladores](docs/images/pt-BR/emulators.webp)<br>**Emuladores** | ![Lista de recompilações, com a situação de cada uma](docs/images/pt-BR/recompilations.webp)<br>**Recompilações** |
| ![Carrossel de capas para escolher](docs/images/pt-BR/covers.webp)<br>**Troca de capa**, fundo e logo | ![Configurações de desempenho](docs/images/pt-BR/performance.webp)<br>**Desempenho** e contador |

## Temas

Seis, e cada um muda o layout inteiro, não só as cores. A cor principal pode ser a do tema, a da capa do jogo ou uma
sua, e o fundo se move.

| | |
| --- | --- |
| ![Tema Ferrugem](docs/images/pt-BR/theme-ferrugem.webp)<br>**Ferrugem**: fileira de capas | ![Tema Lâmina 05](docs/images/pt-BR/theme-lamina.webp)<br>**Lâmina 05**: abas em lâminas |
| ![Tema Maré](docs/images/pt-BR/theme-mare.webp)<br>**Maré**: categorias em cruz | ![Tema Canal 7](docs/images/pt-BR/theme-canal.webp)<br>**Canal 7**: quadros em páginas |
| ![Tema Reator](docs/images/pt-BR/theme-reator.webp)<br>**Reator**: lista e núcleo | ![Tema Aurora](docs/images/pt-BR/theme-aurora.webp)<br>**Aurora**: o jogo na tela inteira |

## Instalar

Baixe o Infinity em [Releases](https://github.com/abimaelmiranda/infinity/releases):

- **Windows**: `Infinity-Instalador.exe` pergunta a pasta e instala, sem pedir administrador.
- **Windows, sem instalar**: `Infinity-win-Portable.zip` roda de onde for extraído.
- **Linux, experimental**: o `.AppImage`. Marque como executável e abra.

> [!NOTE]
> A ideia é o Infinity ser multiplataforma, mas até agora só testamos no Windows. A versão para Linux é montada junto com
> cada release e ninguém jogou nela ainda: espere falhas e
> [conte para nós](https://github.com/abimaelmiranda/infinity/issues) o que encontrar. O que falta está em
> [Desenvolvimento](docs/development.pt-BR.md#linux).

No Windows, tudo fica na pasta que você escolher, inclusive os dados. Na primeira vez, um assistente curto ajuda com
contas, pastas e tema.

### Compilar

Precisa do [Rust](https://rustup.rs) com as ferramentas de C++ da Microsoft.

```powershell
git clone https://github.com/abimaelmiranda/infinity
cd infinity
cargo run --release
```

Para o contador injetado, o instalador e o resto, veja [Desenvolvimento](docs/development.pt-BR.md).

## Avisos

> [!WARNING]
> **Contador injetado e anti-cheat.** O contador de FPS vem desligado e, ao ligar, usa o modo seguro: uma janela por
> cima, que não toca no jogo. O modo **injetado** é opcional e põe um módulo dentro do jogo. Um anti-cheat pode fechar o
> jogo ou **banir a sua conta** por isso. O Infinity procura os anti-cheats mais conhecidos e pede confirmação se achar
> um, mas não achar não é garantia. Não use em jogos online; é por sua conta e risco.

- **Temperatura do processador.** É opcional, pede administrador uma vez e instala o driver
  [PawnIO](https://pawnio.eu). Alguns anti-cheats já reclamaram dele. Por enquanto, só em processadores Ryzen.
- **Aviso do Windows ao instalar.** Os arquivos ainda não são assinados, então o SmartScreen diz que não conhece quem os
  fez.
- **Jogos, BIOS e firmware não vêm junto.** Emuladores e recompilações usam as suas próprias cópias.
- **Contas.** O login da Steam é por QR code e o da Epic, na página dela. As sessões ficam cifradas no seu PC, com a
  chave no cofre do Windows.
- **Programa de outro projeto.** Para baixar os jogos da Epic sem o launcher dela, o app oferece o
  [Legendary](https://github.com/legendary-gl/legendary), um programa livre de outro projeto. Só baixa se você aceitar.
- **Se algo quebrar.** O app guarda as três últimas falhas no seu PC e não envia nada. Dá para mandá-las por
  Configurações > Sobre > Relatórios de falha.
- **Sem vínculo com as lojas.** O Infinity não é afiliado a nenhuma loja nem aos projetos citados. Nomes, marcas
  e artes dos jogos são dos seus donos.

## Mais

- [Guia](docs/guide.pt-BR.md): como cada parte funciona, os controles e onde ficam os dados.
- [Desenvolvimento](docs/development.pt-BR.md): compilar, montar o instalador, o mapa do código e o estado do Linux.

## Licença

[MIT](LICENSE): use, mude e compartilhe, sem garantias. Os ícones e o módulo do PawnIO têm as próprias licenças, em
[`assets/icons/LICENCAS.md`](assets/icons/LICENCAS.md) e [`assets/pawnio`](assets/pawnio).
