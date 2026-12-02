# Known debt

## Authored files above 400 lines

| Lines | File |
| ---: | --- |
| 980 | `src/app/state.rs` |
| 922 | `src/capture_worker.rs` |
| 687 | `src/update.rs` (about a third is tests) |
| 674 | `src/server.rs` (includes inline overlay HTML and tests) |
| 519 | `src/i18n.rs` (string tables) |
| 471 | `src/app/ui_counter.rs` |
| 455 | `src/app/ui_dialogs.rs` |
| 412 | `src/types.rs` |

Moving inline `#[cfg(test)]` modules to sibling files and the overlay HTML to an
`include_str!` asset would bring several of these under the limit.

## Test gaps

- `app/ui_*.rs` screens, `capture.rs`, `theme.rs` and `os_accent.rs` have no
  automated tests; the CI coverage floor is only 30 % of lines.
- Manual qualification of the eframe 0.37 UI, real capture and the OBS overlay
  on each platform is still pending.
