# Testing and CI

- Unit tests live next to the code (`#[cfg(test)]` modules) for counter,
  storage, server, updater and capture-worker synchronization;
  `app/tests.rs` covers the window state, dialogs and accessible names;
  `tests/counter_flow.rs` covers counter journeys through the library API.
- Server tests bind ephemeral local ports (`CounterServer::start(0)`), never a
  fixed port or a non-loopback address.
- Updater tests use local data only: no network download in tests.
- Local source checks do not prove manual capture, dialogs, OBS overlay or
  other platforms; say which of these were not exercised.

## CI (`.github/workflows/ci.yml`)

On every PR, push to `main`, manual dispatch and weekly (Monday) schedule:

- Matrix Ubuntu 24.04, Windows, macOS with Rust 1.98.0: strict Clippy and tests.
- Linux only: `cargo fmt --check`, tests under `cargo llvm-cov` with a 30 %
  line floor, and the RustSec audit (`cargo audit`, installed prebuilt; it
  needs no write permission, so scheduled runs cannot fail on reporting).
- `msrv` job: `cargo check` with Rust 1.95.0.

Distinguish local results from the CI run of the exact pushed SHA before
claiming the matrix passed.
