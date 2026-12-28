# Shiny Counter

A native, cross-platform desktop counter for **shiny Pokémon hunts**, written
in Rust with [egui](https://github.com/emilk/egui). Pure Rust, single binary,
no Electron, no browser.

<p align="center">
  <img src="assets/screenshot.png" alt="Shiny Counter - interface" width="900">
</p>

---

## Présentation (Français)

### À quoi ça sert

Quand on chasse un shiny - sur Switch, GBA, émulateur, n'importe quel jeu
Pokémon en stream - on enchaîne **des centaines, parfois des milliers de soft
resets**. Tenir le compte à la main est pénible et la lecture OCR de l'écran
est fragile.

Shiny Counter **lit la couleur de pixels précis de ton écran** (1 à 8 pipettes
configurables) et incrémente automatiquement un compteur dès que **toutes les
pipettes matchent simultanément** la "signature" d'une rencontre Pokémon.
Une machine d'état évite que le compteur s'emballe tant que l'image reste à
l'écran : il faut que **toutes les pipettes voient des couleurs différentes**
(retour au noir entre deux rencontres, par exemple) avant de pouvoir compter
de nouveau.

### Fonctionnalités

- **1 à 8 pipettes** posées visuellement sur un screenshot, ou aux coordonnées
- **Tolérance RVB** réglable (+/-0 à +/-128) pour s'adapter aux compressions de stream
- **Compteur** avec +1 / -1 / réinitialisation et réarmement manuel
- **Préréglages** par jeu / Pokémon avec couleur d'accent personnalisable
- **Capture d'écran complet** (multi-moniteur) **ou de fenêtre** (même cachée,
  via `PrintWindow` sur Windows)
- **Historique par session** (chaque cycle Start/Stop) avec durée + paginé
- **Journal de notes** paginé, suppression et restauration de compteur
- **Overlay HTTP** pour OBS : ajoute `http://127.0.0.1:7878/` en Browser
  Source pour afficher le compteur sur la diffusion
- **Français / Anglais**, modifiable en direct dans les paramètres
- **Couleur d'accent** détectée automatiquement (couleur Windows / macOS)
- **Sauvegarde automatique** atomique, avec reprise de la dernière copie saine si
  le fichier est abîmé
- **Plusieurs zones** par préréglage, chacune avec ses pipettes et son compteur
- **Sortie fichier** : le compteur dans un fichier texte, pour une source Texte OBS

### Installation

#### Téléchargement direct (recommandé)

Récupère le binaire pour ta plateforme depuis la
[page des Releases](https://github.com/DylanBricar/ShinyCounter/releases/latest) :

| Plateforme        | Fichier                                         |
| ----------------- | ----------------------------------------------- |
| Windows x86_64    | `ShinyCounter-<version>-windows-x86_64.exe`     |
| macOS Apple Silicon | `ShinyCounter-<version>-macos-aarch64.dmg`    |
| macOS Intel       | `ShinyCounter-<version>-macos-x86_64.dmg`       |
| Linux x86_64      | `ShinyCounter-<version>-linux-x86_64.tar.gz`    |
| Linux aarch64     | `ShinyCounter-<version>-linux-aarch64.tar.gz`   |

**Mise à jour depuis la 0.1.12 :** ferme l'ancienne version avant d'ouvrir la
nouvelle. L'ancienne ne sait pas qu'une autre fenêtre est ouverte et réécrit ses
réglages en se fermant, ce qui effacerait ce que la nouvelle a compté.

#### Compiler depuis les sources

```bash
git clone https://github.com/DylanBricar/ShinyCounter.git
cd ShinyCounter
cargo build --release
./target/release/shiny_counter      # Linux / macOS
./target/release/shiny_counter.exe  # Windows
```

Dépendances Linux (X11 + Wayland) :

```bash
sudo apt install libxkbcommon-dev libgtk-3-dev libxcb1-dev libx11-dev \
  libxrandr-dev libxinerama-dev libxcursor-dev libxi-dev libwayland-dev \
  libgl1-mesa-dev libegl-dev libgbm-dev libdrm-dev libfontconfig1-dev \
  libpipewire-0.3-dev libdbus-1-dev libclang-dev clang pkg-config
```

### Comment ça marche

1. Lance Shiny Counter. Choisis la **Source** (ton moniteur, ou la fenêtre du
   jeu / de l'émulateur).
2. Clique **Choisir à l'écran** : l'app capture la source et te laisse cliquer
   sur le screenshot pour placer chaque pipette (3 par défaut). Chaque clic
   échantillonne la couleur du pixel cible.
3. Clique **Valider** : les pipettes sont posées, leurs couleurs cibles
   enregistrées dans le préréglage actif.
4. Ajuste **Intervalle** (durée entre deux échantillonnages, défaut 100 ms) et
   **Tolérance +/-RVB** (défaut 20).
5. Clique **Démarrer la surveillance**. Le compteur s'incrémente dès qu'une
   rencontre est détectée.
6. Pour OBS : active le **Serveur HTTP** et ajoute
   `http://127.0.0.1:7878/` comme Browser Source.

### Où sont stockées les données

Une configuration JSON, écrite de manière atomique :

| OS      | Emplacement                                                          |
| ------- | -------------------------------------------------------------------- |
| Windows | `%APPDATA%\ShinyCounter\config.json`                                 |
| macOS   | `~/Library/Application Support/ShinyCounter/config.json`             |
| Linux   | `$XDG_CONFIG_HOME/ShinyCounter/config.json` (ou `~/.config/...`)     |

Le fichier contient tes préréglages, l'historique des sessions et le journal.
Tu peux le sauvegarder ou le déplacer entre machines. Pour repartir à zéro,
ferme l'application puis supprime `config.json` et `config.previous.json`.

À côté, l'application garde `config.previous.json` (copie du dernier démarrage
réussi, reprise si le fichier principal est abîmé ou absent), `instance.lock` (une seule
fenêtre à la fois) et, en cas de fichier abîmé, sa copie
`config.json.invalid-<date>.bak`. La sortie fichier écrit seulement là où tu
l'as choisi.

### Réseau et autorisations

Au démarrage, l'application demande à GitHub s'il existe une version plus
récente ; un téléchargement ne part que si tu le demandes ou si tu as coché
l'option. Rien d'autre n'est envoyé, il n'y a ni compte ni statistiques, et
l'overlay n'est joignable que depuis ton ordinateur. Sur macOS, autorise Shiny
Counter dans Réglages Système > Confidentialité et sécurité > Enregistrement de
l'écran, sinon les pipettes ne voient pas les autres fenêtres.

---

## Overview (English)

### What it does

When hunting a shiny Pokémon - on Switch, GBA, an emulator, anything you
stream - you run **hundreds, sometimes thousands of soft resets**. Counting
manually is painful, and OCR on the screen is brittle.

Shiny Counter **reads the colour of a few pixels on your screen** (1 to 8
configurable pickers) and bumps an encounter counter every time **all pickers
match** the configured signature simultaneously. A small state machine keeps
the counter sane: it can only fire again once **every picker has read a
different colour** (i.e. the encounter screen has gone away).

### Features

- 1 to 8 pickers, placed visually on a screenshot or by raw coordinates
- RGB tolerance (+/-0 to +/-128) to handle stream compression artifacts
- Counter with +1 / -1 / reset and manual rearm
- Per-game / per-Pokémon presets with a custom accent colour
- Capture from a **monitor** or any **window** (even occluded - uses
  `PrintWindow` on Windows)
- History grouped by **session** (each Start/Stop cycle) with duration and
  pagination
- Paginated note journal, with per-entry delete and counter restore
- Built-in **HTTP overlay** for OBS: drop
  `http://127.0.0.1:7878/` into a Browser Source to display the count
- French / English UI, picked from settings
- Accent colour auto-detected from your OS (Windows / macOS)
- Atomic JSON config save, restored from the last good copy if damaged
- Several **zones** per preset, each with its own pickers and counter
- **File output**: the count in a text file, for an OBS Text source

### Install

Grab the latest pre-built binary from
[Releases](https://github.com/DylanBricar/ShinyCounter/releases/latest), or
build from source:

```bash
git clone https://github.com/DylanBricar/ShinyCounter.git
cd ShinyCounter
cargo build --release
```

Linux build deps:

```bash
sudo apt install libxkbcommon-dev libgtk-3-dev libxcb1-dev libx11-dev \
  libxrandr-dev libxinerama-dev libxcursor-dev libxi-dev libwayland-dev \
  libgl1-mesa-dev libegl-dev libgbm-dev libdrm-dev libfontconfig1-dev \
  libpipewire-0.3-dev libdbus-1-dev libclang-dev clang pkg-config
```

**Updating from 0.1.12:** close the old version before opening the new one. The
old one cannot tell that another window is open and rewrites its settings when
it closes, which would erase what the new one has counted.

### How to use

1. Launch Shiny Counter. Pick a **Source** (your monitor, or the game window).
2. Click **Pick on screen**: the app captures the source, then lets you
   click the screenshot to place each picker (3 by default). Each click samples the colour of that
   pixel.
3. Click **Apply**: the pickers are stored on the active preset.
4. Tune the **Interval** (sampling cadence, default 100 ms) and **Tolerance
   +/-RGB** (default 20).
5. Click **Start watching**. The counter bumps whenever an encounter is
   detected.
6. For OBS: enable the **HTTP Server**, then add
   `http://127.0.0.1:7878/` as a Browser Source.

### Where data lives

A JSON config file, written atomically:

| OS      | Path                                                                  |
| ------- | --------------------------------------------------------------------- |
| Windows | `%APPDATA%\ShinyCounter\config.json`                                  |
| macOS   | `~/Library/Application Support/ShinyCounter/config.json`              |
| Linux   | `$XDG_CONFIG_HOME/ShinyCounter/config.json` (or `~/.config/...`)      |

Holds your presets, session history and journal. Copy it between machines or
back it up. To start fresh, close the app, then delete both `config.json` and
`config.previous.json`.

Next to it, the app keeps `config.previous.json` (copy of the last successful
launch, restored if the main file is damaged or missing), `instance.lock` (one window at a
time) and, for a damaged file, its copy `config.json.invalid-<date>.bak`. File
output only writes where you chose.

### Network and permissions

At launch the app asks GitHub whether a newer version exists; a download only
starts if you ask for it or ticked the option. Nothing else is sent, there is no
account or analytics, and the overlay is reachable only from your computer. On
macOS, allow Shiny Counter in System Settings > Privacy & Security > Screen
Recording, otherwise the pickers cannot see other windows.

---

## Technical notes

- **Sampling cost** is O(total configured pickers) per tick. The app captures
  one frame for every zone, samples the configured pixels, then drops the frame.
  Memory footprint therefore stays bounded even after hours.
- **Background HTTP** keeps immediate endpoints responsive while bounded
  long-poll handlers wait for counter changes; all server threads are stopped
  cleanly on shutdown.
- History caps, applied at launch: 500 sessions per zone, 10 000 hits per session, 500 entries
  in the journal - older entries are dropped automatically.
- Counter, capture-worker synchronization, update integrity, storage and HTTP
  behavior are covered by unit and integration tests (`cargo test`).
- CI runs strict Clippy and the full test suite on Linux, Windows and macOS, plus
  formatting, a 30% line-coverage floor and a RustSec audit on Linux, for every
  PR, every push to `main` and weekly.
- Release builds use `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"`
  and `panic = "abort"` for the smallest, fastest binary.

## Build & release pipeline

Releases start automatically when a new package version in `Cargo.toml` reaches
`main`. The [release workflow](.github/workflows/release.yml) can also be started
manually as a recovery path. If the version tag already exists, the workflow
finishes successfully without publishing a duplicate:

1. Validates the exact commit with formatting, Clippy, tests and RustSec.
2. Rejects an invalid package version and skips an already published version.
3. Generates a Conventional-Commits style changelog.
4. Builds matrix targets (Linux x86_64 / aarch64, Windows x86_64, macOS
   x86_64 / Apple Silicon).
5. Packages a `.tar.gz` / `.exe` / `.dmg` per platform.
6. Generates `SHA256SUMS` and GitHub build-provenance attestations.
7. Creates the tag only after every build succeeds, uploads all assets, then
   publishes the release. A failed publication cleans up its draft and tag.

The in-app updater accepts only assets from this repository, enforces the size
reported by GitHub and verifies the release-provided SHA-256 digest before a
download is exposed to the user.

Release provenance can additionally be checked with
`gh attestation verify <asset> --repo DylanBricar/ShinyCounter` and file hashes
can be compared against the published `SHA256SUMS` manifest.

## License

[MIT](LICENSE) DylanBricar.

Pokémon is a trademark of Nintendo / Game Freak. This project is unaffiliated
and provided for the streaming / speedrun community.
