<p align="center">
  <a href="https://github.com/ItsSKYT/Oxytone/releases/latest"><img src=".github/readme/banner.webp" alt="Oxytone: a lightweight Spotify client" width="100%"></a>
</p>

<p align="center">
  <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-4f46e5?style=for-the-badge&logoColor=white&labelColor=0a0a0a&color=4f46e5&logo=rust">
  <img alt="Release" src="https://img.shields.io/github/v/release/ItsSKYT/Oxytone?label=Release&style=for-the-badge&logoColor=white&labelColor=0a0a0a&color=4f46e5&logo=github">
  <img alt="CI" src="https://img.shields.io/github/actions/workflow/status/ItsSKYT/Oxytone/ci.yml?branch=main&label=CI&style=for-the-badge&logoColor=white&labelColor=0a0a0a&color=4f46e5&logo=githubactions">
  <img alt="License" src="https://img.shields.io/badge/License-GPL--3.0-4f46e5?style=for-the-badge&logoColor=white&labelColor=0a0a0a&color=4f46e5&logo=gnu">
</p>

<p align="center">
  <a href="README.pl.md"><b>Polski</b></a> ·
  <a href="https://github.com/ItsSKYT/Oxytone/releases/latest"><b>Download</b></a> ·
  <a href="#what-it-does"><b>Features</b></a> ·
  <a href="#set-up"><b>Set up</b></a> ·
  <a href="#shortcuts"><b>Shortcuts</b></a> ·
  <a href="docs/troubleshooting.md"><b>Troubleshooting</b></a> ·
  <a href="CHANGELOG.md"><b>Changelog</b></a>
</p>

---

**Oxytone** is a lightweight Spotify desktop client written in Rust and [GPUI](https://www.gpui.rs/). There is no browser inside.

> [!WARNING]
> Oxytone is unofficial and not affiliated with Spotify. It uses Spotify's undocumented APIs, which can
> stop working at any time, and using it may go against Spotify's terms. [Read more](#disclaimer).

<p align="center">
<img src="docs/screenshot.png" alt="Home page with the library on the left and the player with lyrics on the right" width="100%" /><br>
<sub>All screenshots show demo mode (<code>oxytone --demo</code>). The songs, artists and covers are made up.</sub>
</p>

## Why Oxytone

- **It is light.** About 120 MB of memory and one ~28 MB program, measured on one Windows 11 computer in demo mode.
- **It plays by itself.** The built-in engine needs no other program, and works with a free account.
- **It shapes the sound.** Equalizer, effects and output choice are part of the app.
- **It keeps your statistics to itself.** They are counted on your computer and never sent anywhere.

## What it does

### A DJ you can talk to

Type what you are in the mood for, or let the DJ pick. It talks between songs, its words light up as it
speaks, and it keeps the queue filled. You can turn the voice off and keep the music.

<img src="docs/dj.png" alt="The DJ page while the DJ introduces a set" width="100%" />

### Your sound

A 12-band equalizer with presets, a response curve and a live spectrum. Seven effects, from reverb to
underwater. Audio quality from 96 kbps up to lossless FLAC, depending on your account.

<img src="docs/sound.png" alt="The equalizer with the bass preset and a live spectrum" width="100%" />

### Everything from the keyboard

Press `Ctrl` + `K` to run any action or jump to a playlist, artist or song.

<img src="docs/palette.png" alt="The command palette" width="100%" />

### Your listening, counted locally

A calendar, your hours, your streak, and your top songs and artists.

<img src="docs/statistics.png" alt="The statistics page" width="100%" />

### And the rest

| | |
|---|---|
| **Playing** | Synced lyrics (with [LRCLIB](https://lrclib.net) as a fallback), A–B loop, sleep timer, smart shuffle, song radio, autoplay, mini player, media keys |
| **Library** | Liked Songs, playlists with drag-and-drop editing, albums, artists, podcasts, friend activity |
| **Local files** | MP3, FLAC, OGG, WAV and M4A, with `.lrc` lyrics |
| **Look** | Six themes, one of them light, or colours taken from the current cover |
| **Optional** | Discord status with your own application ID, [Spotify Soloist](docs/soloist.md) as a second engine |

## Set up

**1. Download** the file for your system from [Releases](../../releases).

| System | File | Install |
|---|---|---|
| Windows 10 / 11, x64 | `Oxytone-windows-x64.zip` | Unzip and run `oxytone.exe` |
| Linux, x64 / ARM64 | `Oxytone-linux-x64.tar.gz`, `Oxytone-linux-arm64.tar.gz` | Unpack and run `./install.sh`, or just `./oxytone` |
| macOS 13+, Apple Silicon | `Oxytone-macos-arm64.zip` | Move **Oxytone.app** to Applications. It is not notarized, so [macOS will block the first start](docs/troubleshooting.md#starting-the-app) |

**2. Click "Log in with Spotify".** Your browser opens Spotify's own login page.

**3. Click a song.** That is all.

Not ready to log in? `oxytone --demo` shows the whole app with made-up content, without an account or network.

<details>
<summary><b>Build it yourself</b></summary>

You need a recent stable [Rust](https://rustup.rs) toolchain.

```sh
git clone https://github.com/ItsSKYT/Oxytone.git
cd Oxytone
cargo build --release      # target/release/oxytone(.exe)
```

On Debian and Ubuntu, install these first:

```sh
sudo apt install pkg-config libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libvulkan-dev libfontconfig-dev libfreetype-dev libx11-xcb-dev libxcb1-dev libzstd-dev libasound2-dev
```

</details>

## Shortcuts

| Keys | Action |
|---|---|
| `Space` | Play or pause |
| `Ctrl` + `→` / `←` | Next or previous song |
| `Ctrl` + `↑` / `↓` | Volume |
| `Ctrl` + `K` | Command palette |
| `Ctrl` + `L` or `Ctrl` + `F` | Search |
| `Ctrl` + `B` / `Ctrl` + `J` | Show or hide the library / player |
| `Ctrl` + `M` | Mini player |
| `Alt` + `←` | Back |
| `Ctrl` + `Q` | Quit |

Media keys work system-wide on Windows, and through MPRIS on Linux.

## What it does not do

- **No offline downloads** of Spotify music, no gapless playback and no crossfade.
- **No reporting to Spotify.** Songs played with the built-in engine do not count towards your history or Wrapped.
- **No choosing Oxytone as a speaker from your phone**, unless you use [Soloist](docs/soloist.md). A built-in
  receiver exists as an experiment and has not been tested with a real phone.
- **The DJ depends on Spotify.** It works only where Spotify offers it, and typed requests need the built-in engine.
- **No media keys on macOS** and no build for Intel Macs yet.

## Privacy

Oxytone has no telemetry. It talks to Spotify, and to three other places:

| Where | When |
|---|---|
| lrclib.net | A song has no lyrics on Spotify. Sends title, artist, album and length. Can be turned off |
| GitHub | You press "Check for updates" |
| The Discord app on your computer | You entered an application ID |

Everything it saves is in one folder. `settings.json` there holds your login, so do not share it.

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\oxytone\` |
| Linux | `~/.cache/oxytone/` |
| macOS | `~/Library/Caches/oxytone/` |

## More

- [Troubleshooting](docs/troubleshooting.md)
- [Using Spotify Soloist](docs/soloist.md)
- [How it works inside](docs/architecture.md)
- [Contributing](CONTRIBUTING.md): bug reports, translations and code are welcome

## Disclaimer

Oxytone is an independent project. It is **not affiliated with, endorsed by or sponsored by Spotify AB**.
"Spotify" is a trademark of Spotify AB.

It signs in with the same public client ID as other open-source clients and uses Spotify's internal APIs.
Spotify can change or block them, and could act against accounts that use third-party clients. The built-in
engine decrypts streams in order to play them in the app; it is not a download tool. Use it at your own risk.

## Credits

- [Davidonchik/rustify](https://github.com/Davidonchik/rustify) (MIT): origin of the audio crate and the DJ protocol, inspiration for several features
- [librespot](https://github.com/librespot-org/librespot) (MIT): protocol research and protobuf schemas
- [SpotiRip-Lossless](https://github.com/mcbabel/SpotiRip-Lossless) (CC BY-NC-SA 4.0): PlayPlay resources
- [GPUI](https://github.com/zed-industries/zed) (Apache-2.0), [Symphonia](https://github.com/pdeljanov/Symphonia) (MPL-2.0), [cpal](https://github.com/RustAudio/cpal) (Apache-2.0)
- [LRCLIB](https://lrclib.net) for lyrics, [Material Design Icons](https://github.com/google/material-design-icons) (Apache-2.0)
- [Onest](https://fonts.google.com/specimen/Onest) and [Bricolage Grotesque](https://fonts.google.com/specimen/Bricolage+Grotesque) (SIL OFL)

## License

Oxytone's own code is under the [GNU GPL v3.0 or later](LICENSE). Some parts have their own licenses:

| Part | License |
|---|---|
| `crates/oxytone-audio` | [MIT](crates/oxytone-audio/LICENSE) |
| `proto/` | [MIT](proto/LICENSE-librespot) |
| `vendor/symphonia-codec-vorbis` | MPL-2.0 |
| `src/playplay/data` and code derived from it | [CC BY-NC-SA 4.0](src/playplay/data/NOTICE.md), **non-commercial use only** |
