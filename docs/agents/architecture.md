# Architecture

`src/main.rs` starts the eframe app; `src/lib.rs` exposes the modules to tests.

| Module | Responsibility |
| --- | --- |
| `app/` | egui state and screens: `state.rs` (state, picking), `sampling.rs` (worker events, start/stop, preset switch), `sessions.rs`, `outputs.rs` (save, overlay, text file), `ui_*.rs` (one screen area each), `helpers.rs`. `App::logic` runs while minimized, `App::ui` does not: anything that must not stop belongs in `logic` |
| `counter.rs` | Match/re-arm state machine: count when all pickers match within the RGB tolerance; re-arm only when all differ |
| `capture.rs` | Monitor or window capture via `xcap` (window capture uses `PrintWindow` on Windows and works when occluded). Crops to the pickers only where region and screenshot pixels are known to match: Windows, macOS with an integer scale, X11 at scale 1 |
| `capture_worker.rs` | Background capture/sampling thread, off the render loop; one frame per tick for all zones, dropped after sampling. Retries a failing source for 30 s and wakes the UI on each event. `sampling.rs` holds the loop, `runtime.rs` the counters |
| `storage.rs` | Atomic JSON config save in the OS config dir (`%APPDATA%\ShinyCounter\config.json` on Windows), outside the repo; last good copy, damaged-file handling, single-instance lock |
| `types.rs` | Presets, pickers, sessions, journal; history caps applied on load (500 sessions per zone, 10,000 hits per session, 500 journal entries) |
| `server.rs` | `tiny_http` OBS overlay, `127.0.0.1:7878` by default: `/`, `/count`, bounded long-poll `/poll` |
| `update.rs` | GitHub Releases check and verified download into the Downloads folder |
| `i18n.rs` | French/English strings |
| `theme.rs` (`theme/widgets.rs`: shared buttons, dialogs, labels), `os_accent.rs`, `icon.rs` | Dark card theme, OS accent detection, procedural Pokéball icon |

`build.rs` renders the icon at build time: a multi-size ICO embedded in the
Windows executable and a 1024 px PNG used by the macOS release job for `.icns`.
`assets/screenshot.png` is the README screenshot.

Defaults: sampling interval 100 ms, tolerance ±20 RGB (range 0-128).
