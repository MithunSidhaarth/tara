# Classic drawer — scope (no implementation)

Scope for an optional **Classic** drawer that sits *alongside* the current
layouts/looks, not replacing them. Author: Dev 2. Branch: `dev2/tara-classic-open`.
Status: scope only. The mercury-drop opening is already restored on this branch
(`662e85f3`); this doc covers the rest of the old drawer.

The one thing to understand up front: the old drawer is a **different window
model**. Current Tara is a full-screen transparent overlay (sky background +
one of four layouts laid across the whole screen). The old drawer was a small
**centred panel** (`dw×dh`, `min(1040px, area-32)` × `min(640px, area-32)`,
`e4aa480` app.slint:1189-1190) and `451c20b` resized the *OS window itself* to
that panel. Those two models do not co-exist — so the scope below keeps the
full-screen overlay and renders Classic as a centred panel inside it, and
**drops `451c20b`** (see §1/§3).

---

## 1. What exactly comes back, and from where

| Piece | Source commit | What it is |
|---|---|---|
| Mercury-drop opening | `e4aa480` | **Already ported** on this branch (overlay form). |
| 1px-until-settled reveal clip | `e4aa480` (app.slint ~2276, `stage`/`drawer`) | Wrap the drawer in a `Rectangle { clip: held }` that is 1px (`held: op < 0.46`) until the liquid has taken the drawer's shape, then full size. Not zero px — Slint pulls keyboard focus from a fully-clipped text box, so the search field stays 1px alive so you can type while it pours. |
| Liquid-glass border (`Rim`) | `a34489a` / `027940e` (app.slint:188 `component Rim`) | A glass rim: thick/bright where light hits, thin on shaded sides, like the edge of a water drop. Wraps the drawer panel. |
| Raised icons | `a34489a` / `027940e` (AppIcon changes) | Bevel/emboss on the app tiles so they sit proud of the panel. |
| 3D clock digits | `a34489a` / `027940e` (app.slint ~948 "digits stacked back and down, getting darker") | Depth-stacked digit shadows on the clock widget. |
| Window sized to the drawer | `451c20b` (main.rs: `set_size(PhysicalSize…)`, centre on screen, one-frame draw) | **Recommend NOT porting.** It exists to kill open-lag in a window-sized model; our full-screen overlay already draws in one frame and covers the screen for the liquid. Porting it would re-introduce per-open window resizing (§3 risks). |

---

## 2. How it plugs in

**As a 5th layout value, not a new mode.** `layout` is already an int
(0 Library, 1 Shelves, 2 Monolith, 3 Ribbon). Add `4 = Classic`. The Settings
Layout Seg gets one more option; everything that switches on `eff-layout`
gets a `== 4` arm. No new top-level mode, no second window.

- **Coexists with the 4 layouts:** Classic is drawn only when `eff-layout == 4`,
  inside the same full-screen overlay window, as a centred `dw×dh` panel. The
  other four are untouched.
- **Coexists with the 6 looks:** the panel reads `Look.*` (panel bg, text,
  accent) like every other surface, so it re-themes for free. **Caveat:** the
  old `Rim`/raised-icon/3D-clock code hardcoded a liquid-glass palette; to honour
  the looks it must read `Look.accent`/`Look.text` (same swap we did for Mercury:
  `T.accent → Look.accent`). Flag per-look contrast (§3).
- **Coexists with widgets:** Classic is a drawer layout; widgets render as today.
  The 3D clock is a *clock-widget style*, optional, gated on the Classic look —
  not a new widget kind.
- **Config compatibility:** `layout` already exists and is `#[serde(default)]`.
  Old config files load unchanged; any config without `layout==4` just picks its
  existing layout. No new required fields. If Classic needs a sub-option (e.g.
  "raised icons on/off") add it as a new `#[serde(default)] bool` so older files
  still parse. No migration needed.

---

## 3. Risks

- **Window-to-drawer sizing (`451c20b`) — the big one.** If ported, every open
  resizes the OS window; that breaks the sky background, fights multi-monitor
  centring, and races the compositor at high DPI. **Mitigation: don't port it.**
  Keep the full-screen overlay; centre the panel inside it.
- **Auto-fit:** the old drawer was fixed `dw×dh` (clamped to area−32). On small
  screens the fixed panel won't show every app → **must** reuse the existing
  wheel + PageUp/PageDown clip-scroll (the Library pattern). Without scroll,
  Classic clips apps on laptops at 125%+.
- **Multi-monitor:** centre on the active monitor (the overlay already resolves
  this); the panel must use the overlay's area, not the primary screen.
- **Scaling 100–175%:** `dw/dh` and the liquid Path math are in logical px, so
  they scale — but verify the `min(1040px,…)` clamp still leaves margin at 175%
  on a 1366-logical screen, and that the 1px clip stays ≥1 physical px.
- **Contrast (AA):** liquid-glass `Rim` + raised icons + depth clock over
  `Look.panel` — check text/icon-label contrast on **all six looks**, not just
  the dawn default. The old code was tuned for one palette.
- **Reduced motion:** `op→0ms` already collapses the drop; the 1px clip must also
  snap straight to full (no held frame) when `Theme.motion==2`. One extra guard:
  `held: op < 0.46 && Theme.motion != 2`.
- **Scroll rules:** the Classic grid needs the same gate we just shipped —
  clamp-on-read and "ignore PageUp/PageDown while a search is active."

---

## 4. Effort and what needs a human eye

Rough, in small commits:

1. `layout==4` plumbing + Settings Seg option + `eff-layout` arms. (1)
2. Centred `dw×dh` panel reusing current AppIcon/grid + its own clip-scroll. (1)
3. The 1px liquid-reveal clip wrapping that panel, wired to `op`. (1)
4. `Rim` liquid-glass border, re-themed to `Look.*`. (1)
5. Raised icons (AppIcon variant gated on Classic). (1)
6. 3D clock digit depth (clock-widget style). (1)
7. Contrast/reduced-motion/scaling fixes from §3 review. (1–2)

**≈ 7–9 commits.** **Human eye on a build** (no frame-stepper here): the liquid
*reveal* timing (drawer appearing through the clip vs. behind it), `Rim` over
each of the six looks, raised-icon and clock legibility at 100/125/150/175%, and
AA contrast per look.

---

## 5. Recommended minimal first slice

**Classic = `layout 4`: a centred drawer that the liquid reveals — reusing the
current grid, nothing else new.**

- Add `layout==4`, the Seg option, and the `eff-layout` arm.
- Render the existing drawer content (current `AppIcon`, current grid) centred at
  `dw×dh` inside the overlay, with its own clip-scroll.
- Wrap it in the `e4aa480` 1px-until-settled clip driven by `op` (reduced-motion
  guard included).

That delivers the signature **"liquid drop reveals the drawer"** — the thing the
CEO actually remembers — with the least code and zero new styling, by reusing
what already ships. `Rim`, raised icons, and the 3D clock then layer on as
independent, revertable follow-ups (§4 steps 4–6), each behind the same
`layout==4` gate so none of them can touch the other four layouts or six looks.

**Explicitly out of the first slice:** `451c20b` window resizing (don't port),
and any per-look palette retuning beyond the `Look.*` swap.
