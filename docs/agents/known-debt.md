# Known debt

No authored file exceeds 400 lines.

## Test gaps

- `app/tests.rs` drives the window state and its accessibility tree without a
  screen. Real capture, file dialogs, the OBS overlay in OBS, and the eframe 0.38
  window on Windows and Linux are not covered: check them by hand before a
  release.
- Cropped capture on Retina displays is covered by coordinate tests and a size
  check that falls back to the full frame, not by a real screenshot comparison.
- The CI coverage floor is only 30 % of lines.

## Product limits

- Dark theme only.
- After a restart a window source is found again by its title: two windows with
  the same title can be confused.
- History older than the caps in `types.rs` is dropped when the app starts.
- macOS gives no error when Screen Recording is refused: the pickers then see
  only the wallpaper.
