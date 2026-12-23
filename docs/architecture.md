# How Oxytone works

```
 GPUI interface (ui.rs, ui/)
        │  Cmd ↓     ↑ Event
 Backend thread, tokio (backend.rs)
        ├── core.rs, internal.rs, collection.rs ──── Spotify's internal API over HTTPS
        ├── audio.rs, playplay/ ─── oxytone-audio ── your speakers
        └── soloist.rs ── local WebSocket ────────── Soloist (optional)
```

The interface never waits for the network. It sends commands to one backend thread and draws the events that
come back.

- **HTTPS first.** Ordinary requests use plain HTTPS, at most six at a time, with retries and back-off.
- **librespot is not used at run time.** Only its protobuf schemas are, compiled during the build.
- **Audio stays in the process.** `audio.rs` fetches and decrypts a stream, and the `oxytone-audio` crate
  decodes it, applies the equalizer and effects, and plays it through `cpal`.

## Where things are

| Path | What |
|---|---|
| `src/main.rs` | Start, single-instance check, window |
| `src/ui.rs`, `src/ui/` | Pages, player, mini player, command palette |
| `src/backend.rs` | Queue, engines, commands and events |
| `src/core.rs` | Login (OAuth with PKCE), tokens, HTTPS client |
| `src/internal.rs`, `collection.rs`, `api.rs` | Library, playlists, search, lyrics; the public API as a fallback |
| `src/audio.rs`, `src/playplay/` | Downloading and decrypting audio |
| `src/dj.rs` | The DJ session, its picks and its voice |
| `src/connect.rs`, `src/connect/` | Device list, and the experimental receiver |
| `src/soloist.rs` | The Soloist process and its WebSocket |
| `src/local.rs`, `lrclib.rs`, `discord.rs`, `stats.rs` | Local files, extra lyrics, Discord status, statistics |
| `src/theme.rs`, `src/i18n.rs`, `src/icons.rs` | Themes, translations, icons |
| `src/demo.rs` | Made-up content for `--demo` |
| `crates/oxytone-audio/` | Decoding, equalizer, effects, output |
| `vendor/`, `patches/` | Dependencies with small fixes |
| `proto/` | Spotify's protobuf schemas |
| `packaging/`, `.github/` | Packages, CI and releases |

## For development

| Setting | Effect |
|---|---|
| `--demo` | Made-up content, no account, no network |
| `OXYTONE_DATA_DIR` | Use another data folder |
| `OXYTONE_SELFTEST=1` | Call the internal API with your account, read-only, and log only counts |
| `OXYTONE_X11=1` | Use X11 instead of Wayland |
