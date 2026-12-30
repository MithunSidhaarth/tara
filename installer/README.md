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
3. Install Inno Setup 6 (`ISCC.exe`). Not downloaded here — install manually.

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
4. **Fonts**: `ui\fonts\*.ttf` appear to be embedded into `tara.exe` by Slint's
   `build.rs`. **Unverified.** If a build shows Tara loads fonts from disk at
   runtime, add them to `[Files]` and ship their `LICENSE-*.txt`.
5. **Reconcile with the existing script**: `origin/widgets-installer` already has
   an `installer/tara.iss`. This spike is an improved variant of it (adds the
   license page, makes startup OFF by default, forbids elevation, fixes the
   publisher name, drops the font-license copy pending item 4). Same `AppId`, so
   they describe one app. Someone needs to decide which one lands — flagged to
   the Manager/Reviewer.
