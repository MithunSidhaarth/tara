# Changelog

All notable changes to Tara. Plain words. Versions before 1.0 are early and may change.

## 0.3.0 (pre-release, unsigned)

### New
- App folders, off until you turn them on in Settings. Glass squares on the desktop, each with four
  apps and its name underneath. Click an app to open it. In a folder with more than four, the last
  spot holds small icons that open the whole group in the drawer.
- Choose up to six folders: Suggestions, Favorites, or any of your groups. They move together as one widget.

### Fixed
- Switching a widget on in Settings no longer closes Settings.

## 0.2.0 (pre-release, unsigned)

A new app. 0.1 showed your apps in one panel; 0.2 puts separate glass widgets on the desktop, with
an app drawer on Alt + Space.

### New
- Widgets you can drag and resize: clock, calendar, favorites, most used and the search bar.
- Widgets you can turn on: screen time, sticky note, Claude usage, now playing and day arc.
- Ten looks. Ember, red on black, is the default.
- One Settings page for looks, widgets, clock, drawer and motion.
- A new app icon.

### Coming from 0.1
- Favorites, hidden apps, groups and your look carry over. The old settings file is kept beside the
  new one as `config.before-0.2.json`.
- Frost tint becomes Glass, and Mono becomes Bare.

### Gone in this version
- The Library, Shelves, Monolith and Ribbon layouts, and the sky, wallpaper and live backgrounds.
- The focus timer, countdown and system stats widgets.
- Opening a web address or a search from text that matches no app.

### Not checked yet
- Windows 10, and more than one monitor.
- Redrawing the widgets after a real unlock or wake from sleep. It was tested with simulated messages.
- Cover art, and picking the right player when several are open, in Now playing.

## 0.1.1 (pre-release, unsigned)

See the [0.1.1 release page](https://github.com/MithunSidhaarth/tara/releases/tag/v0.1.1).

## 0.1.0 (pre-release, unsigned)

First public build. Windows only; built and run on Windows 11, Windows 10 untested.

### What it does
- Shows your installed apps (classic and Store) on your desktop, behind your windows, as groups with their real icons.
- Press Alt + Space to bring it forward, type to search, press Enter to open an app. Search matches names, initials, letters in order, and "what you want to do".
- Four layouts (Library, Shelves, Monolith, Ribbon), three icon styles, and a Sky, Wallpaper or Live desktop background.
- Favorites, hiding apps, moving apps between groups, and your own groups.
- Optional "Only the apps you use" view, based on how often you open each app.
- Optional widgets you can turn on: most used, now playing, a day arc, a focus timer, a countdown, a month view, a clock, and system stats.
- Optional Start with Windows, off until you turn it on.
- If you press Enter on text that matches no app, Tara hands it to your browser as a web address or a search (DuckDuckGo if no browser is found). Only http and https addresses are opened.
- An About screen with the licences.

### Good to know
- Not code-signed: Windows may warn on first run. Check the SHA-256 on the Releases page.
- Tara has no networking code. It reads your Start-menu list, your wallpaper (once) and how often you open apps (Windows' own records), and keeps settings in `%APPDATA%\Tara\config.json`.
- While running, Alt + Space opens Tara instead of the window menu.
- Main screen only on a second monitor. Restart Tara after changing wallpaper.
