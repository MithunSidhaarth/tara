# Tara installer (spike)

A per-user Windows installer for Tara, built with **Inno Setup 6** (`installer/tara.iss`).

> Spike status: the `.iss` is **written but not compiled** — Inno Setup is not
> installed in the environment where this was authored, so the build below is a
> dry-run checklist, not a verified run. See "Unverified" at the bottom.

## What it does (maps to the brief)

| Requirement | How |
|---|---|
| Per-user, no admin | `PrivilegesRequired=lowest` + `PrivilegesRequiredOverridesAllowed=` (elevation forbidden). Installs to `{autopf}\Tara`, which at lowest privileges is `%LOCALAPPDATA%\Programs\Tara`. |
| Start-menu shortcut | `{autoprograms}\Tara` (per-user Start menu). |
| "Start with Windows", OFF by default | `[Tasks] startup` with `Flags: unchecked`; creates a `{userstartup}\Tara` shortcut only if ticked. |
| Clean uninstall, only what it installed | Inno removes installed files, the shortcuts it made, and its own per-user (HKCU) uninstall key. No registry Run key is written. User config/data is intentionally left alone (the installer never created it). |
| MIT license page | `LicenseFile=..\LICENSE`. |
| No telemetry | Installer makes no network calls and sends nothing. |

Also ships an optional **desktop icon** (unchecked by default). Not required by the
brief; harmless, carried over from the existing script.

## Prerequisites

1. Build the app first (release, no debug symbols — `strip = true` and
   `panic = "abort"` are already set in `Cargo.toml [profile.release]`):
   ```
   cargo build --release
   ```
   Produces `target\release\tara.exe`.
2. `LICENSE` must exist at the repo root (this branch adds it; Dev 1's
   `dev1/tara-foundation` also carries the same MIT text). `origin/main` does
   **not** have it yet.
3. Install **Inno Setup 6.3 or newer** (`ISCC.exe`) — `x64compatible` needs 6.3+;
   on 6.0–6.2 change the two `Architectures*` lines in `tara.iss` to `x64`. `winget`
   can fetch it (`winget install JRSoftware.InnoSetup`); a `winget download` only
   fetches the installer, which you still run to get `iscc.exe`.

## Build

```
iscc installer\tara.iss
```
Optionally pin the version to match `Cargo.toml`:
```
iscc /DAppVersion=0.1.0 installer\tara.iss
```
Output: `target\installer\TaraSetup.exe`.

## Dry-run checklist (do this on a real Windows box, standard non-admin user)

- [ ] `iscc installer\tara.iss` compiles with no errors; `TaraSetup.exe` is produced.
- [ ] Running `TaraSetup.exe` as a **standard user** shows **no UAC / admin prompt**.
- [ ] The MIT license page appears and must be accepted to continue.
- [ ] Default install path is under `%LOCALAPPDATA%\Programs\Tara` (not `C:\Program Files`).
- [ ] "Start Tara when Windows starts" is **unchecked** on the Tasks page.
- [ ] After install: a **Start-menu** entry "Tara" exists and launches the app.
- [ ] With the startup box left unchecked, there is **no** `Tara.lnk` in
      `shell:startup`. Re-run the installer, tick it → the shortcut appears.
      Re-run, untick it → the shortcut is gone (handled by `[InstallDelete]`).
- [ ] Uninstall via Settings ▸ Apps: removes `tara.exe`, the Start-menu entry,
      the startup shortcut (if any), and the install folder. Confirm **nothing**
      is left in `%LOCALAPPDATA%\Programs\Tara`.
- [ ] After uninstall, the HKCU uninstall key
      `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\...Tara...` is gone.
- [ ] Reinstall + uninstall leaves no orphaned shortcuts.

## Unverified / open items

1. **Not compiled or run** — no Inno Setup in this environment. Every row above
   is a checklist, not a result.
2. **`{autopf}` → `%LOCALAPPDATA%`** relies on `PrivilegesRequired=lowest`. Verified
   by reading Inno's docs, not by running the installer.
3. **Code signing / SmartScreen**: the exe and setup are unsigned, so Windows
   SmartScreen will warn on first run. Out of scope for this spike (brief said do
   not sign).
4. **Fonts — confirmed from source** (not run-verified): `ui/app.slint` embeds the
   fonts with `import "fonts/Geist-400.ttf";` (and the other TTFs). Slint's
   `slint_build::compile` turns each `import "*.ttf"` into bytes compiled into
   `tara.exe`; nothing in `src/` loads a font at runtime (no `register_font*`, no
   `include_bytes`, no `ui/fonts` path). So the installer ships **no `.ttf` files** —
   correct. But OFL 1.1 still requires each font's licence to travel with the product,
   so this branch adds `ui/fonts/OFL-Geist.txt` and `OFL-Outfit.txt` (from the Google
   Fonts canonical mirror) and the installer copies `ui\fonts\OFL-*.txt` to
   `{app}\licenses` (Reviewer **H1**). **Dev 1 owns `ui/`** and is finalizing the type
   system — they keep this OFL set in sync and also surface it in an About/Licences
   screen.
5. **Reconcile with the existing script** — `origin/widgets-installer` already has
   an `installer/tara.iss`. See the comparison below; the CEO picks which lands.

## This script vs the one on `origin/widgets-installer`

Both target `target\release\tara.exe`, output `TaraSetup.exe`, and share the same
`AppId` GUID — so they describe one app and only one can ship. Where they differ:

| Aspect | `origin/widgets-installer` | This spike | Recommended |
| --- | --- | --- | --- |
| Elevation | `PrivilegesRequired=lowest` | `lowest` **+ `PrivilegesRequiredOverridesAllowed=`** (cannot elevate at all) | **spike** — stricter no-admin |
| MIT license page | none | `LicenseFile=..\LICENSE` | **spike** — brief requires it |
| Start with Windows | task **checked** by default | task `Flags: unchecked` (**OFF**) | **spike** — brief says OFF |
| Publisher name | `MithunSidhaarth` | `Mithun Sidhaarth A M` | **spike** — matches LICENSE |
| Font OFL licences | copies `ui\fonts\LICENSE-*.txt` to `{app}\licenses` | copies `ui\fonts\OFL-*.txt` (Geist + Outfit added) to `{app}\licenses` | **both ship them** — keep in sync with the final font set |
| AppId, per-user dirs, Start-menu icon, optional desktop icon (off), taskkill on install/uninstall, `PrepareToInstall` | — | — | identical in both |

Net: keep this spike's script. Both now ship font OFL licences; the open piece is
keeping the OFL set in step with the Designer's final type system (Dev 1 owns `ui/`).
Retire `origin/widgets-installer`'s script in favour of this one once the font set is
final (Reviewer **L2**); they share an `AppId`, so only one can ship.
