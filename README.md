# Tara

*Glass widgets and an app drawer for your Windows desktop.*

Tara puts a few glass widgets on top of the desktop you already have, wallpaper (still or
live) included. Press **Alt + Space** from anywhere and the app drawer opens like a terminal
prompt. Start typing, press **Enter**.

Built in Rust with [Slint](https://slint.dev): one small native program, no browser engine.

## The widgets

- **Clock** in three styles: Neon, Terminal or Clean. 12 or 24 hour, seconds optional.
- **Calendar** with today marked and month arrows. Click the month name to jump back.
- **Favorites**: right-click any app and add it.
- **Most used**: your top 3 to 8 apps, counted from Windows' own records plus launches from Tara.
- **App folders** (off by default): up to six glass squares of four apps each,
  for Suggestions, Favorites or any of your groups. Click an app to open it; the small icons in the
  last spot open the whole group in the drawer. All folders move as one widget.
- **Screen time** (off by default): today's total, the last seven days and your top three apps.
  Tara counts only while this widget is on, and not while the PC is locked or you step away. It
  keeps 60 days in `%APPDATA%\Tara\screentime.json`, which never leaves the PC. Settings has a
  button to clear it.
- **Sticky note** (off by default): type into it, it saves itself.
- **Claude Code usage** (off by default): each account's 5 hour and weekly limits, as
  [csage](https://github.com/MithunSidhaarth/csage) last saved them on this PC. Tara reads that
  one file. It never runs csage, never switches accounts and never shows an email address.
- **Now playing** (off by default): the track Windows says is playing, and on the large size the
  previous, play and next buttons. Titles are only shown on the card, not saved. While the card is
  off, nothing is read.
- **Day arc** (off by default): sunrise, sunset and where the sun is now. Pick your city from the
  list in Settings. The times are worked out on your PC, without looking up your location.
- **Prompt bar**: click it for the app drawer.

Drag a widget by any empty part to move it. Drag its bottom-right corner to resize it:
bigger cards show more. Widgets make room for each other, and they remember where you left them.

## The app drawer

- Opens with a drop of liquid in your accent color that splats into the drawer and drains off it.
  Set motion to Off to skip it.
- Every app the Start menu knows about, with its real icon, sorted into groups.
- Search by name, by initials (`vsc`), or by what you want to do (`edit a photo`).
- Right-click an app to open it, favorite it, hide it or move it to another group.
- **Customize** lets you create, rename, reorder and delete groups.

## Make it yours

Open the drawer and pick **Settings**:

- ten looks: Ember (the default, red on black), Dawn, Terminal, Midnight, Paper, Forest, Harbor,
  Sunset, Graphite and High contrast
- accent color (presets, or any hue)
- glass opacity, corner roundness, glow
- icon style: Glass, Neon or Bare
- which widgets are on, and a lock for positions and sizes
- clock style, 12/24 hour, seconds
- favorites per row, apps in most used, drawer icon size
- the name in the prompt (`kc@os ~ %`)
- motion: Fluid, Calm or Off

Everything is saved to `%APPDATA%\Tara\config.json`. Coming from Tara 0.1, your favorites, hidden
apps, groups and look carry over, and the old file stays beside it as `config.before-0.2.json`.
A file Tara can't read is kept as `config.bad.json`. Set `TARA_CONFIG_DIR` to use another folder,
for example to try a build without touching your own settings.

## Keys

| Key | Does |
| --- | --- |
| Alt + Space | Open or close the drawer (Alt + Shift + Space if another app owns Alt + Space) |
| Type | Search |
| Arrows | Choose an app |
| Enter | Open it |
| Esc | Close the menu, then the drawer |

## Install

Get `TaraSetup.exe` from the [releases page](https://github.com/MithunSidhaarth/tara/releases) and
run it. No admin rights needed. It isn't signed yet, so Windows may warn you: check the file
against `SHA256SUMS.txt`, then choose More info > Run anyway.

Tara starts with Windows only if you tick that in the installer or switch it on in Settings.
Uninstall it from Windows Settings > Apps. Your settings stay, and the uninstaller asks whether to
delete your screen time.

## Build and run

1. Install Rust from <https://rustup.rs> (default MSVC toolchain).
2. In this folder run `cargo run --release`. The program ends up at `target\release\tara.exe`.

**Without installing Rust:** push to GitHub. The included workflow
(`.github/workflows/build.yml`) builds `tara.exe` and `TaraSetup.exe` on a Windows runner and
tests that the installer installs and uninstalls. Both are in the run's **Artifacts**.
The installer script is `installer/tara.iss` (Inno Setup 6).

## How it works

- Each widget is its own small frameless window, pinned just above the desktop and below your
  apps. The window for the drawer and menus is only as big as they are, and only exists while one is open.
- Nothing animates while idle or follows the mouse, so nothing redraws until something changes.
- Icons are read at 256 px, trimmed of their padding and scaled down once, off the UI thread.

## Project layout

| Path | What's in it |
| --- | --- |
| `ui/app.slint` | The windows, the drawer and animation |
| `ui/cards/` | One file per widget |
| `ui/settings.slint` | The Settings page |
| `ui/kit.slint` | Shared parts: glass, buttons, colors |
| `src/main.rs` | Start-up, data, callbacks |
| `src/look.rs` | The ten looks |
| `src/layout.rs` | Widget placement without overlaps |
| `src/icons.rs` | Icon trimming, rounding and colors |
| `src/screentime.rs` | Screen time counting |
| `src/media.rs` | Now playing, from Windows' media controls |
| `src/sun.rs` | Sunrise and sunset, and the city list |
| `src/csage.rs` | Reading the limits csage saved |
| `src/config.rs`, `src/storage.rs` | Settings, and carrying older ones over |
| `src/platform/windows.rs` | App list, icons, launching, desktop windows, hotkey |
| `src/platform/other.rs` | Demo apps so the UI also runs on Linux/macOS for development |
| `src/categorize.rs` | Group rules |
| `src/search.rs` | Search ranking |

## Licence

Tara's own code is under the [MIT licence](LICENSE). It is built with [Slint](https://slint.dev),
used under the Slint Royalty-free License 2.0. The fonts are Anton, Host Grotesk and JetBrains
Mono, each under the SIL Open Font License (see `ui/fonts/`). Everything else Tara uses is listed
in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
