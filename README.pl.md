<p align="center">
  <a href="https://github.com/ItsSKYT/Oxytone/releases/latest"><img src=".github/readme/banner-pl.webp" alt="Oxytone: lekki klient Spotify" width="100%"></a>
</p>

<p align="center">
  <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-4f46e5?style=for-the-badge&logoColor=white&labelColor=0a0a0a&color=4f46e5&logo=rust">
  <img alt="Release" src="https://img.shields.io/github/v/release/ItsSKYT/Oxytone?label=Release&style=for-the-badge&logoColor=white&labelColor=0a0a0a&color=4f46e5&logo=github">
  <img alt="CI" src="https://img.shields.io/github/actions/workflow/status/ItsSKYT/Oxytone/ci.yml?branch=main&label=CI&style=for-the-badge&logoColor=white&labelColor=0a0a0a&color=4f46e5&logo=githubactions">
  <img alt="Licencja" src="https://img.shields.io/badge/Licencja-GPL--3.0-4f46e5?style=for-the-badge&logoColor=white&labelColor=0a0a0a&color=4f46e5&logo=gnu">
</p>

<p align="center">
  <a href="README.md"><b>English</b></a> ·
  <a href="https://github.com/ItsSKYT/Oxytone/releases/latest"><b>Pobierz</b></a> ·
  <a href="#co-potrafi"><b>Funkcje</b></a> ·
  <a href="#instalacja"><b>Instalacja</b></a> ·
  <a href="#skróty"><b>Skróty</b></a> ·
  <a href="docs/troubleshooting.md"><b>Pomoc</b></a> ·
  <a href="CHANGELOG.md"><b>Zmiany</b></a>
</p>

---

**Oxytone** to lekki klient Spotify na komputer, napisany w Ruście i [GPUI](https://www.gpui.rs/). Bez przeglądarki w środku.

> [!WARNING]
> Oxytone jest nieoficjalny i nie ma związku ze Spotify. Korzysta z nieudokumentowanych API, które mogą
> przestać działać w każdej chwili, a używanie go może naruszać regulamin Spotify. [Więcej](#zastrzeżenie).

<p align="center">
<img src="docs/screenshot.png" alt="Strona główna z biblioteką po lewej i odtwarzaczem z tekstem piosenki po prawej" width="100%" /><br>
<sub>Wszystkie zrzuty pokazują tryb demo (<code>oxytone --demo</code>). Utwory, wykonawcy i okładki są zmyślone.</sub>
</p>

## Dlaczego Oxytone

- **Jest lekki.** Około 120 MB pamięci i jeden program wielkości ~28 MB (pomiar na jednym komputerze z Windows 11, w trybie demo).
- **Gra samodzielnie.** Wbudowany silnik nie wymaga innych programów i działa też z darmowym kontem.
- **Kształtuje dźwięk.** Korektor, efekty i wybór wyjścia są częścią aplikacji.
- **Nie wysyła Twoich statystyk.** Liczy je na Twoim komputerze i tam zostają.

## Co potrafi

### DJ, z którym można pogadać

Napisz, na co masz ochotę, albo pozwól DJ-owi wybrać. DJ mówi między utworami, jego słowa podświetlają się
na ekranie, a kolejka sama się uzupełnia. Możesz wyłączyć głos i zostawić samą muzykę.

<img src="docs/dj.png" alt="Strona DJ-a podczas zapowiedzi zestawu" width="100%" />

### Twoje brzmienie

12-pasmowy korektor z ustawieniami, krzywą i widmem na żywo. Siedem efektów, od pogłosu po „pod wodą”.
Jakość od 96 kb/s do bezstratnego FLAC, zależnie od konta.

<img src="docs/sound.png" alt="Korektor z podbitym basem i widmem na żywo" width="100%" />

### Wszystko z klawiatury

Naciśnij `Ctrl` + `K`, żeby wykonać dowolną akcję albo przejść do playlisty, wykonawcy lub utworu.

<img src="docs/palette.png" alt="Paleta poleceń" width="100%" />

### Twoje słuchanie, policzone lokalnie

Kalendarz, godziny, dni z rzędu oraz najczęściej słuchane utwory i wykonawcy.

<img src="docs/statistics.png" alt="Strona statystyk" width="100%" />

### I cała reszta

| | |
|---|---|
| **Odtwarzanie** | Zsynchronizowane teksty (zapasowo z [LRCLIB](https://lrclib.net)), pętla A–B, wyłącznik czasowy, inteligentne losowanie, radio utworu, autoodtwarzanie, mini odtwarzacz, klawisze multimedialne |
| **Biblioteka** | Polubione, playlisty z układaniem przez przeciąganie, albumy, wykonawcy, podcasty, aktywność znajomych |
| **Pliki lokalne** | MP3, FLAC, OGG, WAV i M4A, z tekstami `.lrc` |
| **Wygląd** | Sześć motywów, w tym jasny, albo kolory z bieżącej okładki |
| **Opcjonalnie** | Status na Discordzie z własnym ID aplikacji, [Spotify Soloist](docs/soloist.md) jako drugi silnik |

## Instalacja

**1. Pobierz** plik dla swojego systemu z [Releases](../../releases).

| System | Plik | Jak zainstalować |
|---|---|---|
| Windows 10 / 11, x64 | `Oxytone-windows-x64.zip` | Rozpakuj i uruchom `oxytone.exe` |
| Linux, x64 / ARM64 | `Oxytone-linux-x64.tar.gz`, `Oxytone-linux-arm64.tar.gz` | Rozpakuj i uruchom `./install.sh` albo samo `./oxytone` |
| macOS 13+, Apple Silicon | `Oxytone-macos-arm64.zip` | Przenieś **Oxytone.app** do Aplikacji. Nie jest notaryzowana, więc [macOS zablokuje pierwsze uruchomienie](docs/troubleshooting.md#starting-the-app) |

**2. Kliknij „Zaloguj się przez Spotify”.** W przeglądarce otworzy się strona logowania Spotify.

**3. Kliknij utwór.** To wszystko.

Nie chcesz się jeszcze logować? `oxytone --demo` pokazuje całą aplikację ze zmyśloną zawartością, bez konta i sieci.

<details>
<summary><b>Zbuduj samodzielnie</b></summary>

Potrzebujesz aktualnego stabilnego [Rusta](https://rustup.rs).

```sh
git clone https://github.com/ItsSKYT/Oxytone.git
cd Oxytone
cargo build --release      # target/release/oxytone(.exe)
```

W Debianie i Ubuntu najpierw zainstaluj:

```sh
sudo apt install pkg-config libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libvulkan-dev libfontconfig-dev libfreetype-dev libx11-xcb-dev libxcb1-dev libzstd-dev libasound2-dev
```

</details>

## Skróty

| Klawisze | Akcja |
|---|---|
| `Spacja` | Odtwórz lub wstrzymaj |
| `Ctrl` + `→` / `←` | Następny lub poprzedni utwór |
| `Ctrl` + `↑` / `↓` | Głośność |
| `Ctrl` + `K` | Paleta poleceń |
| `Ctrl` + `L` lub `Ctrl` + `F` | Szukaj |
| `Ctrl` + `B` / `Ctrl` + `J` | Pokaż lub ukryj bibliotekę / odtwarzacz |
| `Ctrl` + `M` | Mini odtwarzacz |
| `Alt` + `←` | Wstecz |
| `Ctrl` + `Q` | Zamknij |

Klawisze multimedialne działają w całym systemie Windows, a na Linuksie przez MPRIS.

## Czego nie robi

- **Nie pobiera muzyki ze Spotify offline**, nie ma też odtwarzania bez przerw ani płynnych przejść.
- **Nie zgłasza odtworzeń do Spotify.** Utwory z wbudowanego silnika nie liczą się do historii ani do Wrapped.
- **Nie da się go wybrać jako głośnika w telefonie**, chyba że używasz [Soloista](docs/soloist.md). Wbudowany
  odbiornik jest eksperymentem i nie był sprawdzony z prawdziwym telefonem.
- **DJ zależy od Spotify.** Działa tylko tam, gdzie Spotify go udostępnia, a wpisywane prośby wymagają wbudowanego silnika.
- **Na macOS nie działają klawisze multimedialne** i nie ma jeszcze wersji dla Maców z Intelem.

## Prywatność

Oxytone nie zbiera telemetrii. Łączy się ze Spotify i z trzema innymi miejscami:

| Gdzie | Kiedy |
|---|---|
| lrclib.net | Utwór nie ma tekstu w Spotify. Wysyła tytuł, wykonawcę, album i długość. Można wyłączyć |
| GitHub | Klikniesz „Sprawdź aktualizacje” |
| Discord na Twoim komputerze | Podasz ID aplikacji |

Wszystko zapisuje w jednym folderze. Plik `settings.json` zawiera Twoje logowanie, więc go nie udostępniaj.

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\oxytone\` |
| Linux | `~/.cache/oxytone/` |
| macOS | `~/Library/Caches/oxytone/` |

## Więcej (po angielsku)

- [Rozwiązywanie problemów](docs/troubleshooting.md)
- [Korzystanie ze Spotify Soloist](docs/soloist.md)
- [Jak to działa w środku](docs/architecture.md)
- [Współpraca](CONTRIBUTING.md): zgłoszenia błędów, tłumaczenia i kod są mile widziane

## Zastrzeżenie

Oxytone to niezależny projekt. **Nie jest powiązany ze Spotify AB, wspierany ani sponsorowany przez tę firmę.**
„Spotify” to znak towarowy Spotify AB.

Aplikacja loguje się tym samym publicznym identyfikatorem co inne otwarte klienty i używa wewnętrznych API
Spotify. Spotify może je zmienić lub zablokować, a także podjąć działania wobec kont używających nieoficjalnych
klientów. Wbudowany silnik odszyfrowuje strumienie po to, żeby odtworzyć je w aplikacji; nie jest narzędziem do
pobierania. Używasz na własną odpowiedzialność.

## Podziękowania

- [Davidonchik/rustify](https://github.com/Davidonchik/rustify) (MIT): źródło modułu audio i protokołu DJ-a, inspiracja dla kilku funkcji
- [librespot](https://github.com/librespot-org/librespot) (MIT): badania protokołu i schematy protobuf
- [SpotiRip-Lossless](https://github.com/mcbabel/SpotiRip-Lossless) (CC BY-NC-SA 4.0): zasoby PlayPlay
- [GPUI](https://github.com/zed-industries/zed) (Apache-2.0), [Symphonia](https://github.com/pdeljanov/Symphonia) (MPL-2.0), [cpal](https://github.com/RustAudio/cpal) (Apache-2.0)
- [LRCLIB](https://lrclib.net) za teksty, [Material Design Icons](https://github.com/google/material-design-icons) (Apache-2.0)
- [Onest](https://fonts.google.com/specimen/Onest) i [Bricolage Grotesque](https://fonts.google.com/specimen/Bricolage+Grotesque) (SIL OFL)

## Licencja

Własny kod Oxytone jest na licencji [GNU GPL v3.0 lub nowszej](LICENSE). Niektóre części mają własne licencje:

| Część | Licencja |
|---|---|
| `crates/oxytone-audio` | [MIT](crates/oxytone-audio/LICENSE) |
| `proto/` | [MIT](proto/LICENSE-librespot) |
| `vendor/symphonia-codec-vorbis` | MPL-2.0 |
| `src/playplay/data` i kod, który z tego powstał | [CC BY-NC-SA 4.0](src/playplay/data/NOTICE.md), **tylko użytek niekomercyjny** |
