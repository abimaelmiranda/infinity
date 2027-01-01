<div align="center">

**English** · [Português](README.pt-BR.md)

<img src="docs/images/icon.png" width="88" alt="">

# Infinity

**All your games in one place, with a console feel.**

Your stores, standalone games, emulators and recompilations, from the couch and on a controller.<br>
Free, open source and meant to be cross-platform. For now, only tested on Windows.

[Screens](#screens) · [Themes](#themes) · [Install](#install) · [Warnings](#warnings) · [Full guide](docs/guide.md)

</div>

![Infinity's home screen, with the row of games and the selected game's art in the background](docs/images/en/home.webp)

## What it does

- **Brings your stores together.** Steam and Epic Games are already supported, with more to come. It also takes any other
  game on your PC. Covers, logos and descriptions arrive on their own.
- **Installs without opening the store.** Pick a drive and follow the download right there.
- **Manages downloads.** HTTP files and torrents, with a persistent queue, pause and resume, alongside game installs.
- **Compares prices.** Searches every supported store at once; the page of the one you pick opens inside the app.
- **Installs emulators in one tap.** Nine of them, from PlayStation to Xbox 360, always from the official project.
- **Finds recompilations.** Console games rebuilt by the community as PC programs, with a compatibility
  rating for each.
- **Looks after your saves.** Keeps copies for games without the store's cloud saves, and goes back to any of them.
- **Shows achievements.** For PC games and, on emulated ones, from RetroAchievements.
- **Stays with you in game.** The Home button opens a panel on top, with volume, battery and performance; the FPS counter
  is optional.
- **Works entirely on a controller.** With an on-screen keyboard, sounds, full screen when the PC starts, and even
  Spotify and YouTube.

In English, Portuguese and Spanish.

## Screens

| | |
| --- | --- |
| ![Covers in a grid](docs/images/en/library.webp)<br>**Library** as a grid | ![Cyberpunk 2077 page, with play time and description](docs/images/en/details.webp)<br>**Details** for each game |
| ![Search for Hades with each store's price](docs/images/en/store.webp)<br>**Store** with prices side by side | ![List of achievements with the percentage of players](docs/images/en/achievements.webp)<br>**Achievements** |
| ![List of consoles and their emulators](docs/images/en/emulators.webp)<br>**Emulators** | ![List of recompilations and the state of each one](docs/images/en/recompilations.webp)<br>**Recompilations** |
| ![Carousel of covers to choose from](docs/images/en/covers.webp)<br>**Change the cover**, background and logo | ![Performance settings](docs/images/en/performance.webp)<br>**Performance** and counter |

## Themes

Six of them, and each one changes the whole layout, not just the colors. The main color can come from the theme, from the
game's cover or from you, and the background moves.

| | |
| --- | --- |
| ![Ferrugem theme](docs/images/en/theme-ferrugem.webp)<br>**Ferrugem** (Rust): a row of covers | ![Lâmina 05 theme](docs/images/en/theme-lamina.webp)<br>**Lâmina 05** (Blade 05): tabs as blades |
| ![Maré theme](docs/images/en/theme-mare.webp)<br>**Maré** (Tide): categories in a cross | ![Canal 7 theme](docs/images/en/theme-canal.webp)<br>**Canal 7** (Channel 7): tiles in pages |
| ![Reator theme](docs/images/en/theme-reator.webp)<br>**Reator** (Reactor): a list and a core | ![Aurora theme](docs/images/en/theme-aurora.webp)<br>**Aurora**: the game across the whole screen |

## Install

Download Infinity from [Releases](https://github.com/abimaelmiranda/infinity/releases):

- **Windows**: `Infinity-Instalador.exe` asks for a folder and installs, without administrator rights.
- **Windows, without installing**: `Infinity-win-Portable.zip` runs from wherever you extract it.
- **Linux, experimental**: the `.AppImage`. Make it executable and open it.

> [!NOTE]
> The goal is for Infinity to be cross-platform, but so far we have only tested it on Windows. The Linux version is built
> with every release and nobody has played on it yet: expect things to fail, and
> [tell us](https://github.com/abimaelmiranda/infinity/issues) what you find. What is missing is in
> [Development](docs/development.md#linux).

On Windows, everything stays in the folder you choose, including your data. On first launch, a short assistant helps with
accounts, folders and the theme.

### Build from source

You need [Rust](https://rustup.rs) with Microsoft's C++ tools.

```powershell
git clone https://github.com/abimaelmiranda/infinity
cd infinity
cargo run --release
```

For the injected counter, the installer and everything else, see [Development](docs/development.md).

## Warnings

> [!WARNING]
> **Injected counter and anti-cheat.** The FPS counter is off by default and, once on, uses the safe mode: a window on
> top that never touches the game. The **injected** mode is optional and puts a module inside the game. An anti-cheat may
> close the game or **ban your account** because of it. Infinity looks for the best-known anti-cheats and asks for
> confirmation if it finds one, but not finding any is no guarantee. Don't use it in online games; it is at your own risk.

- **CPU temperature.** Optional; it asks for administrator rights once and installs the [PawnIO](https://pawnio.eu)
  driver. Some anti-cheats have complained about it. For now, Ryzen processors only.
- **Windows warning when installing.** The files are not signed yet, so SmartScreen says it doesn't know who made them.
- **Games, BIOS and firmware are not included.** Emulators and recompilations use your own copies.
- **Accounts.** Steam login is by QR code, and Epic's happens on its own page. Sessions are kept encrypted on your PC,
  with the key in the Windows vault.
- **A program from another project.** To download Epic games without its launcher, the app offers
  [Legendary](https://github.com/legendary-gl/legendary), which is free software. It is only downloaded if you accept.
- **If something breaks.** The app keeps the last three crashes on your PC and sends nothing. You can share them from
  Settings > About > Crash reports.
- **No ties to the stores.** Infinity is not affiliated with any store or with the projects mentioned. Game names,
  trademarks and art belong to their owners.

## More

- [Guide](docs/guide.md): how each part works, the controls and where your data lives.
- [Development](docs/development.md): building, making the installer, the code map and the state of Linux.

## License

[MIT](LICENSE): use it, change it and share it, with no warranty. The icons and the PawnIO module have their own licenses,
in [`assets/icons/LICENCAS.md`](assets/icons/LICENCAS.md) and [`assets/pawnio`](assets/pawnio).
