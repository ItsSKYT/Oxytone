# Contributing

Bug reports, translations and code are welcome.

## Reporting a bug

Say what you did, what happened and what you expected, with your system and the Oxytone version. The end of
`oxytone.log` helps a lot. **Never attach `settings.json`**: it contains your login.

## Changing the code

```sh
cargo run -- --demo                       # the whole app without an account
cargo test --locked                       # the app
cargo test --locked -p oxytone-audio      # the audio crate
```

Use demo mode while you work on the interface, so you do not need to log in. [How it works](docs/architecture.md)
shows where things are.

Before you open a pull request:

- The tests pass.
- New text in the interface goes through `tr` or `trf` and has a row in `src/i18n.rs`. A test checks this.
- A visible change comes with a screenshot from demo mode.
- One pull request does one thing.

## Translating

Every text is one row in `src/i18n.rs`: Polish, English, German, Spanish. Fix a row directly. For a new language,
open an issue first, because it adds a column to every row.

## What will not be accepted

- Downloading or keeping Spotify music for offline use
- Reporting plays to Spotify that its own apps did not make
- Client IDs, keys or artwork taken from other apps
