# Tara

*Every app, always on display.*

Tara is a frosted-glass app drawer for Windows. It's built and tested on Windows 11;
Windows 10 is intended but not verified. It sits on your desktop, under your windows,
like a living wallpaper of all your apps. Press **Alt + Space** from anywhere to bring
it forward, start typing, and press **Enter**.

Built in Rust with [Slint](https://slint.dev): one small native program, no browser
engine, no network access, no web results — and nothing runs while Tara is hidden.

## What it does

- **Finds every app** the Start menu knows about: classic programs and Store apps,
  with their real icons. Uninstallers, readmes and web links are left out.
- **Sorts them into groups** automatically (Development, Study, Creative, Social,
  Games, Web & Files, Office & Media, Utilities). Right-click any app to move it to
  another group or hide it; Tara remembers.
- **Four layouts**, switched from the **Look** button (top right):
  - Library: App Library-style glass groups.
  - Shelves: glass strips down both edges, leaving the middle free.
  - Monolith: one tall frosted column.
  - Ribbon: a strip along the bottom.
- **Three icon styles**:
  - Glass: glossy coloured plates.
  - Frost tint: clear glass lit by the app's colour.
  - Mono: white symbols.
- **Favorites**: right-click any app and choose Add to Favorites. Favorites is
  always the first group.
- **Only the apps you use**: Tara reads how often you've opened each app (from
  Windows' own records, plus launches from Tara) and shows just those. Everything
  else stays in search and in "Everything else". Switch it in Look → Show.
- **Customize** (Look → Customize apps and groups):
  - show or hide any app, and star favorites;
  - move apps between groups;
  - create, rename, reorder and delete your own groups.
- **Backgrounds** (Look → Background):
  - Sky: follows your clock through dawn, day, sunset and night, with sun, moon,
    stars and drifting clouds.
  - Wallpaper: your desktop picture, frosted.
  - Live desktop: see-through, so an animated wallpaper you already run shows behind
    the glass.
- **Search** by name, by initials ("vsc" for VS Code), by letters in order
  ("phshp"), or by what you want to do ("edit a photo"). Apps you use often rank higher.
- **Motion**: an opening sequence, folders that zoom out of their tile, a search bar
  that glides between layouts, and an icon that blooms when you launch it.
  Set Motion to Calm or Off in Look.

## Build and run

1. Install Rust from <https://rustup.rs> (pick the default MSVC toolchain; it will
   offer to install the Visual Studio C++ build tools if you don't have them).
2. In this folder run:

   ```
   cargo run --release
   ```

   The program ends up at `target\release\tara.exe`.

**Without installing anything:** push this folder to a GitHub repository. The
included workflow (`.github/workflows/build.yml`) builds `tara.exe` on GitHub's
Windows machines. Download it from the run's **Artifacts**.

**Start with Windows:** press Win + R, type `shell:startup`, and put a shortcut to
`tara.exe` in that folder.

## Keys

| Key | Does |
| --- | --- |
| Alt + Space | Bring Tara forward / send it back |
| Type | Search |
| Enter | Open the first result |
| Esc | Close menu → close group → clear search → back to desktop |
| Right-click an app | Open, move to a group, or hide |

## Settings file

Everything you change is saved to `%APPDATA%\Tara\config.json`:

- layout, icon style and motion;
- whether the welcome plays at start-up (`"welcome": false` to skip it);
- the groups you moved apps to, and the apps you hid;
- how often you open each app.

Set `"mode": "overlay"` if you'd rather Tara stay hidden until you press Alt + Space,
instead of living on the desktop.

## How it stays light

- **Frost without blur costs.** The wallpaper is read once at start-up, and a tiny
  blurred copy is made (about a tenth of the screen size). Each glass pane draws its
  patch of that copy, so it looks like frosted glass over your wallpaper, but nothing
  is blurred while Tara runs.
- **Little runs while idle.** Slint only redraws when something changes. The Sky's
  clouds move 10 times a second and its colours update once a minute — and both pause
  when Tara isn't the front window, so nothing animates while it's hidden behind your
  work. Set Motion to Off to freeze them, or use the Wallpaper background for zero idle
  work.
- **Drawn on the graphics card.** On Windows, Tara uses Slint's Skia renderer
  (Direct3D).
- **Icons** are read once at 96 px. A few hundred apps take a few MB.

## Project layout

| Path | What's in it |
| --- | --- |
| `ui/app.slint` | All of the interface and animation |
| `src/main.rs` | Start-up, data, callbacks |
| `src/platform/windows.rs` | App list, icons, launching, wallpaper, desktop pinning, hotkey |
| `src/platform/other.rs` | Demo apps so the UI also runs on Linux/macOS for development |
| `src/categorize.rs` | Group rules |
| `src/search.rs` | Search ranking |
| `src/backdrop.rs` | Wallpaper frost and icon colours |
| `assets/` | Tara's icon (`tara.ico` is embedded into the .exe) |

## Known limits in this first version

- Alt + Space is the only hotkey. If another app (such as PowerToys Run) already uses
  it, Tara prints a note and works without it. You can still click it on the desktop.
- On a second monitor, Tara uses the main screen only.
- The wallpaper is read at start-up. Restart Tara after changing it.
- Switching to or from Live desktop restarts Tara (it needs a see-through window).
- **tara.exe is unsigned**, so Windows SmartScreen warns on first run ("Windows
  protected your PC"). Choose **More info → Run anyway**, or verify the download
  against `SHA256SUMS.txt` from the release.
- While Tara runs it claims **Alt + Space** globally, so that shortcut opens Tara
  instead of the window's system menu (move / size / close). Quit Tara to get the
  system menu back.
