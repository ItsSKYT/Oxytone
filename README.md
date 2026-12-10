<p align="center">
  <a href="https://github.com/ItsSKYT/rustify/releases/latest"><img src=".github/readme/banner.webp" alt="Rustify: a lightweight Spotify client" width="100%"></a>
</p>

<p align="center">
  <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-f0743b?style=for-the-badge&logo=rust&logoColor=white&labelColor=0a0a0a">
  <img alt="Release" src="https://img.shields.io/github/v/release/ItsSKYT/rustify?label=Release&style=for-the-badge&logo=github&logoColor=white&labelColor=0a0a0a&color=f0743b">
  <img alt="CI" src="https://img.shields.io/github/actions/workflow/status/ItsSKYT/rustify/ci.yml?branch=main&label=CI&style=for-the-badge&logo=githubactions&logoColor=white&labelColor=0a0a0a&color=f0743b">
  <img alt="License" src="https://img.shields.io/badge/License-GPL--3.0-f0743b?style=for-the-badge&logo=gnu&logoColor=white&labelColor=0a0a0a">
</p>

<p align="center">
  <a href="README.pl.md"><b>Polski</b></a> ·
  <a href="https://github.com/ItsSKYT/rustify/releases/latest"><b>Download</b></a> ·
  <a href="#features"><b>Features</b></a> ·
  <a href="#getting-started"><b>Getting started</b></a> ·
  <a href="#keyboard-shortcuts"><b>Shortcuts</b></a> ·
  <a href="#troubleshooting"><b>Troubleshooting</b></a>
</p>

---

**Rustify** is a lightweight Spotify desktop client written in Rust + [GPUI](https://www.gpui.rs/). Same music, same library, a fraction of the memory.

> [!NOTE]
> Early preview. You need **Spotify Premium** and Spotify's own **Soloist** player ([how to get it](#2-get-soloist)).

<p align="center">
  <img src="docs/screenshot.png" alt="Rustify" width="100%"><br>
  <sub>Illustrative mockup with sample content.</sub>
</p>

## Why?

The official Spotify desktop app is a full Chromium browser in disguise and easily sits at
**~400 MB of RAM** just to play music in the background.

Rustify is a native app: a GPU-rendered UI (GPUI, the framework behind the Zed editor) on top
of a small, hand-written Rust core that talks to Spotify over plain HTTPS. Audio is played by
**Spotify Soloist**, Spotify's own official headless player.

| | Official app | Rustify |
|---|---|---|
| UI process | ~400 MB | **~115 MB** |
| Audio player | built in | Spotify Soloist, **~60 MB** |
| App binary | — | **~10 MB** (+ Soloist) |

<sub>Measured on one Windows 11 machine with a library of ~170 playlists, home page loaded. Your numbers will differ.</sub>

## Features

<table>
<tr>
<td width="50%" valign="top">

### Listening

- Playback through Spotify Soloist (official, Premium quality)
- Play / pause / seek / next / previous, volume with mute
- Shuffle, repeat (all / one), queue with "add to queue" and jump-to
- **AI DJ** — Spotify's DJ with its voice introductions, played by Spotify's own player
- **Smart shuffle** — mixes recommendations that fit the playlist into the queue (marked with ✨)
- Track radio and **autoplay** — when your queue ends, similar music keeps playing
- **Spotify Connect devices** — see your devices and move playback between them
- **Picks up where you left off** — the last song (also from your phone) is ready, paused, at start-up;
  "Listen here" takes over what is playing on another device
- Global **media keys** (Windows) / **MPRIS** with now-playing info (Linux) and keyboard shortcuts
- Synced **lyrics** with the current line highlighted (click a line to seek)
- Podcasts: show pages and episodes

</td>
<td width="50%" valign="top">

### Your library

- Liked Songs, playlists, saved albums, followed artists, saved podcasts
- Filled hearts for liked tracks and a check mark for tracks already in your playlists
- Playlist editing: create, rename, delete, add / remove tracks, **drag & drop to reorder**
- Filter and sort inside a playlist, recent searches
- Friend activity panel
- Remembers window size and position

### Browsing

- Home with recently played, your albums, artists and playlists
- Search for tracks, albums, artists (+ playlists and podcasts when available)
- Artist pages with popular tracks, albums, singles, "fans also like" and biography
- Album pages, header colors taken from the cover art
- Smooth page, panel, menu and toast animations (only while animating, no idle CPU)
- Interface in **English, Polski, Deutsch and Español** (follows your Windows language, switchable in Settings)

</td>
</tr>
</table>

## How it works

```mermaid
flowchart LR
    UI["GPUI interface<br/>ui.rs"] <--> B["Backend<br/>core.rs, internal.rs"]
    B <-- "HTTPS" --> A["Spotify<br/>internal API"]
    B <-- "WebSocket, 127.0.0.1" --> S["Spotify Soloist<br/>plays the audio"]

    classDef main fill:#f0743b,stroke:#f0743b,color:#0a0a0a
    classDef spare fill:#2a1208,stroke:#f0743b,color:#ffffff
    class UI,B main
    class A,S spare
```

| Module | What it does |
|---|---|
| `core.rs` | OAuth 2.0 + PKCE login, token refresh, HTTPS client (6 parallel requests max, retries, back-off) |
| `internal.rs` | Library, playlists, albums, artists, podcasts, search, radio, lyrics, playlist editing |
| `collection.rs` | Liked Songs, saved albums, followed artists |
| `soloist.rs` | Starts Soloist and drives it over a local WebSocket |

- **No librespot at runtime.** Rustify has its own small core. Only the protobuf schemas
  are reused (vendored from librespot under MIT, compiled at build time).
- **No permanent connection** to Spotify's access points. Everything is plain HTTPS, so the
  core idles at near-zero CPU.
- **No audio decoding or decryption in Rustify.** Soloist does the playback.

## Requirements

| | Supported |
|---|---|
| Windows | 10 / 11, x64 |
| Linux | x64 and ARM64 (X11 or Wayland, Vulkan-capable GPU driver) |
| macOS | 13+ on Apple Silicon (Soloist is Apple Silicon only) |

- A **Spotify Premium** account (Soloist requires it)
- A **Spotify Soloist** build and your personal **Soloist API key**, both from
  [developer.spotify.com/documentation/soloist](https://developer.spotify.com/documentation/soloist)
  (free with a Premium account; builds expire after 90 days)

## Getting started

### 1. Install

**Download** the package for your system from the [Releases](../../releases) page:

| System | File | How to install |
|---|---|---|
| Windows | `Rustify-windows-x64.zip` | Unzip anywhere and run `rustify.exe`. |
| Linux | `Rustify-linux-x64.tar.gz` / `-arm64` | Unpack and run `./install.sh` (installs to `~/.local`, adds a menu entry), or just run `./rustify`. |
| macOS | `Rustify-macos-arm64.zip` | Run `brew install --cask itsskyt/tap/rustify`, or unzip and move **Rustify.app** to Applications. The app is not notarized: the first time, right-click → **Open** (or run `xattr -dr com.apple.quarantine /Applications/Rustify.app`). |

**Or build it yourself** with a recent stable Rust toolchain:

```sh
git clone https://github.com/ItsSKYT/rustify.git
cd rustify
cargo build --release      # → target/release/rustify(.exe)
```

On Linux you also need the GPUI build dependencies, e.g. on Debian/Ubuntu:

```sh
sudo apt install pkg-config libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libvulkan-dev libfontconfig-dev libfreetype-dev libx11-xcb-dev libxcb1-dev libzstd-dev
```

Every push is built and tested on all three systems by GitHub Actions, and pushing a tag
like `v0.1.0` publishes a draft release with ready-made packages.

### 2. Get Soloist

1. Log in at [developer.spotify.com](https://developer.spotify.com/documentation/soloist/tutorials/getting-started)
   and generate a **Soloist API key**.
2. Download `soloist_release_windows_x86_64.zip`
   ([downloads page](https://developer.spotify.com/documentation/soloist/reference/downloads-and-updates)).
3. Extract it into Rustify's Soloist folder (or anywhere else, and point Rustify to it in Settings):

   | System | Put `soloist` / `soloist.exe` into |
   |---|---|
   | Windows | `%LOCALAPPDATA%\rustify\soloist\` |
   | Linux | `~/.cache/rustify/soloist/` |
   | macOS | `~/Library/Caches/rustify/soloist/` (then run `xattr -d com.apple.quarantine soloist` on it) |

> [!IMPORTANT]
> Soloist binaries and API keys are personal. Spotify does not allow redistributing them,
> so Rustify never ships Soloist.

### 3. First run

1. Start Rustify and click **Log in with Spotify**. Your browser opens the normal
   Spotify login page, and Rustify receives the result on `127.0.0.1:8898`.
2. Open **Settings** (⚙️). Under **Playback (Soloist)**, point Rustify at the Soloist program
   (**Choose file…** or **Detect automatically**), paste your API key (**Paste**) and press
   **Save and restart the player**. The status badge turns green (**Ready**) when it works;
   otherwise the reason is shown right there. Settings also has the cache size
   (300 MB – 5 GB), the interface language, your account and the data folder.
3. **Pair once:** open Spotify on your phone or PC on the same network, tap the
   devices icon and choose **"Rustify"**. Soloist remembers the session from then on.

That's it. Click any track and it plays.

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Space` | Play / pause |
| `Ctrl` + `→` / `←` | Next / previous track |
| `Ctrl` + `↑` / `↓` | Volume up / down |
| `Ctrl` + `L` or `Ctrl` + `K` | Focus search |
| `Alt` + `←` | Back |
| `Ctrl` + `Q` | Quit |
| Media keys | Play/pause, next, previous, stop (system-wide on Windows, via MPRIS on Linux) |

Right-click a track for: add to queue, play now, add to playlist, like, go to artist / album,
start radio, remove from playlist, copy link.

## Where your data lives

Everything stays on your machine, in `%LOCALAPPDATA%\rustify\` (Windows),
`~/.cache/rustify/` (Linux) or `~/Library/Caches/rustify/` (macOS):

| File / folder | What |
|---|---|
| `settings.json` | Refresh token, username, volume, Soloist path and **API key**. Treat it as a secret. |
| `rustify.log` | Log of the last run (no tokens, no lyrics) |
| `soloist\` | Your Soloist download |
| `soloist-data\`, `soloist-cache\` | Soloist's paired session and its audio cache (300 MB by default, up to 5 GB in Settings) |

Logging out from Rustify removes the stored refresh token.

## Known limitations

- **No offline downloads.** Spotify's downloaded files are DRM protected; Rustify does not
  and will not circumvent that.
- **Spotify Connect:** you can see your devices and move playback, but not change another
  device's volume from Rustify. Audio output device, crossfade and sound quality are not
  configurable (Soloist does not expose them).
- **Smart shuffle** is Rustify's own (Soloist cannot switch Spotify's). It works on lists Rustify
  plays itself; while the DJ or another device drives playback, shuffle is Spotify's normal one.
- **macOS:** no media-key / Now Playing integration yet, and only Apple Silicon Macs
  (Soloist has no Intel build). The app is ad-hoc signed but not notarized.
- **Linux:** needs a GPU driver with Vulkan (GPUI renders with Vulkan).
- Podcast and playlist results in search use Spotify's public Web API, which is often
  rate-limited for this kind of client. When it refuses, those shelves are just hidden.
- The first login of a brand new account reads your username from the Web API once and may
  take up to a minute if it is busy.
- Soloist builds expire after 90 days. Rustify tells you when to download a new one.

## Troubleshooting

| Problem | Fix |
|---|---|
| "Not paired" status / "Pair once…" banner does not go away | Choose **Rustify** in the Spotify devices list on another device in the **same network**. If it is not listed, allow `soloist.exe` through Windows Firewall (private networks). |
| "The Soloist build has expired" | Download a fresh Soloist build (every 90 days). |
| Nothing plays, no banner | Open Settings: it shows why the player is not running (missing key, file not found…). |
| Port 8898 busy at login | Close other apps that log in to Spotify through a browser and retry. |
| macOS says the app "is damaged" or "can't be opened" | It is just not notarized: right-click → Open, or `xattr -dr com.apple.quarantine /Applications/Rustify.app`. |
| Linux: window does not open | Make sure a Vulkan driver is installed (e.g. `mesa-vulkan-drivers`). If it crashes with a Wayland error, start it with `RUSTIFY_X11=1 rustify` to use X11 (done automatically under WSL). |
| Anything else | Check `rustify.log` in the data folder above. |

Developers can run `set RUSTIFY_SELFTEST=1` before starting Rustify: it exercises every
internal API call against your account (read-only) and writes the results, counts only, to the log.

<details>
<summary><b>Project layout</b></summary>

<br>

```text
src/
  main.rs        app entry, single-instance guard, window
  ui.rs          the whole GPUI interface
  i18n.rs        translations (en, pl, de, es)
  input.rs       text input widget
  backend.rs     queue, playback engine, commands & events
  core.rs        own Spotify core: OAuth/PKCE, tokens, HTTPS client
  internal.rs    Spotify internal API (metadata, playlists, search, lyrics, …)
  collection.rs  liked songs / saved albums / followed artists service
  api.rs         small public Web API client (fallbacks only)
  soloist.rs     Soloist process + WebSocket control
  mediakeys.rs   media keys (Windows) / MPRIS (Linux)
  platform.rs    OS helpers (locale, file names)
  single.rs      single instance + orphaned Soloist cleanup
  icons.rs       embedded SVG icons
proto/           Spotify protobuf schemas (from librespot, MIT)
assets/          app icon
packaging/       Linux .desktop + install script, macOS Info.plist
.github/         CI and release workflows
```

</details>

## Disclaimer

Rustify is an independent, unofficial project. It is **not affiliated with, endorsed by,
or sponsored by Spotify AB**. "Spotify" is a trademark of Spotify AB.

Rustify signs in with the same public client ID as other open-source Spotify clients and uses
Spotify's **internal, undocumented APIs**. Spotify can change or block them at any time, and
using third-party clients may go against Spotify's Terms of Use. Use it at your own risk.
Rustify never bypasses DRM: audio is played exclusively by Spotify's own Soloist.

## Credits

- [GPUI](https://github.com/zed-industries/zed) by Zed Industries — UI framework (Apache-2.0)
- [librespot](https://github.com/librespot-org/librespot) — protocol research and protobuf schemas (MIT, see `proto/LICENSE-librespot`)
- [Spotify Soloist](https://developer.spotify.com/documentation/soloist) — official headless playback
- Icons based on [Material Design Icons](https://github.com/google/material-design-icons) (Apache-2.0)

## Contributing

Bug reports and pull requests are welcome. New translations are easy to add: every text lives
in `src/i18n.rs` (one row per text, a unit test checks that placeholders match).

## License

Rustify is free software: you can redistribute it and/or modify it under the terms of the
**GNU General Public License v3.0 or later**. See [`LICENSE`](LICENSE).

The vendored protobuf schemas in `proto/` come from librespot and remain under the MIT
license (`proto/LICENSE-librespot`).
