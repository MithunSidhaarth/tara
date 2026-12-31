# Licence option A — GPL-3.0

Tara ships under the GNU GPL v3.0, using Slint under its **GPL-3.0-only** option.
This is the copyleft route: Tara's own source must stay available under GPL-3.0.

## Apply (~10 min)

1. Replace the repo-root `LICENSE` with `installer/licence-A/LICENSE.txt` (GPL-3.0
   full text). Overwrite `LICENSE` with its contents.
2. Installer: **no change** — `tara.iss` already has `LicenseFile=..\LICENSE`, so the
   GPL text shows on the install page automatically.
3. README: add the block from `README-line.md` under a `## Licence` heading.
4. `THIRD-PARTY-LICENSES.txt`: replace the `[CONFIRM]` Slint line with
   "Tara is distributed under GPL-3.0-only; Slint is used under its GPL-3.0-only option."
5. Nothing else — GPL-3.0 needs no in-app attribution widget.

Note: GPL-3.0 requires offering the complete corresponding source to recipients; the
public GitHub repo satisfies that.
