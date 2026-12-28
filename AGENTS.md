# Shiny Counter

Native cross-platform desktop counter for shiny Pokémon hunts, in Rust 2021
with eframe/egui (single binary, no browser). It samples 1 to 8 on-screen pixels
and counts an encounter when every picker matches its colour signature. MIT,
public repository `DylanBricar/ShinyCounter`.

## Commands

| Task | Command |
| --- | --- |
| Build | `cargo build --release --locked` |
| Run (dev) | `cargo run` |
| Format check | `cargo fmt --all -- --check` |
| Lint (strict) | `cargo clippy --all-targets --all-features --locked -- -D warnings` |
| Tests | `cargo test --all-targets --all-features --locked` |
| Coverage floor (CI, Linux) | `cargo llvm-cov --all-targets --all-features --locked --fail-under-lines 30` |
| MSRV check | `cargo +1.95.0 check --all-targets --all-features --locked` |
| Advisories | `cargo audit` |

CI pins Rust 1.98.0; `rust-version` (MSRV) is 1.95.

## Critical rules

- Bumping `version` in `Cargo.toml` on `main` triggers the public release
  workflow (tag, multi-platform builds, GitHub Release). Change it only when a
  release is explicitly requested.
- `main` may be protected on GitHub (a past direct push was refused: PR, linear
  history and four required checks). If a push is rejected, report it; never
  change protection settings.
- The counter must never multiply encounters on a still frame: it fires only
  when all pickers match and re-arms only after all pickers differ. The armed
  state is saved per zone and survives stop, start and restart.
- Never save over a config that could not be read, and never run two instances on
  the same config directory. Tests must not touch the real config: build the app
  with `ShinyApp::with_config`, and run a local binary with `HOME` overridden.
- The OBS overlay server binds `127.0.0.1` only and rejects non-local `Host`
  headers; keep it loopback-only.
- The updater accepts only this repository's release assets, enforces the
  declared size (max 256 MiB) and verifies the SHA-256 digest before exposing a
  download. Never weaken these checks.
- Do not remove a capture/portal dependency just to silence a RustSec
  maintenance warning.
- A local build does not replace the installed binary; do not restart the
  user's running app.

## Where to look

| Topic | File | Read when |
| --- | --- | --- |
| Shared engineering baseline | [docs/agents/engineering-standards.md](docs/agents/engineering-standards.md) | Any code change |
| Architecture | [docs/agents/architecture.md](docs/agents/architecture.md) | Finding modules, data flow, storage |
| Testing and CI | [docs/agents/testing.md](docs/agents/testing.md) | Running or adding tests, CI matrix |
| Release and operations | [docs/agents/operations.md](docs/agents/operations.md) | Versions, release workflow, Dependabot |
| Security | [docs/agents/security.md](docs/agents/security.md) | Overlay server, updater, dependencies |
| Known debt | [docs/agents/known-debt.md](docs/agents/known-debt.md) | Before editing a large file |
| User guide (FR/EN) | [README.md](README.md) | User-facing behavior and release pipeline |
| Handoff notes (FR) | [recap.md](recap.md) | Resuming previous maintenance work |
