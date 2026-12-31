# Contributing to Tara

Thanks for helping. This is written for newer contributors; ask if anything is unclear.

## Build and test (Windows)
1. Install Rust from https://rustup.rs (default MSVC toolchain; it will offer the Visual Studio C++ build tools).
2. `cargo test --release` runs the tests. Run it before every PR.
3. `cargo run --release` builds and starts Tara.
4. `cargo fmt` and `cargo clippy` are welcome before you push.

The code is Rust with the Slint UI toolkit (`ui/app.slint` is the interface; `src/main.rs` is start-up and wiring; `src/platform/windows.rs` is the Windows-specific part).

## Open a pull request
1. Fork the repo (or, if you have write access, make a branch). Name it for what it does: `fix/search-empty-input`.
2. Make one small change per PR. Small PRs get reviewed faster.
3. Push your branch and open a PR **into `main`**. Say what changed and why, and how you tested it (Windows version, what you clicked).
4. Someone reviews it. Fix what they ask in new commits; do not rewrite history on a branch under review.

## Rules
- **Never push straight to `main`, and never force-push** (`--force`, `-f`). `main` is protected by habit and by review. If you think you need a force-push, ask first.
- **No secrets**: no tokens, keys, `.env` files, or personal data (account names, emails) in code, screenshots, or test data.
- **No networking.** Tara has no networking code on purpose, and CI fails if a networking crate or socket API appears. Please don't add one. If you think a feature needs it, open an issue first.
- **Honest wording.** In docs and UI text, say only what the code does. No "safe", "free", "fast" or "never" unless it is measured or proven. Say "untested" when something is untested.
- Anything that runs another program or opens a link (see `src/handoff.rs`) must pass typed text as data, one argument at a time, never through a shell, and only for http/https.
- Keep it readable: short functions, a comment saying why, a test for logic with branches.
- New dependencies need a reason in the PR and a licence we can ship (see `THIRD-PARTY-LICENSES.txt`).

## Licence
Tara is MIT. By contributing you agree your change is under the same licence.
