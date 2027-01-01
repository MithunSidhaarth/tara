# Tara 0.1.1

An early version of Tara, a frosted-glass app drawer for Windows. It is built and
run on Windows 11; Windows 10 is intended but not verified. Tara is written in Rust
with [Slint](https://slint.dev): one native program, with no networking code of its
own.

## New in this version

- **Reorderable widgets.** The TARA → Widgets panel now has ↑ / ↓ arrows to set the
  order your widgets stack in. Each kind is shown once, and the arrows dim at the ends
  of the list.
- **Scrolling Library and Shelves.** When there are more app rows than fit, the
  Library and Shelves layouts scroll instead of clipping.
- **Scrolling Monolith.** The Monolith layout scrolls its category list and its app
  grid independently when they outgrow the panel, and long app names elide on the
  right rather than clipping at the grid edge.
- **Fits the main screen.** The app grid sizes its columns to the main screen.
- **Six looks.** A Theme picker in the TARA panel with Dawn, Dawn Fixed, Ember,
  Terminal, Midnight and Forest. Dawn follows the clock through the day; the other
  five are fixed palettes.
- **Claude-usage widget.** An optional widget that reads one local file written by
  [csage](https://github.com/MithunSidhaarth/csage) to show each account's usage. It
  identifies accounts by slot number ("Account 1") and shows any label you add; it
  does not read your email or organisation id. It is off until you turn it on.
- **Alt + Space hint.** On the first three launches, a hint under the search bar notes
  that Alt + Space brings Tara back; it stops showing after that.

The scrolling in the Library, Shelves and Monolith layouts has been checked from the
source and from screenshots, not yet in a running build, so the wheel and Page
Up/Down behaviour is unverified here.

## Privacy

Tara has no networking code: it opens no connections and sends nothing over the
network. What each widget reads and what Tara saves on your PC is spelled out in the
README under **Privacy**. The one time Tara reaches outside itself is when you press
Enter on text that matches no installed app — it hands that text to your default
browser, which does the networking.

## Installing

`tara.exe` is unsigned, so Windows SmartScreen warns on first run ("Windows protected
your PC"). Choose **More info → Run anyway**, or verify the download against
`SHA256SUMS.txt` from the release.

This version's installer closes a running Tara before it installs or uninstalls. It
registers Start-with-Windows under your per-user `Run` key — the same place the in-app
toggle uses — so the two no longer disagree.

## Known limits

Unchanged from the first version — see **Known limits** in the README. In short:
Alt + Space is the only hotkey; Tara uses the main screen only; the wallpaper is read
at start-up, so restart Tara after changing it; and switching to or from Live desktop
restarts Tara.
