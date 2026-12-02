# Release and operations

## Release workflow (`.github/workflows/release.yml`)

- Triggered when a new `version` in `Cargo.toml` reaches `main`, or manually as
  a recovery path. If tag `v<version>` already exists, it finishes without
  publishing.
- Steps: validate the exact commit (fmt, Clippy, tests, RustSec), reject an
  invalid version, generate a Conventional-Commits changelog, build Linux
  x86_64/aarch64, Windows x86_64 and macOS x86_64/aarch64, package `.tar.gz`,
  `.exe` and `.dmg`, produce `SHA256SUMS` and build-provenance attestations,
  then create the tag only after every build succeeds. A failed publication
  removes its draft and tag.
- Use Conventional Commits: the changelog is generated from them.
- Any `Cargo.toml` change makes the workflow run; with an unchanged version it
  only confirms the existing tag.

## Repository

- The last documented push attempt found `main` protected (PR, linear history,
  four checks: Linux, Windows, macOS, minimum Rust). Report a rejected push
  instead of working around it.
- Dependabot opens weekly cargo and GitHub Actions PRs (Monday,
  Europe/Brussels). Keep `egui` and `eframe` on the same version family.
- GitHub Actions are pinned by commit SHA.
