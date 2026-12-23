# Protocol verification

This document records what can be verified without a live Spotify account.

| Area | Local coverage | Live dependency |
|---|---|---|
| Soloist playback commands | Mock WebSocket command capture for track, playlist, and queue URIs | Soloist binary and Spotify sign-in |
| Track handoff | Mock playback-state events, playlist context, queue preservation, and different-track selection | Spotify Connect dealer and phone |
| Phone controls after playlist takeover | Mock pause, resume, and seek events processed after takeover; playlist context and queue asserted afterward | Phone, Spotify account, and Connect service |
| Play-history display | Existing recent-history response parsing | Spotify account data |
| Play-history submission | Not implemented: the documented Soloist WebSocket command set has no submission command | Spotify account and an official reporting API |
| Phone control | Command parsing and state serialization | Phone, Spotify account, and Connect service |
| Spotify offline playback and storage | Unsupported: no downloads, encrypted audio disk cache, prefetching, or download/storage controls | No supported offline integration has been identified |

The Settings page's **Soloist cache** control is the one supported storage control.
It selects Soloist's restart-time cache limit from 300 MB, 1 GB, 2 GB, or 5 GB and
persists the value in `settings.json`. It is not a download button, does not create
an Oxytone offline library, and does not cache decrypted Spotify audio for playback
after sign-out.

The application does not treat `Registered` as proof of phone interoperability. It means only that the receiver registered its device state successfully. A live verification run is still pending. The Soloist WebSocket event tests exercise the application's consumer logic; they do not prove that a phone caused those events or that Spotify delivered them correctly.

## Localization audit

There is no graphical automation/display harness in this repository, so a literal
screen-by-screen walkthrough of the GPUI window cannot be claimed as executed. The
repeatable source-level substitute is the i18n test suite: every catalog row must have
non-empty English, German, and Spanish values with matching placeholders; every
literal `tr`/`trf` lookup in `src/` must have a catalog entry; and catalog values may
not contain Unicode replacement characters. Run the full test command below with
`OXYTONE_DATA_DIR` pointed at a temporary directory if a demo launch is also desired:

```text
cargo test --locked --offline --workspace --no-fail-fast
```

### Demo launch smoke check (2026-06-08)

The current Windows demo executable was launched with separate temporary data
directories and `settings.json` language values `en`, `pl`, `de`, and `es`. Each
process produced a window titled `Oxytone` and was then closed. Results: **4/4
startup/window checks passed**. This confirms language configuration does not prevent
startup; it does **not** confirm visible translations or clipping. Navigation through
individual pages, modal/settings states, and visual text-fit checks remains **not
performed** and needs a human visual walkthrough or screenshot automation.

### Manual visual walkthrough

Run the following in each of English, Polish, German, and Spanish, using
`oxytone --demo` with isolated settings. Do not sign in to Spotify.

1. Open Home, Library, an Artist page, and a Playlist page. Check headings,
   navigation, empty states where available, and the demo artist biography.
   Fictional track, artist, and playlist names are sample content, not UI labels.
2. Open Search, the command palette, and a track context menu. Check prompts,
   action labels, and whether long labels wrap or truncate legibly.
3. Open Settings, including language and playback sections, and check any
   settings panels available in demo mode. Mark unavailable states as blocked.
4. Repeat at the normal window size and the narrowest usable width. Watch for
   unintended ellipses, text overlapping controls, and missing glyphs.

Record the language, page or state, window size, result, and screenshot for
each issue. Mark unvisited screens as not run, rather than passed. After a fix,
revisit the same screen in all four languages.

## Live Spotify Connect checklist (Soloist)

**Execution status: PENDING — not run.** Run only when an authorized Spotify account
can sign in and an actual phone is signed in to that same account.

### Setup

1. Record the Oxytone revision, desktop OS, Soloist version, and phone OS and Spotify
   app version. Select **Soloist** in Oxytone, turn off the experimental built-in
   receiver to avoid confusing the two devices, and pair the phone and desktop on
   the same network. Confirm that the phone lists Oxytone before starting.
2. Choose a playlist with at least three distinct tracks. Turn off shuffle and repeat
   and clear manually queued tracks. Use tracks long enough for the seek test.
3. For each action, start a timer when you tap and allow up to 10 seconds for audio
   and UI state to agree. Compare playheads after both views update, allowing a
   three-second difference. These are manual test thresholds, not service guarantees.

### Test cases

| Case | Action | Pass criteria |
|---|---|---|
| Playlist handoff | On the phone, start the second track in the playlist and let it play for at least 15 seconds. Note the track, position, and next track, then select Oxytone in the phone's device picker. | Oxytone plays the same track without restarting it; the phone stops outputting audio and shows Oxytone as active. Oxytone retains the playlist context and the expected next track. Compare positions allowing for elapsed playback during transfer. |
| Pause | With Oxytone still selected, tap Pause on the phone. | Desktop audio stops, the desktop shows paused, and the playhead does not advance during a five-second observation. |
| Resume | Tap Play on the phone. | Desktop audio resumes from the paused position without restarting or switching tracks; both views show playback. |
| Seek | Scrub on the phone to a position at least 15 seconds from the current position and at least 15 seconds before the end. | Desktop audio jumps to the target and the updated playheads agree within tolerance after allowing for elapsed playback. |
| Different-track handoff | Select the phone as the output device. Start a different track from the playlist, confirm the phone is playing it, and select Oxytone again. | Oxytone switches to that track rather than resuming the old one. Playback continues near the transferred position, and the playlist context and next track match the new selection. |

After **each** pause, resume, and seek, confirm the current track, playlist context,
and next queued track are unchanged. Run the sequence twice, restarting Oxytone
before the second run. Record each case as **PASS**, **FAIL**, or **BLOCKED** with the
run number, observed state on both devices, elapsed time, and any reproducible
failure details. Redact tokens, API keys, and account identifiers from evidence.
Registration alone, mock results, and blocked cases do not count as live passes.
