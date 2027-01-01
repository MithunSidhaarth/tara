# Changelog

All notable changes to Tara. Plain words. Versions before 1.0 are early and may change.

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
