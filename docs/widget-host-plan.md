# Tara widget host — multi-widget plan

Written for: whoever builds the next host iteration (Rust + Slint), the Designer
(slot/placement model), and the CEO (the Now-playing privacy call).
Status: **plan only, no code.** Current host = one widget (Most used) + one size,
on `dev1/tara-foundation` @ 21aa78b (local). This doc plans the step from "one
widget" to "several widgets in reserved slots," and the first live widget.

## 0. Decided at the widget roundtable (2026-12-30)

- **Cell sizes: S 132×132, M 392×168, L 392×360.** (Updated in the host build —
  see the "Report SHA" for this change.)
- **Glass: baked when animating; real backdrop-blur only for a *static* widget
  over the *static* Wallpaper background.** Everything else (Sky, Live, any
  animating widget) uses the baked material. Reason: on Wallpaper a per-frame
  animation forces the 30px Gaussian to re-run every frame.
- **Every timer/loop pauses when `!IN_FRONT`** (desktop) / hidden (overlay), and
  honours OS reduced-motion.
- **One shared `DigitRoll` component** (fixed-width clipped columns) for all
  rolling numerals — sidesteps Slint's lack of font-features; animates only on
  value change + in front.
- **Accessibility: `role=slider` + arrow-key control** on scrubbable widgets
  (Day arc, progress) — also answers review H2 (Tara is mouse-only today).

---

## 1. Why — the two caveats this fixes

The current host floats a widget over the layout (bottom-centre in Library,
centre-gap in Shelves). That causes:

- **Caveat 2** — a large widget can overlap a tall (2-row+) Library grid.
- **Caveat 3** — the Shelves centre widget assumes a wide-ish window; narrow
  windows would collide with the two columns.

Root cause: the app grid doesn't know a widget exists. The fix is a **reserved
widget region** that the grid lays out *around*, so overlap is impossible by
construction.

---

## 2. Reserved widget region (fixes caveat 2 and 3)

One computed region per layout; the app grid reads "available space = total −
region" so it can never draw under the widgets. Region is zero-size when
`widgets` is off, so nothing changes for users who don't turn widgets on.

- **Library** — reserve a right-hand rail (`REGION_W = widget-w + 48px`, i.e.
  180px at S, 440px at M/L). Reduce `lib-w` by `REGION_W` and keep the grid
  centred in what's left. Grid tiles shrink/reflow; no overlap because the grid's
  width actually shrank. The rail is a vertical stack of widget slots. **This
  reservation is already implemented** for the single Most-used widget; the
  multi-widget step just stacks several widgets in the same rail.
- **Shelves** — it already has left + right columns with a free centre. Make the
  centre a *declared* third column of fixed width. If the window is too narrow
  for three columns (`< ~1150px`), drop to the collapsed "pill" (see Monolith)
  instead of overlapping.
- **Monolith / Ribbon** — no room for panes. v1: region is empty (widgets
  hidden), exactly as the host does today. Later nicety: a one-line "pill"
  (e.g. `Most used ▸`) that expands on click.

Implementation: expose `region-x/y/w/h` as computed properties on `AppWindow`,
one branch per layout, driven by `widgets-on` + `widget` count. Both the grid
geometry and the widget host read the same properties — single source of truth.

---

## 3. Multiple widgets — the slot + list model

### Config
Replace the single `widget_size: i32` with a list; keep `widgets: bool` as the
master switch.

```
struct WidgetSlot { kind: String, size: u8 }   // kind: "most_used" | "day_arc" | "now_playing" | …
widgets_list: Vec<WidgetSlot>                   // order = top→bottom in the region
```

`#[serde(default)]` keeps old configs valid. Migration: if `widgets` is on and
`widgets_list` is empty (old config), seed `[{most_used, medium}]`. Keep the old
`widget_size` field readable for one version so an in-place upgrade doesn't lose
the user's size, then drop it.

### Layout within the region
A **vertical flow**: slots stack top→down; a widget occupies 1 or 2 slot-heights
by size. Flow beats free x/y drag for v1 — fewer ways to overlap, no drag code.
(Drag-to-arrange is a later addition; YAGNI now.)

### Slint
`for slot[i] in widgets-list` producing the right component by `kind` — an
`if slot.kind == "most_used": MostUsedWidget {…}` chain (readable; three kinds
is not worth a factory). Each widget is a self-contained component with
`(data, size)` in and an action callback out — the exact shape `MostUsedWidget`
already has.

### Rust
One `widgets` `VecModel` pushed to the UI, rebuilt on reveal/rebuild (never on a
timer). Callbacks to add / remove / resize / reorder a slot, each persisting the
list. Data for each kind is gathered the same way the UI data already is (e.g.
`most_used` reuses `for-you`).

---

## 4. Timer policy (carry the M2 rule forward)

M2 (just landed) made the Sky timers pause when `!IN_FRONT`. Every future widget
that needs live data (Day arc halo, Focus ring, System glance, Now playing) must
do the same. **Centralise it:** one host-level `visible` signal derived from
`IN_FRONT` that widgets read, so no widget re-implements the gate and none can
forget it. Widgets with no live data (Most used, Month glance, Countdown) need no
timer at all — recompute on reveal. Honour the OS reduced-motion flag too
(review L3).

Invariant to keep: **hidden cost = zero; visible-idle cost = zero.** Only a
widget that is both in front *and* actively changing may run a per-frame or
per-second update.

---

## 5. Now playing — Windows media-session API

Goal: show title / artist / art + play·pause·next for whatever is playing
(Spotify, a browser, VLC), offline, event-driven, title kept in memory only.

### API — `GlobalSystemMediaTransportControlsSessionManager` (GSMTC)
Namespace `Windows.Media.Control`.
- `GlobalSystemMediaTransportControlsSessionManager::RequestAsync()` → manager.
- `manager.GetCurrentSession()` → the active session (may be null — handle the
  "nothing playing" empty state).
- `session.TryGetMediaPropertiesAsync()` → title, artist, album, and a thumbnail
  as `IRandomAccessStreamReference`.
- `session.GetPlaybackInfo()` → PlaybackStatus (playing/paused/stopped) + which
  controls are available.
- Controls: `TryPlayAsync` / `TryPauseAsync` / `TrySkipNextAsync` /
  `TrySkipPreviousAsync`.
- Position: `session.GetTimelineProperties()` → position + end time. Position has
  no change event; advance it with the 1 s tick **only while playing + in
  front**, resync on every event.

### Events — this is what keeps it a non-poller
- `session.MediaPropertiesChanged` — track changed → re-read properties + art.
- `session.PlaybackInfoChanged` — play/pause → swap the glyph, start/stop the 1 s
  tick and the disc spin.
- `manager.CurrentSessionChanged` — user switched player → rebind to the new
  session.
Subscribe on reveal, read once, then update only on these. Detach / ignore while
`!IN_FRONT`.

### Crate — stay on `windows`
Tara already depends on `windows` 0.58 (Win32 features). Add WinRT feature flags:
`Media_Control`, `Media` (for `MediaPlaybackType`), `Foundation`,
`Foundation_Collections`, `Storage_Streams` (for the album-art stream). No new
crate — same vendor as the rest of Tara's platform code.
- Caveat: GSMTC is WinRT **async** (`IAsyncOperation`). Resolve via the `windows`
  crate's `.get()` (blocking — fine off the UI thread) or a future; marshal
  results back to the Slint UI thread like the existing icon-scan does.
- Album art: `IRandomAccessStreamReference` → open → read bytes → decode to a
  `slint::Image`, the exact path Tara already uses to turn app-icon bytes into
  images.
- **Not** recommended: `souvlaki` (adds a dep; it's about *publishing* controls,
  not reading others'). `windows-rs` is the same crate as `windows`.

### Permissions
Reading the global session from an ordinary (non-packaged) desktop app needs **no
manifest capability and no user prompt**, and no admin. (Marked to-verify against
MS docs before we promise it in public copy.)

### Privacy — the CEO's call
The widget reads the **title/artist of whatever you're playing** — sensitive.
Rules:
- In memory only. **Never** written to `config.json` or any file; **never** sent
  anywhere (Tara has no network — keep it so).
- Off by default, like every widget.
- A "hide titles" mode (show play/pause + "Now playing" without the name) for
  screen-sharing.
- Album art decoded in memory, not cached to disk.
- State all of this in the README / site when it ships.

Effort: **M** — first WinRT-async surface in Tara. Build it as the *first* live
widget so it exercises the §4 `IN_FRONT` gate end-to-end.

---

## 6. Build order

1. Reserved region + available-space refactor (§2). No new widget — just fixes
   the two caveats and moves Most used into the region.
2. Widget-list config + slot flow + `kind`→component mapping (§3); migrate Most
   used into the list.
3. Host-level `visible` signal from `IN_FRONT` (§4).
4. Now playing (§5) — first live widget, proves the timer gate.
5. Day arc / Month glance / Countdown / Focus ring slot in cheaply after
   (most need no OS calls; Day arc should reuse `sky.rs`).
