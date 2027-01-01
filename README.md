# Tara

*Your apps, right on your desktop.*

Tara is a frosted-glass app drawer for Windows. It's built and run on Windows 11;
Windows 10 is intended but not verified. It sits on your desktop, under your windows,
like a living wallpaper of all your apps. Press **Alt + Space** to bring
it forward, start typing, and press **Enter**.

Built in Rust with [Slint](https://slint.dev): one native program, no browser engine
and no networking code of its own. It shows your installed apps, no web results in
its own window, and nothing animates while Tara is hidden. (Pressing Enter with no
local match can hand your text to your browser — see [Privacy](#privacy).)

## What it does

- **Finds every app** the Start menu knows about: classic programs and Store apps,
  with their real icons. Uninstallers, readmes and web links are left out.
- **Sorts them into groups** automatically (Development, Study, Creative, Social,
  Games, Web & Files, Office & Media, Utilities). Right-click any app to move it to
  another group or hide it; Tara remembers.
- **Four layouts**, switched from the **TARA** button (top right). The grid fits the
  main screen; Library and Shelves scroll when there are more rows than fit.
  - Library: App Library-style glass groups.
  - Shelves: glass strips down both edges, leaving the middle free.
  - Monolith: one tall frosted column.
  - Ribbon: a strip along the bottom.
- **Three icon styles**:
  - Glass: glossy coloured plates.
  - Frost tint: clear glass lit by the app's colour.
  - Mono: white symbols.
- **Six looks** (TARA → Theme): Dawn, Dawn Fixed, Ember, Terminal, Midnight and
  Forest. Dawn follows the clock; the other five are fixed palettes.
- **Widgets** (TARA → Widgets), off until you turn them on: Most used, Now playing,
  Day arc, Focus, Countdown, Month, Clock, System and Claude usage. Reorder them with
  the ↑ / ↓ arrows; each kind is shown once.
- **Favorites**: right-click any app and choose Add to Favorites. Favorites is
  always the first group.
- **Only the apps you use**: Tara reads how often you've opened each app (from
  Windows' own records, plus launches from Tara) and shows just those. Everything
  else stays in search and in "Everything else". Switch it in TARA → Show. What this
  reads and where it's stored is spelled out under [Privacy](#privacy).
- **Customize** (TARA → Customize apps and groups):
  - show or hide any app, and star favorites;
  - move apps between groups;
  - create, rename, reorder and delete your own groups.
- **Backgrounds** (TARA → Background):
  - Sky: follows your clock through dawn, day, sunset and night, with sun, moon,
    stars and drifting clouds.
  - Wallpaper: your desktop picture, frosted.
  - Live desktop: see-through, so an animated wallpaper you already run shows behind
    the glass.
- **Search** by name, by initials ("vsc" for VS Code), by letters in order
  ("phshp"), or by what you want to do ("edit a photo"). Apps you use often rank higher.
  If nothing you've installed matches, Enter hands the text to your browser instead
  (see [Privacy](#privacy)).
- **Motion**: an opening sequence, folders that zoom out of their tile, a search bar
  that glides between layouts, and an icon that blooms when you launch it.
  Set Motion to Calm or Off in the TARA panel.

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

**Start with Windows:** turn on **TARA button → Start with Windows** (it's off by
default). Tara adds a per-user entry so it launches at sign-in; turning it off
removes the entry. No administrator rights are needed.

## Keys

| Key | Does |
| --- | --- |
| Alt + Space | Bring Tara forward / send it back |
| Type | Search |
| Enter | Open the first result; with no local match, search or open it in your browser |
| Esc | Close menu → close group → clear search → back to desktop |
| Right-click an app | Open, move to a group, or hide |

## Privacy

Tara runs entirely on your PC. It has **no networking code of its own**: Tara itself
opens no connections and sends nothing over the network.

What it reads and stores, all locally:

- **How often you open each app.** Tara combines two counts: Windows' own usage
  records (the UserAssist keys under your user registry, `HKEY_CURRENT_USER`), and
  Tara's own tally of launches you make from Tara. This is used only to rank and
  filter apps.
- **Your settings**, in `%APPDATA%\Tara\config.json`: layout, icon style, motion,
  the groups you moved apps to, the apps you hid, your favourites, which widgets are on and the order you arrange them in, your per-app launch counts and
  last-opened times, what you type into widgets (such as a countdown's name and date), and whether Start-with-Windows is on. Nothing in this file leaves
  your PC.
- **What's playing** (only when the Now playing widget is on). Tara reads the song
  title and artist your media apps report to Windows, to show them. That text is kept
  in memory only, not saved or sent anywhere, and you can hide it ("Hide titles").
- **System details** (only when the System widget is on). Tara reads your battery
  status, your fixed drives (letters and volume labels) and their available and total
  space, once when it opens. Kept in memory only, not saved or sent anywhere. Both
  the Now playing and System widgets are off until you turn them on.
- **Claude-usage figures** (only when the Claude usage widget is on). Tara reads one
  local file that [csage](https://github.com/MithunSidhaarth/csage) writes —
  `%USERPROFILE%\.csage-backup\cache\usage.json` — to show each account's usage. It
  identifies accounts by slot number ("Account 1") and shows any label you type for a
  slot; it does not read your email or organisation id. The figures are kept in memory;
  your labels are saved in config.json. This widget is off until you turn it on.

The one time Tara reaches outside itself is when you press **Enter** on a search that
matches **no installed app**. Tara then asks Windows to open your **default browser**
— either on the address you typed, or on a web search for your text on **DuckDuckGo**.
Your browser does the networking; Tara only hands it the text. Tara itself still opens
no network connections.

## Settings file

Everything you change is saved to `%APPDATA%\Tara\config.json`:

- layout, icon style and motion;
- whether the welcome plays at start-up (`"welcome": false` to skip it);
- the groups you moved apps to, the apps you hid, and your favourites;
- which widgets are on, their sizes, and the order you arrange them in;
- what you type into widgets, such as a countdown's name and date;
- how often you open each app;
- `"startup"`: whether Tara launches when Windows starts (off by default).

Set `"mode": "overlay"` if you'd rather Tara stay hidden until you press Alt + Space,
instead of living on the desktop. **TARA button → When Tara opens** sets the same thing.

## Idle behaviour

- **Frost without blur costs.** The wallpaper is read once at start-up, and a
  downscaled blurred copy is made (about a tenth of the screen size). Each glass pane draws its
  patch of that copy, so it looks like frosted glass over your wallpaper, but nothing
  is blurred while Tara runs.
- **Little runs while idle.** Slint only redraws when something changes. The Sky's
  clouds move 10 times a second and its colours update once a minute — and both pause
  when Tara isn't the front window, so nothing animates while it's hidden behind your
  work. Set Motion to Off to freeze them, or use the Wallpaper background, which
  doesn't animate.
- **Drawn on the graphics card.** On Windows, Tara uses Slint's Skia renderer
  (Direct3D).
- **Icons** are read once at 96 px.

## Licence

- **Tara** is released under the **MIT License** (see [`LICENSE`](LICENSE)).
- Built with **[Slint](https://slint.dev)**, used under its **royalty-free desktop
  licence**.
- The bundled fonts — **Geist**, **Geist Mono** and **Bricolage Grotesque** — are
  under the **SIL Open Font License 1.1** (`ui/fonts/OFL-*.txt`).

## Project layout

| Path | What's in it |
| --- | --- |
| `ui/app.slint` | All of the interface and animation |
| `src/main.rs` | Start-up, data, callbacks |
| `src/platform/windows.rs` | App list, icons, launching, wallpaper, desktop pinning, hotkey |
| `src/platform/other.rs` | Demo apps so the UI also runs on Linux/macOS for development |
| `src/categorize.rs` | Group rules |
| `src/search.rs` | Search ranking |
| `src/handoff.rs` | Deciding whether Enter opens a URL or a web search, and how |
| `src/startup.rs` | The Start-with-Windows registry entry |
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
