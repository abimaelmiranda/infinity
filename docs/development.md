# Development

**English** · [Português](development.pt-BR.md)

How to build, publish and extend Infinity. What it does is in the [README](../README.md) and in the [guide](guide.md).

## Building

You need [Rust](https://rustup.rs) with Microsoft's C++ tools and [CMake](https://cmake.org), which builds SDL's
controller reading into the app.

```powershell
cargo run --release              # full screen
cargo run --release -- --janela  # in a window
```

The counter's injected mode uses two modules next to `infinity.exe`, one for 64-bit games and one for 32-bit ones.
Without them, the option doesn't show up or doesn't apply to that game; the rest of the app works the same. To build
both:

```powershell
rustup target add i686-pc-windows-msvc   # once
.\tools\modulo.ps1 -Final
```

`legendary.exe`, which the app downloads by itself, can also live in `vendor`, next to the code. Its version and SHA-256
are in `src/epic/legendary/fetch.rs`.

## Making the installer

To make the files, with `vpk` installed and the counter modules building (above):

```powershell
dotnet tool install --global vpk --version 1.2.161   # once
.\tools\instalador.ps1 -Repositorio https://github.com/abimaelmiranda/infinity
```

The address is where the installed app looks for new versions; without it, the option doesn't show up. The files come out
in `target\instalador`. They are not signed, so Windows warns that it doesn't know who made them. On Linux,
`tools/instalador.sh` makes the AppImage, with the same `vpk`.

## Publishing a version

GitHub Actions does the building (`.github/workflows/release.yml`). Every push to `main` builds for Windows and Linux; a
tag also publishes the release:

1. Change `version` in `Cargo.toml`. An ending like the one in `1.0.0-beta.1` marks a test version, published as a
   *pre-release*: only those already on a test version receive it.
2. Write the notes in `docs/releases/<version>.md`.
3. Commit, and push the tag: `git tag v1.0.0-beta.1` and `git push origin v1.0.0-beta.1`.

## Opening a crash report

Each release has its symbols in `Infinity-simbolos-win.zip`; the ones for a local build are in
`target\simbolos\<version>`. Only with them does a `.dmp` someone sends show names and lines. Open the `.dmp` in Visual
Studio or WinDbg, with that folder in the symbol and binary paths.

## Code map

The organization rules, and the vocabulary for those coming from C# or Java, are in [AGENTS.md](../AGENTS.md), in
Portuguese, like the comments in the code.

- `src/*.rs`, `src/steam`, `src/epic`: the core, with no interface.
- `src/store.rs`: the `Store` trait, which each store implements in its `client.rs`. To add a store, create its module,
  an item in `Source` and a line in `Stores::open`; the account and the tab are wired in `accounts.rs` and `tab.rs`.
- `src/settings.rs` and `tab.rs`: preferences and tabs.
- `src/shop`: searching the stores. Each one implements the `Shop` trait; `matching.rs` joins the same game from
  different stores.
- `src/install.rs` and `src/update.rs`: where the installed app lives, what it does when installed and removed, and new
  versions. `src/ui/update.rs` shows them. `main` starts with `install::answer_installer`.
- `src/installer`: the installer, which is the app itself with the Velopack package at the end of the executable.
  `folder.rs` decides where it can install. `src/ui/installer` is the screen, separate from `Launcher`.
- `src/web`: web pages, and the controller as mouse and keyboard in them. `src/ui/web` opens, shows and closes them.
- `src/ui/mod.rs`: the state. `messages.rs` receives what the threads send; `browse.rs`, `input.rs`, `typing.rs`,
  `playing.rs` and `shop.rs` change the state. `keyboard.rs` holds the on-screen keyboard's keys.
- `src/ui/transfers.rs`, `job.rs`, `motion.rs` and `panels/stack.rs`: downloads, background searches, animations and
  open panels, each with its own state.
- `src/system`: everything the app asks of the operating system: vault, windows, processes, controller, volume, FPS,
  power, starting with the PC, the web page engine, Windows games on another system. Each file is a contract, and the
  `windows` and `linux` folders fulfill it.
- `src/gamepad`: turns the controllers into navigation. On Windows, gilrs reads the Xbox ones and SDL the PlayStation
  ones, in `src/system/windows/playstation`; `navigator.rs` joins the two and ignores the same press seen twice.
- `src/system/heat.rs` and `src/bin/infinity-sensores.rs`: the CPU temperature and the helper that reads it. The module
  it loads into the driver is in `assets/pawnio`.
- `src/home.rs`: who answers the Home button. `src/ui/overlay` is the panel it opens.
- `src/achievements.rs`: what achievements have in common. `src/steam/achievements.rs` and `src/retro.rs` fetch the list
  and the progress from Steam and RetroAchievements.
- `src/language`: the interface language, the `t!` and `later!` macros and the translation test.
- `src/translate`: downloads the translator, recognizes English and translates descriptions. `src/ui/translation.rs`
  takes care of the queue.
- `overlay`: the module that goes into the game, a project of its own. `hook.rs` finds the frame, `stage.rs` decides who
  draws and for how long, `d3d11.rs` and `d3d12.rs` draw, and `d3d9` does all of that for DirectX 9. `protocol.rs` is
  the memory shared with the app, which is in `src/system/overlay.rs`. `src/ui/injection.rs` decides when to go in and
  when to give up. Changed it? Run `tools/modulo.ps1` and `cargo test --lib desenha_em -- --include-ignored`, first with
  `QUADROS="12 simulada"`: that way a mistake becomes a message from the validator instead of a hung graphics card.
- `src/crash`: notices that the app is about to close because of an error (`watch.rs`) and keeps the report
  (`reports.rs`). The snapshot comes from `src/system/crash.rs`, and `src/ui/reports.rs` hands over the files.
- `src/anticheat.rs`: recognizes an anti-cheat by the game's files.
- `src/saves`: the list of where games save (`list.rs`), the search on disk (`locate.rs`) and the copies (`archive.rs`).
  `src/ui/panels/saves.rs` shows and restores them.
- `src/emulators`: the emulators' catalog, installation, games and tweaks.
- `src/tuning`: changes settings in another program's configuration file (INI, TOML or JSON), for emulators and
  recompilations.
- `src/recomps`: the recompilation catalog, which `build.rs` puts together from the files in `assets/recomps`.
  `recipe.rs` has the steps a recipe can take, and `install.rs` runs them.
- `src/package`: downloading, checking and opening a GitHub package, for emulators and recompilations.
- `src/ui/monitor.rs`: brings together the PC's readings and the frames during the game.
- `src/ui/panels`: what each panel offers and does (settings, installing, accounts, files, art, info).
- `src/ui/panels/setup.rs` and `src/ui/view/setup.rs`: the first launch assistant, with its steps in `Step`.
- `src/ui/view`: drawing only. `layouts` has one file per theme layout, and `launch.rs` is the transition when a game
  opens.
- `src/ui/theme.rs`, `decor.rs` and `images.rs`: themes, animated backgrounds and the image cache.
- `src/ui/icons.rs` and `assets/icons`: icons, embedded in the executable; where each one comes from is in
  `LICENCAS.md`.

## Tools and variables

- `cargo fmt` and `cargo clippy --all-targets` before every commit; the style is in `rustfmt.toml`.
- `cargo run --example downloads`: shows the progress Steam is recording.
- `cargo run --example scan`: shows in the terminal what syncing finds.
- `cargo run --example controle`: shows what comes from the controller.
- `INFINITY_STEAM`: uses another folder as if it were Steam's, to test without touching the real one.
- `INFINITY_LEGENDARY`: uses another executable in place of Legendary.
- `INFINITY_UPDATES`: the folder or address where the installed app looks for new versions, instead of the repository.
- `INFINITY_QUIET`: opens the window behind the others, without taking focus. The capture tool below already sets it.
- `tools/captura.ps1`: opens in a window, sends keys and saves screenshots.

## Translations

Portuguese is in the code, inside `t!("…")`, and serves as the key. Translations are in `assets/languages`, one file per
language. `cargo test traducoes_estao_completas` says what is missing and what is left over.

## Adding a theme

Add an item to `THEMES`, in `src/ui/theme.rs`. The gradient's second color is worked out from the main one, in
`companion`.

## Adding a recompilation

Each game is a file in `assets/recomps`, and the file name is its identifier. The build joins and compresses them all
into one, of about 3 KB, inside the executable. Copy one of the files and change the data, without touching the code.
Without `proof`, it shows up as "Ingame". Update `checked` with the day you checked it.

`install` is the recipe. Without it, only the project's page is offered:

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

| Step | What it does |
| --- | --- |
| `download` | downloads the .zip from the latest version with `package` in its name, checks it and opens it in the game's folder; `sha256` is for old versions, for which GitHub doesn't give one, and `beta` accepts test versions |
| `setup` | downloads the project's .exe installer, opens it and waits for the person to finish; `into` is the folder it suggests, relative to the user folder |
| `copy` | copies the file the person chose to `to` |
| `settings` | writes the values in `set` to the project's .json `file`, leaving the others alone |
| `run` | runs a program or `.ps1` script that came in the package and waits; what it writes goes to `instalacao.log` |

`file` lists the extensions of the file the person chooses, and `{jogo}` is its path. `program` and `args` open the
game. Paths start from the game's folder and never leave it. The effort shown on screen ("one tap", "asks for your
copy of the game", "opens the project installer") comes from the steps. `shares` points to another game that already comes in the
same program.

`folder` accepts a folder as the copy of the game and lists the files it must have; an empty list accepts any. When
`run` has `problems`, the program is expected to report in lines of JSON: `fraction`, from 0 to 1, moves the bar, and
each `error` shows the text written there. `again` has the arguments for an update, when the project keeps the copy and
doesn't need it chosen again.

`launcher` is the program, in the same folder, that opens the project's options window.

`tuning` has the quick settings. `file` starts from the game's folder or, with `base`, from `roaming` (`%APPDATA%`) or
`local` (`%LOCALAPPDATA%`). `format` is `ini` (also for TOML), `compact` (`key=value`), `words` (`key value`) or `json`,
where `section` is the path to the object. `needs_file` waits for the project to create the file. Each option lists the
values in the file and how they appear on screen, which need translations. Check the names and the default in the
project's code.

To check that a recipe still finds its package. With `todos`, it checks the whole catalogue and uses up much of the 60
requests per hour GitHub accepts, the same ones a running Infinity uses:

```powershell
$env:INFINITY_RECOMPS = "mario-64"
cargo test --lib as_receitas_acham_o_pacote -- --ignored --nocapture
```

And to install a real one into a test folder:

```powershell
$env:INFINITY_RECOMPS = "mario-64"; $env:INFINITY_RECOMPS_DIR = "C:\temp\Recomps"
cargo test --lib instala_de_verdade -- --ignored --nocapture
```

## Emulator tweaks

Emulators don't say which options they have, so the list is ours and lives in `assets/emulators/ajustes`, with the
version it was checked against. This test compares the list with the code of each project's newest version and says what
is gone:

```powershell
cargo test --lib lista_bate_com_a_versao_nova -- --ignored --nocapture
```

## Linux

On every push, GitHub Actions builds the AppImage, opens it on a virtual screen and runs the tests on Ubuntu, but
**nobody has played on it yet**. What belongs to the system is in `src/system/linux`, with the same files as
`src/system/windows`; a test makes sure nothing outside it talks to a system directly.

- **Tested only by Actions**: opening, the first screen and the vault (Secret Service).
- **Written, not tested**: Steam from the system or Flatpak, Epic games through Legendary, controller and Home button,
  volume (PipeWire), drives, power, starting with the PC, PC usage and temperature.
- **Windows games**: they open with Proton through [UMU](https://github.com/Open-Wine-Components/umu-launcher), each
  with its own prefix. The app uses the newest GE-Proton it finds in Steam; with none, UMU downloads its own.
- **Still to do**: finding the game's window (and, with it, the Home panel), web pages, FPS and emulators.

To use it, the system needs `umu-run`, `legendary`, `secret-tool`, `wpctl`, `pw-play` and `xdg-utils`.
