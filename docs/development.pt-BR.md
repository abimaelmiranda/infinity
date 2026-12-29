# Desenvolvimento

[English](development.md) · **Português**

Como compilar, publicar e estender o Infinity. O que ele faz está no [README](../README.pt-BR.md) e no [guia](guide.pt-BR.md).

## Compilar

Precisa do [Rust](https://rustup.rs) com as ferramentas de C++ da Microsoft e do [CMake](https://cmake.org), que compila
a leitura de controles da SDL para dentro do app.

```powershell
cargo run --release              # tela cheia
cargo run --release -- --janela  # em janela
```

O modo injetado do contador usa dois módulos ao lado do `infinity.exe`, um para jogos de 64 bits e outro para os de 32.
Sem eles, a opção não aparece ou não vale para aquele jogo; o resto do app funciona igual. Para compilar os dois:

```powershell
rustup target add i686-pc-windows-msvc   # uma vez
.\tools\modulo.ps1 -Final
```

O `legendary.exe`, que o app baixa sozinho, também pode ficar em `vendor`, ao lado do código. A versão e o SHA-256 dele
estão em `src/epic/legendary/fetch.rs`.

## Montar o instalador

Para montar os arquivos, com o `vpk` instalado e os módulos do contador compilando (acima):

```powershell
dotnet tool install --global vpk --version 1.2.161   # uma vez
.\tools\instalador.ps1 -Repositorio https://github.com/abimaelmiranda/infinity
```

O endereço é de onde o app instalado busca versões novas; sem ele, a opção não aparece. Os arquivos saem em
`target\instalador`. Não são assinados, então o Windows avisa que não conhece quem os fez. No Linux,
`tools/instalador.sh` monta o AppImage, com o mesmo `vpk`.

## Publicar uma versão

Quem monta é o GitHub Actions (`.github/workflows/release.yml`). Cada envio para a `main` compila para Windows e Linux;
uma etiqueta também publica o release:

1. Mude `version` no `Cargo.toml`. Um final como em `1.0.0-beta.1` marca uma versão de teste, publicada como
   *pre-release*: só quem já usa uma versão de teste a recebe.
2. Escreva as notas em `docs/releases/<versão>.md`.
3. Faça o commit e envie a etiqueta: `git tag v1.0.0-beta.1` e `git push origin v1.0.0-beta.1`.

## Abrir um relatório de falha

Cada release tem os símbolos em `Infinity-simbolos-win.zip`; os de uma compilação local ficam em
`target\simbolos\<versão>`. Só com eles o `.dmp` que alguém mandar mostra os nomes e as linhas. Abra o `.dmp` no Visual
Studio ou no WinDbg, com essa pasta nos caminhos de símbolos e de binários.

## Mapa do código

As regras de organização e o vocabulário para quem vem de C# ou Java estão em [AGENTS.md](../AGENTS.md).

- `src/*.rs`, `src/steam`, `src/epic`: núcleo, sem interface.
- `src/store.rs`: o `trait Store`, que cada loja implementa em seu `client.rs`. Para somar uma loja, crie o módulo dela,
  um item em `Source` e uma linha em `Stores::open`; a conta e a aba são ligadas em `accounts.rs` e `tab.rs`.
- `src/settings.rs` e `tab.rs`: preferências e abas.
- `src/shop`: busca nas lojas. Cada uma implementa o `trait Shop`; `matching.rs` junta o mesmo jogo de lojas diferentes.
- `src/install.rs` e `src/update.rs`: onde o app instalado mora, o que ele faz ao ser instalado e removido, e as versões
  novas. `src/ui/update.rs` mostra. O `main` começa por `install::answer_installer`.
- `src/installer`: o instalador, que é o próprio app com o pacote do Velopack no fim do executável. `folder.rs` decide
  onde pode instalar. `src/ui/installer` é a tela, à parte do `Launcher`.
- `src/web`: páginas da web, e o controle como mouse e teclado nelas. `src/ui/web` abre, mostra e fecha.
- `src/ui/mod.rs`: o estado. `messages.rs` recebe o que as threads mandam; `browse.rs`, `input.rs`, `typing.rs`,
  `playing.rs` e `shop.rs` mudam o estado. `keyboard.rs` são as teclas do teclado virtual.
- `src/ui/transfers.rs`, `job.rs`, `motion.rs` e `panels/stack.rs`: downloads, buscas em segundo plano, animações e
  painéis abertos, cada um com seu estado.
- `src/system`: tudo que o app pede ao sistema operacional: cofre, janelas, processos, controle, volume, FPS, energia,
  início automático, motor das páginas da web, jogos de Windows em outro sistema. Cada arquivo é um contrato, e as
  pastas `windows` e `linux` o cumprem.
- `src/gamepad`: transforma os controles em navegação. No Windows, a gilrs lê os de Xbox e a SDL, os de PlayStation, em
  `src/system/windows/playstation`; `navigator.rs` junta os dois e ignora o mesmo toque visto duas vezes.
- `src/system/heat.rs` e `src/bin/infinity-sensores.rs`: a temperatura do processador e o ajudante que a lê. O módulo
  que ele carrega no driver está em `assets/pawnio`.
- `src/home.rs`: quem responde ao botão Home. `src/ui/overlay` é o painel que ele abre.
- `src/achievements.rs`: o que as conquistas têm em comum. `src/steam/achievements.rs` e `src/retro.rs` buscam a lista e
  o progresso na Steam e no RetroAchievements.
- `src/language`: o idioma da interface, as macros `t!` e `later!` e o teste das traduções.
- `src/translate`: baixa o tradutor, reconhece o inglês e traduz as descrições. `src/ui/translation.rs` cuida da fila.
- `overlay`: o módulo que entra no jogo, um projeto à parte. `hook.rs` acha o quadro, `stage.rs` decide quem desenha e
  até quando, `d3d11.rs` e `d3d12.rs` desenham, e `d3d9` faz tudo isso para o DirectX 9. `protocol.rs` é a memória
  dividida com o app, que está em `src/system/overlay.rs`. `src/ui/injection.rs` decide quando entrar e quando desistir.
  Mexeu nele? `tools/modulo.ps1` e `cargo test --lib desenha_em -- --include-ignored`, antes com `QUADROS="12
  simulada"`: assim um erro vira mensagem do validador, e não uma placa de vídeo travada.
- `src/crash`: percebe que o app vai fechar por erro (`watch.rs`) e guarda o relatório (`reports.rs`). O retrato do app
  vem de `src/system/crash.rs`, e `src/ui/reports.rs` entrega os arquivos.
- `src/anticheat.rs`: reconhece um anti-cheat pelos arquivos do jogo.
- `src/saves`: a lista de onde os jogos salvam (`list.rs`), a procura no disco (`locate.rs`) e as cópias (`archive.rs`).
  `src/ui/panels/saves.rs` mostra e restaura.
- `src/emulators`: catálogo, instalação, jogos e ajustes dos emuladores.
- `src/tuning`: muda ajustes no arquivo de configuração de outro programa (INI, TOML ou JSON); para emuladores e
  recompilações.
- `src/recomps`: o catálogo de recompilações, que o `build.rs` monta com os arquivos de `assets/recomps`. `recipe.rs`
  são os passos que uma receita pode ter, e `install.rs` os executa.
- `src/package`: baixar, conferir e abrir um pacote do GitHub, para emuladores e recompilações.
- `src/ui/monitor.rs`: junta as medições do PC e os quadros durante o jogo.
- `src/ui/panels`: o que cada painel oferece e faz (configurações, instalar, contas, arquivos, artes, informações).
- `src/ui/panels/setup.rs` e `src/ui/view/setup.rs`: o assistente do primeiro início, com os passos em `Step`.
- `src/ui/view`: só desenho. `layouts` tem um arquivo por layout de tema, e `launch.rs` é a transição ao abrir um jogo.
- `src/ui/theme.rs`, `decor.rs` e `images.rs`: temas, fundos animados e cache de imagens.
- `src/ui/icons.rs` e `assets/icons`: ícones, embutidos no executável; a origem de cada um está em `LICENCAS.md`.

## Ferramentas e variáveis

- `cargo fmt` e `cargo clippy --all-targets` antes de cada commit; o estilo está em `rustfmt.toml`.
- `cargo run --example downloads`: mostra o progresso que a Steam está gravando.
- `cargo run --example scan`: mostra no terminal o que a sincronização encontra.
- `cargo run --example controle`: mostra o que chega do controle.
- `INFINITY_STEAM`: usa outra pasta como se fosse a da Steam, para testar sem mexer na de verdade.
- `INFINITY_LEGENDARY`: usa outro executável no lugar do Legendary.
- `INFINITY_UPDATES`: pasta ou endereço de onde o app instalado busca versões novas, no lugar do repositório.
- `INFINITY_QUIET`: abre a janela atrás das outras, sem tomar o foco. A captura abaixo já liga.
- `tools/captura.ps1`: abre em janela, manda teclas e salva capturas.

## Traduções

O português está no código, dentro de `t!("…")`, e serve de chave. As traduções ficam em `assets/languages`, um arquivo
por língua. `cargo test traducoes_estao_completas` diz o que falta e o que sobra.

## Somar um tema

Acrescente um item em `THEMES`, em `src/ui/theme.rs`. A segunda cor do degradê é calculada a partir da principal, em
`companion`.

## Somar uma recompilação

Cada jogo é um arquivo em `assets/recomps`, e o nome do arquivo é o identificador dele. A compilação junta e comprime
todos em um só, de uns 3 KB, dentro do executável. Copie um dos arquivos e troque os dados, sem mexer no código. Sem
`proof`, ele aparece como "Entra no jogo". Atualize `checked` com o dia em que conferiu.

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
| `settings` | escreve os valores de `set` no `file` .json de ajustes do projeto, sem tocar nos outros |
| `run` | roda um programa ou script `.ps1` que veio no pacote e espera; o que ele escreve fica em `instalacao.log` |

`file` são as extensões do arquivo que a pessoa escolhe, e `{jogo}` é o caminho dele. `program` e `args` abrem o jogo.
Os caminhos partem da pasta do jogo e não saem dela. O trabalho mostrado na tela ("um toque", "pede a sua cópia do
jogo", "abre o instalador do projeto") vem dos passos. `shares` aponta outro jogo que já vem no mesmo programa.

`folder` aceita uma pasta como cópia do jogo e lista os arquivos que ela precisa ter; uma lista vazia aceita qualquer
uma. Quando `run` tem `problems`, o programa deve contar o que faz em linhas de JSON: `fraction`, de 0 a 1, move a
barra, e cada `error` mostra o texto escrito ali. `again` são os argumentos de uma atualização, quando o projeto guarda
a cópia e não precisa que ela seja escolhida de novo.

`launcher` é o programa, na mesma pasta, que abre a janela de opções do projeto.

`tuning` são os ajustes rápidos. `file` parte da pasta do jogo ou, com `base`, de `roaming` (`%APPDATA%`) ou `local`
(`%LOCALAPPDATA%`). `format` é `ini` (também para TOML), `compact` (`chave=valor`), `words` (`chave valor`) ou `json`, em
que `section` é o caminho até o objeto. `needs_file` espera o projeto criar o arquivo. Cada opção lista os valores do
arquivo e como aparecem na tela, que precisam de tradução. Confira os nomes e o padrão no código do projeto.

Para conferir se uma receita ainda acha o pacote. Com `todos`, confere o catálogo inteiro e gasta boa parte das 60
consultas por hora que o GitHub aceita, as mesmas que o Infinity aberto usa:

```powershell
$env:INFINITY_RECOMPS = "mario-64"
cargo test --lib as_receitas_acham_o_pacote -- --ignored --nocapture
```

E para instalar uma de verdade em uma pasta de teste:

```powershell
$env:INFINITY_RECOMPS = "mario-64"; $env:INFINITY_RECOMPS_DIR = "C:\temp\Recomps"
cargo test --lib instala_de_verdade -- --ignored --nocapture
```

## Ajustes dos emuladores

Os emuladores não contam quais opções têm, então a lista é nossa e fica em `assets/emulators/ajustes`, com a versão em
que foi conferida. Este teste compara a lista com o código da versão mais nova de cada projeto e diz o que sumiu:

```powershell
cargo test --lib lista_bate_com_a_versao_nova -- --ignored --nocapture
```

## Linux

A cada envio, o GitHub Actions monta o AppImage, abre-o em uma tela virtual e roda os testes no Ubuntu, mas **ninguém
jogou nele ainda**. O que é do sistema está em `src/system/linux`, com os mesmos arquivos de `src/system/windows`; um
teste garante que ninguém fora dali fale com um sistema direto.

- **Testado só pelo Actions**: a abertura, a primeira tela e o cofre (Secret Service).
- **Escrito, falta testar**: Steam do sistema ou em Flatpak, jogos da Epic pelo Legendary, controle e botão Home, volume
  (PipeWire), discos, energia, início automático, uso e temperatura do PC.
- **Jogos de Windows**: abrem com o Proton pelo [UMU](https://github.com/Open-Wine-Components/umu-launcher), cada um com
  o próprio prefixo. O app usa o GE-Proton mais novo que achar na Steam; sem nenhum, o UMU baixa o dele.
- **Falta fazer**: achar a janela do jogo (e, com ela, o painel do Home), páginas da web, FPS e emuladores.

Para usar, o sistema precisa ter `umu-run`, `legendary`, `secret-tool`, `wpctl`, `pw-play` e `xdg-utils`.
