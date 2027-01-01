# Infinity guide

**English** · [Português](guide.pt-BR.md)

What each part does and where to find it. The introduction is in the [README](../README.md).

[Controls](#controls) ·
[First launch](#first-launch) ·
[Installing and updating](#installing-and-updating) ·
[Where games come from](#where-games-come-from) ·
[Store](#store) ·
[Installing games](#installing-games) ·
[Downloads](#downloads) ·
[Covers and info](#covers-and-info) ·
[Saves](#saves) ·
[Achievements](#achievements) ·
[Emulators](#emulators) ·
[Recompilations](#recompilations) ·
[Home button](#home-button) ·
[Performance](#performance) ·
[On-screen keyboard](#on-screen-keyboard) ·
[Web pages](#web-pages) ·
[Turning on and off](#turning-on-and-off) ·
[Settings and themes](#settings-and-themes) ·
[Languages](#languages) ·
[Data](#data) ·
[Crash reports](#crash-reports)

## Controls

| Controller | Keyboard | Action |
| --- | --- | --- |
| A | Enter | Play, install or confirm |
| B | Esc | Back |
| X | O | Game options |
| Y | F | Favorite |
| Start | M | Menu |
| LB / RB | Q / E | Switch tab |
| LT / RT | PgUp / PgDn | Skip 5 games; in the grid, a letter or two rows |
| ↓ | ↓ | See all in a grid |
| | / or Ctrl+F | Search |
| | F11 | Full screen |
| Home | | Game panel, or bring up the library |

DualSense and DualShock 4 do everything an Xbox controller does here, over cable or Bluetooth: Cross is A, Circle is B,
Square is X, Triangle is Y and PS is Home. Infinity only listens to them, through [SDL](https://www.libsdl.org), so the
light, the vibration and the triggers stay with the game. Over Bluetooth, the battery only shows once a game or Steam
turns on the controller's full mode. This support is new and hasn't been tried on a real controller yet.

## First launch

An assistant in six steps, all on the controller: language, folders for emulators and recompilations, accounts, theme,
final details (saves, starting with Windows, translating descriptions) and what to bring in first. You can go through
every step without changing anything, and Start skips it all. Closing halfway brings the assistant back next time. To do
it again, go to Settings > About.

## Installing and updating

There are two files, and neither asks for administrator rights:

- `Infinity-Instalador.exe` shows the license, asks for the folder and installs, with the app's look and on the
  controller too. It suggests an `Infinity` folder on each of the PC's drives, starting with the one with the most
  space, and never uses one that already has other things in it. If Infinity is already installed, it goes
  straight to the update, in the same place, and keeps the data.
- `Infinity-win-Portable.zip` is the same thing without installing: extract it wherever you like.

In both, Settings > About looks for, downloads and applies new versions. When it opens, Infinity only tells you there is
one; you can turn that off right there.

The list of emulators and recompilations updates itself on opening, without a new version of the app: it comes from
[infinity-deps](https://github.com/abimaelmiranda/infinity-deps). Turning off the version check turns this off too. An
item marked **update Infinity** needs a newer version of the app.

## Where games come from

- **Steam**, without logging in: installed games, played games and play time, read from the local client.
- **Steam**, logged in by QR code: the account's whole library. The session renews itself.
- **Epic Games**, without logging in: games installed by the launcher. Logged in, inside the app: the whole library.
- **Outside the stores**: Menu > Add game picks a launch file (`.exe`, `.cmd`, `.bat`, or `.sh` on Linux) or searches folders; you can also drag a supported file onto the
  window. The name is looked up on Steam, SteamGridDB and IGN, so a game that isn't on Steam gets a cover and a
  description too.
  To change a registered manual game, use Options > Customize > Launch options > Change launch file. Its history and name are kept.

### Organizing games

Menu > Search and filter brings together search, collections, genre, platform, installation status and grouping store versions.
Filters can be combined, and the header indicates when they are active. Clear filters and search returns to the full library.
Create or assign collections under Customize > Edit info > Collections. Toggle existing collections or create and edit names separated by commas.
Steam and Epic games with compatible matching identities appear together when grouping is enabled; each store keeps its own
entry, and store tabs continue to show their versions. In Customize > Preferred version, choose which version appears in the
main library. The search panel also shows the number of games and recorded play time.

### Launch options

Under Customize > Launch options, games that open through their own file support a launch file, arguments, working
folder, environment variables (`NAME=value | OTHER=value`), and a helper program before and after the game.
On Windows, `.cmd` and `.bat` open without a terminal window by default. Turn on Show script console if you need to interact with it.
Paths are selected with Infinity's file browser and can be reset. The helper starts separately; the second one starts
when the tracked game ends. Environment variables apply to the processes started by the profile.
On Linux, choose automatic, native or Proton execution and optionally the folder of an installed Proton version.
Games launched through a store client keep the store's launch behavior; `.lnk` and `.url` shortcuts on Windows do not support a custom environment.

More stores are on their way.

## Store

The Store tab searches for a game on Steam and Epic and shows each one's price, with discounts. On the game's page, pick
the store: its page opens inside Infinity, and when you leave, the library syncs to show what was bought. X opens the
same page in the store's program, or in the browser; Settings > Web pages > Buy games changes which comes first. The
page opens already logged in to the account connected in the app. Payment is always with the store: Infinity never reads
cards or passwords. With web pages turned off, only the outside route is left. The Epic search uses its website's
address, which is not a public API and may change.

## Installing games

Confirm on a game that isn't installed and pick the drive. The progress shows up in Infinity itself.

- **Steam**: pick the library (drive) in Infinity. Steam reopens without a window, with `+app_install`, and the progress
  comes from the files it writes while downloading. If it doesn't accept the request, the usual install window opens.
- **Epic Games**: pick the drive and Infinity downloads through [Legendary](https://github.com/legendary-gl/legendary),
  without Epic's launcher. The game goes to `X:\Epic Games` and is also opened, updated and uninstalled from here.
  Closing Infinity interrupts the download; installing again on the same drive picks up where it stopped. The game's
  prerequisites, such as Visual C++, are not installed.

Game options > Uninstall removes the game through Steam, also without a window; a download in progress has Cancel
install. A game installed by the Epic Games Launcher is removed from its own library, which Infinity opens.

Whatever is installed or removed directly in the store shows up here on its own.

### Legendary

Infinity offers to download it in the first launch assistant, in Settings > Accounts and when installing an Epic game.
It comes from the [official page](https://github.com/legendary-gl/legendary/releases), in version 0.21.1, the one we
tested, and only stays on disk if the SHA-256 matches. It goes to the [data folder](#data). It is GPL-3.0 and runs as a
separate program. Without it, Epic games depend on the launcher.

## Downloads

Menu > Downloads brings together store, emulator and recompilation installs and the file queue. The file and torrent engine is
[aria2](https://github.com/aria2/aria2), a separate open-source program. On Windows, choose Download aria2 engine to install it with a pinned
SHA-256 check; the package is about 2.5 MB. On Linux, install `aria2` from the system package manager. Infinity uses a local RPC connection
with a random key and does not expose the control interface to the network.

- Add download accepts an HTTP/HTTPS URL, magnet link or `.torrent` file. In Preferences > Default download folder, choose a fixed destination to skip the folder picker. Use Ask for each download to restore manual selection; Infinity remembers the last folder used.
- Open an item to see progress, torrent connections and speed, pause, resume, retry or open its folder. Remove from list cancels the task
  and removes the record; the files stay on disk.
- The queue continues on the next startup, and incomplete files use aria2's resume control files. Finished item history lives in the data folder.
- Preferences contains the simultaneous download count, global upload and download limits, pause/resume for the file queue and seeding new torrents up to 1:1.
  By default a torrent stops after downloading; it can send pieces while downloading.
- Game installs retain their store-specific controls. aria2's own limits do not throttle Steam or Epic downloads.

HTTP uses up to eight connections per server when range support and file size allow splitting. Resume uses the engine's control file;
if the server refuses to resume, the engine reports it instead of overwriting the file. Added links stay locally in the queue to support retries.
Infinity never opens downloaded files automatically.

## Covers and info

Game options > View details opens a full screen with the whole description, play time, last played, developer, release
date, size on disk, folder and any download in progress. Up and down scroll the description.

Game options > Customize > Change cover, background or logo opens a carousel with what the store, SteamGridDB and IGN
have, or a file from the PC. Genre, year and description come from Steam (in your language) and IGN, on their own or
through Fetch info. SteamGridDB works without a key; with a free one, it uses the official API.

Game options > Customize > Edit info corrects the name, description, genre, developer, publisher and date by hand. What
you correct doesn't change when syncing, and Undo changes fetches the original again.

With the app in Portuguese, descriptions that only exist in English can be translated, from the first launch assistant
or in Settings > Library. The translator (23 MB) works on the PC itself, with no account and without sending anything.
Turning it off brings back the original texts and deletes the translator. The model is the one Firefox uses, by Mozilla,
downloaded from a [copy in our repository](https://github.com/abimaelmiranda/infinity/releases/tag/tradutor-enpt-3.0);
the engine is [fxtranslate](https://crates.io/crates/fxtranslate). Both are under the MPL 2.0 license.

## Saves

When a game from outside Steam closes, Infinity keeps a copy of its save, if it changed. Steam's are left out, because
it usually keeps them in the cloud; emulated ones too, because the save belongs to the emulator. Game options > Saves
shows the copies, makes one on the spot and goes back to any of them, with the game closed. The save that was in place
is kept first, so you can undo it. The ten newest of each game stay, up to about 2 GB. To turn it off: Settings >
Library.

Where each game saves comes from the [Ludusavi](https://github.com/mtkennerly/ludusavi-manifest) list, made from
PCGamingWiki. It is about 2 MB, downloaded with the first copy and then once a month; the search happens on the PC
itself. If a game isn't on it, pick the folder in Saves > Save folder. Saves in the Windows registry are not kept yet.

## Achievements

The details screen shows each game's achievements, with title and description in your language, an icon and how many
players already have them. The list is public on Steam. For its games, what you have unlocked comes from what the client
keeps on the PC, with dates, or from the connected account. For games from elsewhere, say which game it is and mark
achievements by hand: there is no general way to read them from saves, because each game writes its own way. Infinity
never unlocks anything on Steam.

For emulated PlayStation 1 and 2, PSP, GameCube and Wii games, they come from RetroAchievements, in English. Connect in
Settings > Accounts, with your username and the site's Web API Key; the password is never asked for. The emulator is the
one that unlocks them, so log in to the same account in its settings. The game is found by name, and X changes it if
it's the wrong one. Without the account, these games are still marked by hand, like the Game Boy, GBA and DS ones, whose
emulators don't notify the site.

## Emulators

Menu > Emulators installs one emulator per console in one tap, always from the official project and in its own folder,
with saves and settings inside it:

| Console | Emulator | Needs |
| --- | --- | --- |
| PlayStation | DuckStation | BIOS |
| PlayStation 2 | PCSX2 | BIOS |
| PlayStation 3 | RPCS3 | official firmware (`PS3UPDAT.PUP`) |
| PlayStation 4 | shadPS4 | |
| PSP | PPSSPP | |
| Game Boy and GBA | mGBA | |
| Nintendo DS | melonDS | |
| GameCube and Wii | Dolphin | |
| Xbox 360 | Xenia Canary | |

The SHA-256 published by GitHub is checked before installing; Dolphin comes from its own site, which doesn't publish
one. Emulators are kept in `Emuladores`, in the PC's first `Games` or `Jogos` folder, and games in
`Emuladores\Jogos\<console>`, or in other folders you choose. Changing the emulators' folder doesn't move the ones
already installed. BIOS, firmware and games are not downloaded: use your own. Updating keeps saves and settings. PCSX2
comes with the controller already mapped and without its setup wizard.

### Tweaks

PCSX2 and PPSSPP have a **Tweaks** row in the console's menu: resolution, filters, sync, performance and the like,
without opening the emulator's window. The app changes only the requested line in the settings file, so what it doesn't
know stays as it is. The emulator has to be closed, because it rewrites the file on exit.

## Recompilations

Menu > Recompilations lists console games the community has rebuilt as PC programs, with no emulator, grouped
by console. Each one shows what it needs from your copy of the game, which systems it works on and the official page. No
game is distributed.

**Install** downloads the latest version from the official project, checks the SHA-256 published by GitHub and puts the
game in the library. It is kept in `Recomps`, in the PC's first `Games` or `Jogos` folder, or in another one you choose,
and updating keeps what the game wrote there. Most ask for your copy when first opened; some ask for it while
installing, like inFAMOUS 2 and Ratchet & Clank: Tools of Destruction, which are built right there, and God of War III and The Order: 1886, which open already set
up. The first inFAMOUS opens the project's own installer, which downloads Microsoft tools and may ask Windows for
permission; when it finishes, the game joins the library.

**Uninstall**, in the project's menu or in the game's options, asks for confirmation and deletes its folder, with any
saves in it. The game leaves the library. inFAMOUS lives outside that folder, so its files stay on the PC.

**Recompilation options**, in the game's options, changes what matters most in each project without opening the game:
display mode, resolution, frame limit and picture quality. The rest stays as it is. Some projects only create their
settings file on the first run, and the app asks you to open the game first. In God of War III, The Order: 1886 and the
first inFAMOUS, which open straight into the game, **All options** opens the project's own window. GoW Native PC, the
first God of War, can only be adjusted in its own window.

The ratings follow the idea of RPCS3's list. **Playable** requires proof that someone reached the end, which the screen
opens: the project says so, a player reported it or there is a campaign record made on the port itself. **Ingame** is
the rest: it runs, but the ending hasn't been confirmed yet.

## Home button

With a game opened by Infinity, the controller's Home button opens a panel on top of it: resume, volume,
performance counter, library, close, time played, clock, battery and downloads. With no game, it brings the library to
the front. The panel is an ordinary window that injects nothing into the game; in exclusive full screen the game may minimize. The panel opens on
the game's monitor.

Some games read the controller even when they aren't in front, and only stop reacting along with the panel when paused.
That is why games that didn't come from a store, emulated or not, pause by themselves when no anti-cheat is found. Store
games only pause if you ask. The choice is in the panel itself, is per game and isn't suited to online games.

Settings > Controller can take the button away from Steam and the Game Bar, and give it back. No administrator rights
needed.

## Performance

During the game, the Home panel shows the graphics card's temperature, usage, memory and power draw (NVIDIA, through the
driver's NVML), CPU usage and memory, with a graph of the last minute. CPU temperature is optional, as explained below.
Settings > Performance also has a counter in the corner of the screen, which takes no clicks and disappears when another
program comes to the front. The Home panel also turns it on and off without leaving the game. It shows just the FPS or the rows checked there: FPS, average, 1% low, frame time, the
card's usage, temperature, memory, power and fan, CPU usage and temperature, memory and time.

In safe mode, FPS comes from Windows' frame events (ETW), without entering the game. Windows only hands them to the
"Performance Log Users" group; Measure FPS asks to join it, once, and it takes effect after you sign out and back in. To
undo it, in an administrator PowerShell: `Remove-LocalGroupMember -SID S-1-5-32-559 -Member $env:USERNAME`.

### Counter mode

In Settings > Performance > Counter mode, for every game, or in a game's options, just for it:

- **Safe**, the default: a window on top. It never touches the game, but doesn't show in exclusive full screen.
- **Injected**: a module of ours enters the game and draws the counter on every frame. It shows in exclusive full screen
  and measures FPS without Windows' permission. It works with DirectX 11 and 12, and with DirectX 9 in 32-bit games,
  including DirectX 8 ones with a converter to 9. In the others, the counter goes back to safe on its own and tells you.

An anti-cheat may close the game or ban the account because of a module like this. Infinity looks for the best-known
ones in the game's folder and, if it finds one, stays in safe mode until you choose injected for that game and confirm.
Not finding any is no guarantee that there isn't one. The module hides from no one, opens no files or network
connections, and using it is at the risk of whoever turns it on.

### CPU temperature

Windows only allows reading this sensor with a driver and administrator rights. In Settings > Performance > Measure CPU
temperature, Infinity installs [PawnIO](https://pawnio.eu), open and signed, if it isn't on the PC yet, and
`infinity-sensores.exe`, a helper that only reads the temperature. The administrator prompt appears once.

Games opened by Infinity would inherit its rights, which is why it still doesn't run as administrator. The helper lives
in `Program Files\Infinity Sensores`, is opened by a scheduled task when a game starts, closes with it and takes no
orders: it only reports a number. Turning it off there removes the helper and the task. The driver goes separately, in
Remove PawnIO driver, because other programs may use it. For now it works on Ryzen processors. Some anti-cheats have
complained about PawnIO.

## On-screen keyboard

With the controller in use, any text field opens a keyboard on the screen. LB is Shift, which applies to the next
letter, and RB switches to symbols. X deletes, Y types a space, Start finishes and B closes. Each key shows its button.
Touching a key on the real keyboard makes the on-screen one go away.

## Web pages

Menu > Web pages opens Spotify, YouTube, Twitch or an address you type, inside the app. On the controller, the left
stick moves the cursor, the right one scrolls, and the on-screen keyboard opens when you click a field (or press Y).
When you leave, a page that is playing carries on in the background; the others close. The Epic login uses the same
screen.

It uses WebView2, the Edge engine that already comes with Windows. Once closed, a page leaves no process behind. Open, a
site like Spotify uses about 650 MB. It comes turned on; Settings > Web pages turns everything off and deletes logins
and cookies. Downloads and requests for the camera, microphone, location and notifications are refused.

## Turning on and off

In Settings > Sound and screen, "Start with Windows" opens Infinity in full screen as soon as you sign in. It waits for
the network to come up before syncing. The entry points to the executable in use: if it moves to another folder, turn it
on again. Menu > Power suspends (or hibernates, if the PC can't suspend), restarts and shuts down.

## Settings and themes

Menu > Settings: accounts, library, tabs, appearance, controller, performance, web pages, sound and screen, and about.
Library has the order of the games (most recent or A to Z), the hidden ones and what is fetched automatically. The tabs
start as Games, Favorites and Store; Installed, Steam, Epic, My PC and Emulated are optional. Appearance has the theme,
the main color, menus at the side or in the middle of the screen, the position of the row, the size of the covers and
the animations. The footer shows the buttons of the device in use: keyboard, Xbox or PlayStation. Each theme has its own
layout: Ferrugem (a row), Lâmina 05 (tabs as blades), Maré (categories in a cross), Canal 7 (tiles in pages), Reator (a
list and a core) and Aurora (a strip of icons and the game across the whole screen). The Layout option uses the row in
any of them. Each theme's background moves: waves in Maré, rings in Reator, sparks in Ferrugem, light dust in Aurora,
blades in Lâmina 05 and a TV scan in Canal. It stops while a game is open or the app is behind another window, and turns
off in Appearance > Animated background.

The selected item and the background have a gradient, from the main color to a neighboring one worked out from it. That
goes for a color of your own too.

In Maré, covers can be square, upright or wide with the logo, in Settings > Appearance.

In Aurora, and in Maré with square covers, they come from SteamGridDB already drawn in that shape, and are only
downloaded when one of those themes is in use. Without one, the regular cover is cropped. You can change it in Options >
Customize > Change square cover.

## Languages

Portuguese, English and Spanish. The app follows the system's language, and you can set another in Settings > Appearance
> Language. Texts that come from the stores are requested in that language too; those already in the library stay as
they are. Prices follow the system regional country and the amounts each store returns. Offers with different currencies are not compared as equivalent amounts.

## Data

It lives in the `dados` folder, inside Infinity's own, whether installed or portable. Updating and installing over it
leave it alone. A loose executable, like the one from `cargo run`, has no folder of its own and uses
`%APPDATA%\Infinity`; the `INFINITY_HOME` variable changes the folder. On Linux it is the user's data folder.

Uninstalling deletes the whole folder, with the library and the logins. Save copies stay, in `Documents\Infinity\saves`.
Remove the temperature helper first, in Settings > Performance. The login keys are tied to the folder's location: if you
move the portable version, log in to your accounts again.

Save copies are ordinary `.zip` files, in `saves`. Account sessions are encrypted with AES-256-GCM (`sessions\*.enc`)
and the key is kept in the Windows Credential Manager. With buying inside Infinity, the login also works for the store's
page. Epic's is kept in the web pages' profile (`web`), encrypted by WebView2, and the Steam page gets a one-day pass
that never goes to disk. Disconnecting the account deletes both. With buying in the store's program, the Epic login
opens in private mode and only the vault keeps it. Legendary only receives Epic's access token, which lasts a few hours,
in a file deleted right after the login.

The first time the installed app opens, it brings into its folder whatever is in `%APPDATA%\Infinity`, or in
`%APPDATA%\PlayRust`, the old name, with covers, settings and logins.

## Crash reports

If Infinity closes because of an error, it keeps what happened in `falhas`, in the [data folder](#data), and tells you
the next time it opens. The three most recent crashes stay, each with a text and a snapshot of the program (`.dmp`).

Nothing is sent on its own. To send them, Settings > About > Crash reports packs everything into `Infinity-falhas.zip`
and opens the folder. Attach the file to an [issue on GitHub](https://github.com/abimaelmiranda/infinity/issues), keeping
in mind that issues are public.

The file has the version, the error and its path through the program. The contents of memory are left out, because they
could hold a password or a session, and the name of your user folder is replaced with `~`. The error text may mention a
file or a game; read it before sending. Some crashes in which Windows ends the program at once leave no record.

In Settings > Tabs, enable individual console tabs (PS2, PS4, etc.) or the Recompiled games tab. They are off by default.
