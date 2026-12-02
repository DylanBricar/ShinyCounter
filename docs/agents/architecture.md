# Architecture

`src/main.rs` starts the eframe app; `src/lib.rs` exposes the modules to tests.

| Module | Responsibility |
| --- | --- |
| `app/` | egui state and screens: `state.rs` (app state, actions), `ui_main.rs`, `ui_counter.rs`, `ui_picker.rs` (place pickers on a screenshot), `ui_history.rs`, `ui_settings.rs`, `ui_dialogs.rs`, `helpers.rs` |
| `counter.rs` | Match/re-arm state machine: count when all pickers match within the RGB tolerance; re-arm only when all differ |
| `capture.rs` | Monitor or window capture via `xcap` (window capture uses `PrintWindow` on Windows and works when occluded) |
| `capture_worker.rs` | Background capture/sampling thread, off the render loop; one frame per zone per tick, dropped after sampling |
| `storage.rs` | Atomic JSON config save in the OS config dir (`%APPDATA%\ShinyCounter\config.json` on Windows), outside the repo |
| `types.rs` | Presets, pickers, sessions, journal; history caps (500 sessions per preset, 10,000 hits per session, 500 journal entries) |
| `server.rs` | `tiny_http` OBS overlay, `127.0.0.1:7878` by default: `/`, `/count`, bounded long-poll `/poll` |
| `update.rs` | GitHub Releases check and verified download into the Downloads folder |
| `i18n.rs` | French/English strings |
| `theme.rs`, `os_accent.rs`, `icon.rs` | Dark card theme, OS accent detection, procedural Pokéball icon |

`build.rs` renders the icon at build time: a multi-size ICO embedded in the
Windows executable and a 1024 px PNG used by the macOS release job for `.icns`.
`assets/screenshot.png` is the README screenshot.

Defaults: sampling interval 100 ms, tolerance ±20 RGB (range 0-128).
