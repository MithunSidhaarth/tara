# Tara installer (spike)

A per-user Windows installer for Tara, built with **Inno Setup 6** (`installer/tara.iss`).

> Spike status: **compiled and install/uninstall-tested** with Inno Setup 6.7.3 —
> silent per-user install in a throwaway dir, with a test AppId and a stub exe (the
> real Skia build was skipped to save disk). See "Verified" / "Still unverified" below.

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

## Verified (Inno Setup 6.7.3, this machine)

- `iscc installer\tara.iss` compiles clean (exit 0). `ArchitecturesAllowed=x64compatible`
  is accepted — confirms the Inno 6.3+ requirement (L1).
- Silent **per-user** install (HKCU, no admin): installs `tara.exe` and the OFL licences
  to `{app}\licenses`, creates the Start-menu shortcut, and does **not** create the
  startup shortcut (start-with-Windows OFF by default).
- Silent **uninstall** removes the install dir, `tara.exe`, the licences, the Start-menu
  shortcut and the HKCU uninstall key — nothing left behind.
- Replaces a running copy via the Windows **Restart Manager** (`CloseApplications=yes`,
  `CloseApplicationsFilter=tara.exe`, `RestartApplications=no`) — only a process holding
  this install dir's files is asked to close, gracefully, never force-killed. **No
  `taskkill`.** Verified: with the CEO's installed Tara *and* Dev 1's debug Tara both
  running from other paths, a test install+uninstall (separate AppId / dir) left both
  processes alone.

## Still unverified / open items

1. **Real exe not built** — a stub stood in for `tara.exe` (real Skia build skipped to
   save disk), so no app launch / Explorer-icon / embedded-font check.
2. **Default path** `{autopf}` → `%LOCALAPPDATA%\Programs\Tara` wasn't exercised (the
   test used a `/DIR` override); relied on Inno's docs.
3. **MIT license page** display wasn't seen (silent install skips the wizard UI); the
   `LicenseFile` directive itself compiles fine.
4. **Code signing / SmartScreen**: the exe and setup are unsigned, so Windows
   SmartScreen will warn on first run. Out of scope for this spike (brief said do
   not sign).
5. **Fonts — confirmed from source** (not run-verified): `ui/app.slint` embeds the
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
6. **Reconcile with the existing script** — `origin/widgets-installer` already has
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

## Third-party licences

`THIRD-PARTY-LICENSES.txt` (repo root) lists every **shipped** Rust crate grouped by
SPDX licence, generated from `cargo metadata` (Windows target, runtime deps only —
build/dev-only crates excluded). The installer copies it to `{app}\licenses` next to
the font OFL texts; Dev 1 surfaces all of `{app}\licenses` in an About/Licences screen.

**Flag for the CEO — Slint is not permissive.** `slint` and its `i-slint-*` crates are
`GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`.
One must be chosen before distributing: **GPL-3.0** would require Tara's own source to be
GPL-3.0; the **Slint Royalty-free 2.0 / commercial** terms carry their own conditions.
Every other shipped crate is permissive (MIT / Apache-2.0 / BSD / Zlib / ISC /
Unicode-3.0 / …); no crate has an undeclared licence.

The file lists SPDX identifiers, **not** full per-crate texts/copyright lines. A complete
release manifest should be generated with **cargo-about** (not installed here — building
it would risk the disk budget) when disk allows.
