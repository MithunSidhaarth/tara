# Licence option B — MIT + Slint Royalty-Free 2.0

Tara's own code stays **MIT**; Slint is used under its **Royalty-Free License 2.0**,
so there is no copyleft on Tara's source. In exchange, Slint requires attribution.

## Apply (~10 min, plus a small Dev 1 + site task)

1. Repo-root `LICENSE`: **no change** (keep MIT).
2. Installer: point the licence page at this folder's combined text — in
   `installer/tara.iss` change
   `LicenseFile=..\LICENSE`  ->  `LicenseFile=installer\licence-B\installer-licence-page.txt`
   (shows MIT + the Slint royalty-free notice during install). Also ship the Slint
   terms: add one line to `[Files]` —
   `Source: "installer\licence-B\Slint-Royalty-free-2.0.md"; DestDir: "{app}\licenses"; Flags: ignoreversion`
3. Dev 1: add the AboutSlint widget to Tara's About screen — see `about-screen.txt`
   (Slint §2(a)).
4. Site (Dev 3): add the "Made with Slint" badge to the download page (Slint §2(b)).
5. README: add the block from `README-line.md`.
6. `THIRD-PARTY-LICENSES.txt`: replace the `[CONFIRM]` Slint line with
   "Tara's code is MIT; Slint is used under the Slint Royalty-Free License 2.0;
   attribution shown via AboutSlint in-app and the Made-with-Slint badge on the
   download page."
