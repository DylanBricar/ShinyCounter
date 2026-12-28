# Security

- Overlay server (`src/server.rs`): binds `Ipv4Addr::LOCALHOST` only, answers
  only requests whose `Host` is `localhost` or a loopback IP (DNS-rebinding
  guard), bounds long-poll handlers and stops all threads on shutdown. Keep new
  endpoints read-only and local.
- Updater (`src/update.rs`): reads `releases/latest` of
  `DylanBricar/ShinyCounter`; accepts only asset URLs under this repository's
  `releases/download/` prefix, sizes from 1 byte to 256 MiB, and a release
  SHA-256 digest that must match the downloaded bytes before the file is
  exposed. Asset file names are sanitized. Requests are HTTPS only (`rustls`), and
  only release pages of this repository can be opened.
- `webbrowser` is built with its `hardened` feature.
- No secrets are needed or stored; the config file holds presets and history.
- Run `cargo audit` on dependency changes. Three maintenance warnings
  (`zbus_names`, `zvariant`, `zvariant_derive`) were known and come from the
  capture/portal stack.
