//! Translations. The Polish text is the lookup key (Oxytone was written in Polish first);
//! each row gives English, German and Spanish. Missing keys fall back to the key itself.
//! `{}` marks a value inserted by `trf`, in order.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Pl = 0,
    En = 1,
    De = 2,
    Es = 3,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::En, Lang::Pl, Lang::De, Lang::Es];

    pub fn code(self) -> &'static str {
        match self {
            Lang::Pl => "pl",
            Lang::En => "en",
            Lang::De => "de",
            Lang::Es => "es",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Pl => "Polski",
            Lang::En => "English",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        match code.get(..2)?.to_ascii_lowercase().as_str() {
            "pl" => Some(Lang::Pl),
            "en" => Some(Lang::En),
            "de" => Some(Lang::De),
            "es" => Some(Lang::Es),
            _ => None,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Lang::En as u8);

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        0 => Lang::Pl,
        2 => Lang::De,
        3 => Lang::Es,
        _ => Lang::En,
    }
}

/// Language of the Windows user interface (falls back to English).
pub fn detect() -> Lang {
    crate::platform::locale().and_then(|l| Lang::from_code(&l)).unwrap_or(Lang::En)
}

/// Translate a fixed text.
pub fn tr(key: &'static str) -> &'static str {
    let lang = current();
    if let Some(row) = table().get(key) {
        return match lang {
            Lang::Pl => row.0,
            Lang::En => row.1,
            Lang::De => row.2,
            Lang::Es => row.3,
        };
    }
    key
}

/// Translate a template and insert `args` into its `{}` slots, in order.
pub fn trf(key: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let template = tr(key);
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    let mut i = 0;
    while let Some(pos) = rest.find("{}") {
        out.push_str(&rest[..pos]);
        if let Some(a) = args.get(i) {
            out.push_str(&a.to_string());
        }
        i += 1;
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

type Row = (&'static str, &'static str, &'static str, &'static str);

fn table() -> &'static HashMap<&'static str, Row> {
    static T: OnceLock<HashMap<&'static str, Row>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m = HashMap::new();
        for (key, en, de, es) in ROWS {
            m.insert(*key, (*key, *en, *de, *es));
        }
        // Keys whose Polish text differs from the key.
        m.insert("@afternoon", ("Dzień dobry", "Good afternoon", "Guten Tag", "Buenas tardes"));
        m
    })
}


#[rustfmt::skip]
const ROWS: &[(&str, &str, &str, &str)] = &[
    ("Postać wymyślona na potrzeby trybu demo.", "A fictional artist created for demo mode.", "Eine fiktive Künstlerfigur für den Demomodus.", "Artista ficticio creado para el modo de demostración."),
    ("{} godz. {} min", "{} h {} min", "{} Std. {} Min.", "{} h {} min"),
    ("{} odtw.", "{} plays", "{} Wiedergaben", "{} reproducciones"),
    ("Uruchamianie Soloist…", "Starting Soloist…", "Soloist wird gestartet…", "Iniciando Soloist…"),
    ("Spotify Connect (eksperymentalne)", "Spotify Connect (experimental)", "Spotify Connect (experimentell)", "Spotify Connect (experimental)"),
    ("Wyłączone. Wymaga wbudowanego odtwarzacza i zalogowania.", "Off. Requires the built-in player and sign-in.", "Aus. Erfordert den integrierten Player und eine Anmeldung.", "Desactivado. Requiere el reproductor integrado y haber iniciado sesión."),
    ("Oczekiwanie na rejestrację Oxytone w Spotify.", "Waiting for Spotify to register Oxytone.", "Oxytone wartet auf die Registrierung bei Spotify.", "Esperando a que Spotify registre Oxytone."),
    ("Zarejestrowano w Spotify. Zdalne sterowanie dotyczy tylko wczytanego utworu.", "Registered with Spotify. Remote controls are limited to the loaded track.", "Bei Spotify registriert. Die Fernsteuerung ist auf den geladenen Titel beschränkt.", "Registrado en Spotify. El control remoto solo funciona con la pista cargada."),
    ("Nie udało się sprawdzić aktualizacji: {}", "Could not check for updates: {}", "Updates konnten nicht geprüft werden: {}", "No se pudo buscar actualizaciones: {}"),
    ("Pliki lokalne wymagają wbudowanego silnika.", "Local files need the built-in engine.", "Lokale Dateien brauchen die eingebaute Engine.", "Los archivos locales necesitan el motor integrado."),
    ("Plik lokalny", "Local file", "Lokale Datei", "Archivo local"),
    ("Pliki lokalne", "Local files", "Lokale Dateien", "Archivos locales"),
    ("Nie wybrano folderu", "No folder selected", "Kein Ordner ausgewählt", "Ninguna carpeta elegida"),
    ("Wpisz polecenie, tytuł lub wykonawcę", "Type a command, title or artist", "Befehl, Titel oder Künstler eingeben", "Escribe un comando, título o artista"),
    ("ID aplikacji Discord", "Discord application ID", "Discord-Anwendungs-ID", "ID de aplicación de Discord"),
    ("Zmień folder", "Change folder", "Ordner ändern", "Cambiar carpeta"),
    ("Usuń z kolejki", "Remove from queue", "Aus der Warteschlange entfernen", "Quitar de la cola"),
    ("Odtwórz jako następny", "Play next", "Als Nächstes abspielen", "Reproducir a continuación"),
    ("Zagra jako następny", "Playing next", "Läuft als Nächstes", "Sonará a continuación"),
    ("Losowo", "Shuffle", "Zufällig", "Aleatorio"),
    ("Poprzedni", "Previous", "Zurück", "Anterior"),
    ("Następny", "Next", "Weiter", "Siguiente"),
    ("Powtarzanie", "Repeat", "Wiederholen", "Repetir"),
    ("Wycisz", "Mute", "Stumm", "Silenciar"),
    ("Polub", "Like", "Gefällt mir", "Me gusta"),
    ("Pętla: pierwszy klik – początek, drugi – koniec", "Loop: first click sets the start, second the end", "Schleife: erster Klick Anfang, zweiter Ende", "Bucle: el primer clic marca el inicio, el segundo el final"),
    ("Wyłącznik czasowy", "Sleep timer", "Sleep-Timer", "Temporizador"),
    ("Dźwięk", "Sound", "Klang", "Sonido"),
    ("Tekst na całym ekranie", "Full-page lyrics", "Songtext groß anzeigen", "Letra a pantalla completa"),
    ("Mini odtwarzacz", "Mini player", "Mini-Player", "Minirreproductor"),
    ("Wybierz coś do posłuchania", "Pick something to play", "Wähle etwas zum Anhören", "Elige algo para escuchar"),
    ("Tekst", "Lyrics", "Text", "Letra"),
    ("Urządzenia", "Devices", "Geräte", "Dispositivos"),
    ("Znajomi", "Friends", "Freunde", "Amigos"),
    ("Za {} min", "In {} min", "In {} Min.", "En {} min"),
    ("Muzyka ucichnie za {} min", "Music will stop in {} min", "Musik stoppt in {} Min.", "La música parará en {} min"),
    ("Po tym utworze", "After this song", "Nach diesem Song", "Después de esta canción"),
    ("Wyłącz", "Turn off", "Ausschalten", "Desactivar"),
    ("Dziś z muzyką: {}", "Listening today: {}", "Heute gehört: {}", "Hoy has escuchado: {}"),
    ("Wróć do słuchania", "Pick up where you left off", "Weiterhören", "Sigue escuchando"),
    ("Odtwarzaj", "Play", "Abspielen", "Reproducir"),
    ("Ostatnio grane utwory", "Recently played songs", "Zuletzt gespielte Songs", "Canciones recientes"),
    ("Brak", "None", "Keiner", "Ninguno"),
    ("Pod wodą", "Underwater", "Unter Wasser", "Bajo el agua"),
    ("Fala pod wodą", "Underwater wave", "Unterwasserwelle", "Ola submarina"),
    ("Telefon", "Telephone", "Telefon", "Teléfono"),
    ("Echo", "Echo", "Echo", "Eco"),
    ("Chorus", "Chorus", "Chorus", "Coro"),
    ("Pogłos", "Reverb", "Hall", "Reverberación"),
    ("Domyślne urządzenie systemu", "System default", "Systemstandard", "Predeterminado del sistema"),
    ("Korektor, efekty i wybór wyjścia działają z wbudowanym silnikiem. Zmień silnik w Ustawieniach.", "The equalizer, effects and output choice work with the built-in engine. Change the engine in Settings.", "Equalizer, Effekte und Ausgabewahl funktionieren mit der eingebauten Engine. Ändere sie in den Einstellungen.", "El ecualizador, los efectos y la salida funcionan con el motor integrado. Cámbialo en Ajustes."),
    ("Korektor", "Equalizer", "Equalizer", "Ecualizador"),
    ("Efekty", "Effects", "Effekte", "Efectos"),
    ("Wyjście audio", "Audio output", "Audioausgabe", "Salida de audio"),
    ("Statystyki", "Statistics", "Statistik", "Estadísticas"),
    ("Liczone na tym komputerze i nigdzie niewysyłane.", "Counted on this computer and never sent anywhere.", "Wird auf diesem Computer gezählt und nirgendwohin gesendet.", "Se cuentan en este equipo y no se envían a ningún sitio."),
    ("Puść coś – pierwsze liczby pojawią się po chwili.", "Play something and the first numbers will show up shortly.", "Spiel etwas ab, dann erscheinen bald die ersten Zahlen.", "Reproduce algo y pronto aparecerán las primeras cifras."),
    ("Statystyki są wyłączone. Włączysz je w Ustawieniach.", "Statistics are off. Turn them on in Settings.", "Die Statistik ist aus. Du kannst sie in den Einstellungen einschalten.", "Las estadísticas están desactivadas. Actívalas en Ajustes."),
    ("dzisiaj", "today", "heute", "hoy"),
    ("ostatnie 7 dni", "last 7 days", "letzte 7 Tage", "últimos 7 días"),
    ("łącznie", "in total", "insgesamt", "en total"),
    ("dni z rzędu", "days in a row", "Tage in Folge", "días seguidos"),
    ("Najczęściej grane", "Most played", "Am meisten gespielt", "Más escuchadas"),
    ("Dzień po dniu", "Day by day", "Tag für Tag", "Día a día"),
    ("O jakiej porze słuchasz", "When you listen", "Wann du hörst", "A qué hora escuchas"),
    ("Wykonawcy według czasu", "Artists by time", "Künstler nach Zeit", "Artistas por tiempo"),
    ("Polecenie", "Command", "Befehl", "Comando"),
    ("Strona", "Page", "Seite", "Página"),
    ("Start", "Home", "Start", "Inicio"),
    ("Odtwarzaj / wstrzymaj", "Play / pause", "Abspielen / Pause", "Reproducir / pausar"),
    ("Następny utwór", "Next song", "Nächster Song", "Canción siguiente"),
    ("Poprzedni utwór", "Previous song", "Vorheriger Song", "Canción anterior"),
    ("Zmień tryb losowy", "Change shuffle mode", "Zufallsmodus ändern", "Cambiar modo aleatorio"),
    ("Zmień powtarzanie", "Change repeat mode", "Wiederholung ändern", "Cambiar repetición"),
    ("Pokaż lub ukryj panel odtwarzacza", "Show or hide the player panel", "Player-Bereich ein- oder ausblenden", "Mostrar u ocultar el panel del reproductor"),
    ("Pokaż lub ukryj bibliotekę", "Show or hide the library", "Bibliothek ein- oder ausblenden", "Mostrar u ocultar la biblioteca"),
    ("Włącz lub wyłącz korektor", "Turn the equalizer on or off", "Equalizer ein- oder ausschalten", "Activar o desactivar el ecualizador"),
    ("Wyłącz muzykę za {} min", "Stop the music in {} min", "Musik in {} Min. stoppen", "Parar la música en {} min"),
    ("Motyw: {}", "Theme: {}", "Design: {}", "Tema: {}"),
    ("Szukaj „{}” w Spotify", "Search Spotify for “{}”", "„{}“ auf Spotify suchen", "Buscar «{}» en Spotify"),
    ("Konto i ustawienia", "Account and settings", "Konto und Einstellungen", "Cuenta y ajustes"),
    ("Paleta poleceń", "Command palette", "Befehlspalette", "Paleta de comandos"),
    ("Nikt jeszcze nie dodał tekstu do tego utworu.", "Nobody has added lyrics for this song yet.", "Für diesen Song gibt es noch keinen Text.", "Nadie ha añadido aún la letra de esta canción."),
    ("Wskaż folder z muzyką (MP3, FLAC, OGG, WAV, M4A). Teksty z plików .lrc o tej samej nazwie pokażą się same.", "Choose a folder with music (MP3, FLAC, OGG, WAV, M4A). Lyrics from .lrc files with the same name show up on their own.", "Wähle einen Ordner mit Musik (MP3, FLAC, OGG, WAV, M4A). Texte aus gleichnamigen .lrc-Dateien erscheinen automatisch.", "Elige una carpeta con música (MP3, FLAC, OGG, WAV, M4A). Las letras de archivos .lrc con el mismo nombre aparecen solas."),
    ("Wybierz folder", "Choose folder", "Ordner wählen", "Elegir carpeta"),
    ("Wygląd", "Appearance", "Aussehen", "Apariencia"),
    ("Kolor z okładki", "Colour from the cover", "Farbe vom Cover", "Color de la portada"),
    ("Tło okna przybiera kolor okładki granego utworu.", "The window takes on the colour of the playing cover.", "Das Fenster nimmt die Farbe des laufenden Covers an.", "La ventana toma el color de la portada que suena."),
    ("Prywatność i dodatki", "Privacy and extras", "Datenschutz und Extras", "Privacidad y extras"),
    ("Teksty z LRCLIB", "Lyrics from LRCLIB", "Texte von LRCLIB", "Letras de LRCLIB"),
    ("Gdy Spotify nie ma tekstu, tytuł, wykonawca i długość utworu trafiają do lrclib.net.", "When Spotify has no lyrics, the song's title, artist and length are sent to lrclib.net.", "Wenn Spotify keinen Text hat, werden Titel, Künstler und Länge an lrclib.net gesendet.", "Si Spotify no tiene la letra, el título, el artista y la duración se envían a lrclib.net."),
    ("Statystyki słuchania", "Listening statistics", "Hörstatistik", "Estadísticas de escucha"),
    ("Zapisywane tylko na tym komputerze.", "Stored only on this computer.", "Nur auf diesem Computer gespeichert.", "Se guardan solo en este equipo."),
    ("Usuń statystyki", "Delete statistics", "Statistik löschen", "Borrar estadísticas"),
    ("Statystyki usunięte", "Statistics deleted", "Statistik gelöscht", "Estadísticas borradas"),
    ("Status na Discordzie", "Discord status", "Discord-Status", "Estado en Discord"),
    ("Załóż aplikację na discord.com/developers i wklej jej ID. Puste pole wyłącza status.", "Create an application at discord.com/developers and paste its ID. An empty field turns the status off.", "Lege unter discord.com/developers eine Anwendung an und füge ihre ID ein. Ein leeres Feld schaltet den Status aus.", "Crea una aplicación en discord.com/developers y pega su ID. Con el campo vacío, el estado se desactiva."),
    ("Sprawdzam…", "Checking…", "Wird geprüft…", "Comprobando…"),
    ("Dostępna wersja {}", "Version {} is available", "Version {} ist verfügbar", "Versión {} disponible"),
    ("Masz najnowszą wersję", "You have the latest version", "Du hast die neueste Version", "Tienes la última versión"),
    ("Pobierz", "Download", "Herunterladen", "Descargar"),
    ("Sprawdź aktualizacje", "Check for updates", "Nach Updates suchen", "Buscar actualizaciones"),
    ("Płasko", "Flat", "Neutral", "Plano"),
    ("Więcej basu", "More bass", "Mehr Bass", "Más graves"),
    ("Mniej basu", "Less bass", "Weniger Bass", "Menos graves"),
    ("Wokal", "Vocals", "Gesang", "Voces"),
    ("Jasno", "Bright", "Hell", "Brillante"),
    ("Elektronika", "Electronic", "Elektronisch", "Electrónica"),
    ("Akustycznie", "Acoustic", "Akustisch", "Acústico"),
    ("Cicho i późno", "Quiet and late", "Leise und spät", "Bajito y tarde"),
    ("Indygo", "Indigo", "Indigo", "Índigo"),
    ("Indygo jasne", "Light indigo", "Indigo hell", "Índigo claro"),
    ("Indygo nocą", "Indigo night", "Indigo Nacht", "Índigo noche"),
    ("Laguna", "Lagoon", "Lagune", "Laguna"),
    ("Miedź", "Copper", "Kupfer", "Cobre"),
    ("Grafit", "Graphite", "Graphit", "Grafito"),
    // ---- DJ / smart shuffle / other devices
    ("DJ", "DJ", "DJ", "DJ"),
    ("Wstrzymaj", "Pause", "Pausieren", "Pausar"),
    ("Wznów", "Resume", "Fortsetzen", "Reanudar"),
    ("Teraz gra", "Now playing", "Läuft gerade", "Sonando ahora"),
    ("Następne", "Up next", "Als Nächstes", "A continuación"),
    ("Słuchasz na innym urządzeniu", "Playing on another device", "Wird auf einem anderen Gerät abgespielt", "Sonando en otro dispositivo"),
    ("Słuchaj tutaj", "Listen here", "Hier hören", "Escuchar aquí"),
    ("Rekomendacja", "Recommended", "Empfehlung", "Recomendación"),
    ("Odtwarzanie losowe włączone", "Shuffle on", "Zufallswiedergabe an", "Aleatorio activado"),
    ("Inteligentne odtwarzanie losowe – dodaję rekomendacje", "Smart shuffle – adding recommendations", "Intelligente Zufallswiedergabe – Empfehlungen werden hinzugefügt", "Aleatorio inteligente – añadiendo recomendaciones"),
    ("Odtwarzanie losowe wyłączone", "Shuffle off", "Zufallswiedergabe aus", "Aleatorio desactivado"),
    ("Połącz z urządzeniem", "Connect to a device", "Mit einem Gerät verbinden", "Conectar a un dispositivo"),
    ("To urządzenie", "this device", "dieses Gerät", "este dispositivo"),
    ("Odtwarzanie", "Playing", "Wiedergabe", "Reproduciendo"),
    ("Brak innych urządzeń. Otwórz Spotify na telefonie lub komputerze zalogowanym na to samo konto.",
     "No other devices. Open Spotify on a phone or computer signed in to the same account.",
     "Keine anderen Geräte. Öffne Spotify auf einem Handy oder Computer mit demselben Konto.",
     "No hay otros dispositivos. Abre Spotify en un móvil u ordenador con la misma cuenta."),
    ("Przenoszę odtwarzanie na {}…", "Moving playback to {}…", "Wiedergabe wird auf {} übertragen…", "Pasando la reproducción a {}…"),
    ("Urządzenia: {}", "Devices: {}", "Geräte: {}", "Dispositivos: {}"),
    ("Sortuj: {}", "Sort: {}", "Sortieren: {}", "Ordenar: {}"),
    ("Własna kolejność", "Custom order", "Eigene Reihenfolge", "Orden personalizado"),
    ("Wyczyść", "Clear", "Leeren", "Borrar"),
    // ---- login
    ("Łączenie ze Spotify…", "Connecting to Spotify…", "Verbinde mit Spotify…", "Conectando con Spotify…"),
    ("Dokończ logowanie w przeglądarce, która się otworzyła…", "Finish logging in in the browser window that just opened…", "Schließe die Anmeldung im geöffneten Browser ab…", "Termina de iniciar sesión en el navegador que se abrió…"),
    ("Zaloguj się kontem Spotify", "Log in with your Spotify account", "Melde dich mit deinem Spotify-Konto an", "Inicia sesión con tu cuenta de Spotify"),
    ("Otwórz ponownie przeglądarkę", "Open the browser again", "Browser erneut öffnen", "Abrir el navegador de nuevo"),
    ("Zaloguj się przez Spotify", "Log in with Spotify", "Mit Spotify anmelden", "Iniciar sesión con Spotify"),
    // ---- navigation / library
    ("Strona główna", "Home", "Startseite", "Inicio"),
    ("Szukaj", "Search", "Suche", "Buscar"),
    ("Twoja biblioteka", "Your Library", "Deine Bibliothek", "Tu biblioteca"),
    ("Playlista", "Playlist", "Playlist", "Playlist"),
    ("Playlisty", "Playlists", "Playlists", "Playlists"),
    ("Wykonawca", "Artist", "Künstler", "Artista"),
    ("Wykonawcy", "Artists", "Künstler", "Artistas"),
    ("Album", "Album", "Album", "Álbum"),
    ("Albumy", "Albums", "Alben", "Álbumes"),
    ("Singiel", "Single", "Single", "Sencillo"),
    ("EP", "EP", "EP", "EP"),
    ("Kompilacja", "Compilation", "Compilation", "Recopilatorio"),
    ("Podcast", "Podcast", "Podcast", "Pódcast"),
    ("Podcasty", "Podcasts", "Podcasts", "Pódcasts"),
    ("Polubione utwory", "Liked Songs", "Lieblingssongs", "Tus me gusta"),
    ("Moja playlista nr {}", "My Playlist #{}", "Meine Playlist Nr. {}", "Mi playlist n.º {}"),
    ("Pokaż mniej", "Show less", "Weniger anzeigen", "Mostrar menos"),
    ("Pokaż wszystko", "Show all", "Alle anzeigen", "Mostrar todo"),
    ("Ładowanie…", "Loading…", "Lädt…", "Cargando…"),
    // ---- home
    ("Dzień dobry", "Good morning", "Guten Morgen", "Buenos días"),
    ("Dobry wieczór", "Good evening", "Guten Abend", "Buenas noches"),
    ("Ostatnio odtwarzane", "Recently played", "Zuletzt gehört", "Escuchado recientemente"),
    ("Ostatnio odtwarzane utwory", "Recently played tracks", "Zuletzt gehörte Songs", "Canciones escuchadas recientemente"),
    ("Twoje topowe utwory", "Your top tracks", "Deine Top-Songs", "Tus canciones top"),
    ("Twoje topowe utwory w tym miesiącu", "Your top tracks this month", "Deine Top-Songs diesen Monat", "Tus canciones más escuchadas este mes"),
    ("Obserwowani wykonawcy", "Artists you follow", "Künstler, denen du folgst", "Artistas que sigues"),
    ("Twoje playlisty", "Your playlists", "Deine Playlists", "Tus playlists"),
    ("Twoje albumy", "Your albums", "Deine Alben", "Tus álbumes"),
    // ---- search
    ("Czego chcesz posłuchać?", "What do you want to play?", "Was möchtest du hören?", "¿Qué quieres escuchar?"),
    ("Wpisz nazwę utworu, wykonawcy, albumu lub playlisty", "Type the name of a song, artist, album or playlist", "Gib einen Song, Künstler, ein Album oder eine Playlist ein", "Escribe el nombre de una canción, artista, álbum o playlist"),
    ("Ostatnie wyszukiwania", "Recent searches", "Letzte Suchen", "Búsquedas recientes"),
    ("Najlepszy wynik", "Top result", "Top-Ergebnis", "Resultado principal"),
    ("Utwory", "Songs", "Songs", "Canciones"),
    ("Wyniki: {}", "Results: {}", "Ergebnisse: {}", "Resultados: {}"),
    // ---- track list / playlist page
    ("Szukaj w playliście", "Search in playlist", "In Playlist suchen", "Buscar en la playlist"),
    ("  •  ładowanie… ({})", "  •  loading… ({})", "  •  lädt… ({})", "  •  cargando… ({})"),
    ("{} utworów", "{} songs", "{} Songs", "{} canciones"),
    ("{} • {} utworów", "{} • {} songs", "{} • {} Songs", "{} • {} canciones"),
    ("{} • {} • {} utworów", "{} • {} • {} songs", "{} • {} • {} Songs", "{} • {} • {} canciones"),
    ("Playlista • {}", "Playlist • {}", "Playlist • {}", "Playlist • {}"),
    ("Podcast • {}", "Podcast • {}", "Podcast • {}", "Pódcast • {}"),
    ("Zapisz w bibliotece", "Save to library", "In Bibliothek speichern", "Guardar en tu biblioteca"),
    ("Zapisano w bibliotece", "Saved to library", "In Bibliothek gespeichert", "Guardado en tu biblioteca"),
    ("Zapisz", "Save", "Speichern", "Guardar"),
    ("Anuluj", "Cancel", "Abbrechen", "Cancelar"),
    ("Zmień nazwę", "Rename", "Umbenennen", "Cambiar nombre"),
    ("Nowa nazwa playlisty", "New playlist name", "Neuer Playlist-Name", "Nuevo nombre de la playlist"),
    ("Kliknij ponownie, aby usunąć", "Click again to delete", "Zum Löschen erneut klicken", "Haz clic de nuevo para eliminar"),
    ("Usuń playlistę", "Delete playlist", "Playlist löschen", "Eliminar playlist"),
    ("Tytuł", "Title", "Titel", "Título"),
    ("Czas", "Time", "Dauer", "Duración"),
    // ---- artist
    ("{} obserwujących", "{} followers", "{} Follower", "{} seguidores"),
    ("Obserwuj", "Follow", "Folgen", "Seguir"),
    ("Obserwujesz wykonawcę", "You follow this artist", "Du folgst diesem Künstler", "Ahora sigues a este artista"),
    ("Popularne", "Popular", "Beliebt", "Populares"),
    ("Single i EP", "Singles and EPs", "Singles und EPs", "Sencillos y EP"),
    ("Fani lubią też", "Fans also like", "Fans mögen auch", "A los fans también les gusta"),
    ("O wykonawcy", "About", "Über", "Acerca de"),
    // ---- queue / now playing / lyrics
    ("Kolejka", "Queue", "Warteschlange", "Cola"),
    ("kolejki", "the queue", "der Warteschlange", "la cola"),
    ("Następne w kolejce", "Next in queue", "Als Nächstes in der Warteschlange", "Siguiente en la cola"),
    ("Następne z: {}", "Next from: {}", "Als Nächstes aus: {}", "Siguiente de: {}"),
    ("Kolejka jest pusta", "The queue is empty", "Die Warteschlange ist leer", "La cola está vacía"),
    ("Teraz odtwarzane", "Now playing", "Läuft gerade", "Reproduciendo ahora"),
    ("Nic teraz nie gra", "Nothing is playing", "Gerade läuft nichts", "No se está reproduciendo nada"),
    ("Brak tekstu", "No lyrics", "Kein Songtext", "Sin letra"),
    ("Spotify nie ma tekstu dla tego utworu.", "Spotify has no lyrics for this song.", "Spotify hat keinen Songtext für diesen Titel.", "Spotify no tiene la letra de esta canción."),
    ("Tekst: {}", "Lyrics: {}", "Songtext: {}", "Letra: {}"),
    ("Pokaż tekst", "Show lyrics", "Songtext anzeigen", "Mostrar letra"),
    ("Otwórz kolejkę", "Open queue", "Warteschlange öffnen", "Abrir cola"),
    ("Dodano do kolejki", "Added to queue", "Zur Warteschlange hinzugefügt", "Añadido a la cola"),
    // ---- friends
    ("Aktywność znajomych", "Friend activity", "Aktivitäten von Freunden", "Actividad de amigos"),
    ("Brak aktywności. Obserwuj znajomych w Spotify, aby zobaczyć, czego słuchają.", "No activity yet. Follow friends on Spotify to see what they listen to.", "Noch keine Aktivität. Folge Freunden auf Spotify, um zu sehen, was sie hören.", "Aún no hay actividad. Sigue a tus amigos en Spotify para ver qué escuchan."),
    ("teraz", "now", "jetzt", "ahora"),
    ("{} min", "{} min", "{} Min.", "{} min"),
    ("{} godz.", "{} h", "{} Std.", "{} h"),
    ("{} dni", "{} d", "{} T.", "{} d"),
    // ---- context menu
    ("Dodaj do kolejki", "Add to queue", "Zur Warteschlange hinzufügen", "Añadir a la cola"),
    ("Odtwórz teraz", "Play now", "Jetzt abspielen", "Reproducir ahora"),
    ("Dodaj do playlisty", "Add to playlist", "Zur Playlist hinzufügen", "Añadir a una playlist"),
    ("+ Nowa playlista", "+ New playlist", "+ Neue Playlist", "+ Nueva playlist"),
    ("Usuń z Polubionych utworów", "Remove from Liked Songs", "Aus Lieblingssongs entfernen", "Quitar de Tus me gusta"),
    ("Zapisz w Polubionych utworach", "Save to Liked Songs", "Zu Lieblingssongs hinzufügen", "Guardar en Tus me gusta"),
    ("Przejdź do wykonawcy", "Go to artist", "Zum Künstler", "Ir al artista"),
    ("Przejdź do albumu", "Go to album", "Zum Album", "Ir al álbum"),
    ("Przejdź do radia utworu", "Go to song radio", "Zum Song-Radio", "Ir a la radio de la canción"),
    ("Uruchamiam radio…", "Starting radio…", "Radio wird gestartet…", "Iniciando radio…"),
    ("Usuń z tej playlisty", "Remove from this playlist", "Aus dieser Playlist entfernen", "Quitar de esta playlist"),
    ("Kopiuj link do utworu", "Copy song link", "Song-Link kopieren", "Copiar enlace de la canción"),
    ("Skopiowano link", "Link copied", "Link kopiert", "Enlace copiado"),
    ("Przeglądaj wszystko", "Browse all", "Alle durchsuchen", "Explorar todo"),
    ("Muzyka elektroniczna", "Dance/Electronic", "Dance/Electronic", "Dance/Electrónica"),
    ("Polski rap", "Polish rap", "Polnischer Rap", "Rap polaco"),
    ("Metal", "Metal", "Metal", "Metal"),
    ("Jazz", "Jazz", "Jazz", "Jazz"),
    ("Muzyka klasyczna", "Classical", "Klassik", "Clásica"),
    ("Chill", "Chill", "Chill", "Chill"),
    ("Trening", "Workout", "Workout", "Entrenamiento"),
    ("Do snu", "Sleep", "Schlafen", "Dormir"),
    ("Skupienie", "Focus", "Fokus", "Concentración"),
    ("Impreza", "Party", "Party", "Fiesta"),
    ("Lata 80.", "80s", "80er", "Años 80"),
    ("Lata 90.", "90s", "90er", "Años 90"),
    ("Lata 2000.", "2000s", "2000er", "Años 2000"),
    ("Pop", "Pop", "Pop", "Pop"),
    ("Hip-hop", "Hip-hop", "Hip-Hop", "Hip-hop"),
    ("Rock", "Rock", "Rock", "Rock"),
    ("Indie", "Indie", "Indie", "Indie"),
    ("R&B", "R&B", "R&B", "R&B"),
    ("Latin", "Latin", "Latin", "Latina"),
    (", ok. {} godz. {} min", ", about {} hr {} min", ", ca. {} Std. {} Min.", ", aprox. {} h {} min"),
    (", {} min {} s", ", {} min {} sec", ", {} Min. {} Sek.", ", {} min {} s"),
    ("Wszystko", "All", "Alle", "Todo"),
    ("Utwór", "Song", "Song", "Canción"),
    ("Szukaj w Twojej bibliotece", "Search in Your Library", "In deiner Bibliothek suchen", "Buscar en Tu biblioteca"),
    ("Alfabetycznie", "Alphabetical", "Alphabetisch", "Alfabético"),
    ("Twórca", "Creator", "Ersteller", "Creador"),
    ("Ostatnie", "Recents", "Kürzlich", "Recientes"),
    ("Obserwujesz", "Following", "Folge ich", "Siguiendo"),
    ("Pokaż więcej", "Show more", "Mehr anzeigen", "Mostrar más"),
    ("Najnowsze wydania", "Latest releases", "Neueste Veröffentlichungen", "Últimos lanzamientos"),
    ("Kompilacje", "Compilations", "Kompilationen", "Recopilatorios"),
    ("Dyskografia", "Discography", "Diskografie", "Discografía"),
    ("Występuje na", "Appears on", "Enthalten in", "Aparece en"),
    // ---- settings
    ("Wklej klucz API Soloist", "Paste your Soloist API key", "Soloist-API-Schlüssel einfügen", "Pega tu clave API de Soloist"),
    ("Zapisano. Odtwarzacz uruchomi się po zalogowaniu.", "Saved. The player will start after you log in.", "Gespeichert. Der Player startet nach der Anmeldung.", "Guardado. El reproductor se iniciará al iniciar sesión."),
    ("Zapisano. Odtwarzacz działa.", "Saved. The player is running.", "Gespeichert. Der Player läuft.", "Guardado. El reproductor está funcionando."),
    ("Zapisano. Odtwarzacz działa – sparuj go z kontem (kroki poniżej).", "Saved. The player is running – pair it with your account (steps below).", "Gespeichert. Der Player läuft – koppele ihn mit deinem Konto (Schritte unten).", "Guardado. El reproductor está funcionando: vincúlalo con tu cuenta (pasos abajo)."),
    ("Nie znaleziono Soloist – wskaż plik programu", "Soloist was not found – choose the program file", "Soloist wurde nicht gefunden – wähle die Programmdatei", "No se encontró Soloist: elige el archivo del programa"),
    ("Ten plik nie istnieje – sprawdź ścieżkę", "This file does not exist – check the path", "Diese Datei existiert nicht – prüfe den Pfad", "Este archivo no existe: revisa la ruta"),
    ("Klucz API nie może być pusty", "The API key cannot be empty", "Der API-Schlüssel darf nicht leer sein", "La clave API no puede estar vacía"),
    ("Gotowy", "Ready", "Bereit", "Listo"),
    ("Uruchamianie…", "Starting…", "Wird gestartet…", "Iniciando…"),
    ("Zatrzymany", "Stopped", "Angehalten", "Detenido"),
    ("Nie sparowany", "Not paired", "Nicht gekoppelt", "Sin vincular"),
    ("Brak pliku", "File missing", "Datei fehlt", "Falta el archivo"),
    ("Brak klucza", "Key missing", "Schlüssel fehlt", "Falta la clave"),
    ("Błąd", "Error", "Fehler", "Error"),
    ("Stan odtwarzacza:", "Player status:", "Player-Status:", "Estado del reproductor:"),
    ("Wybierz plik…", "Choose file…", "Datei wählen…", "Elegir archivo…"),
    ("Wybierz", "Choose", "Auswählen", "Elegir"),
    ("Wykryj automatycznie", "Detect automatically", "Automatisch erkennen", "Detectar automáticamente"),
    ("Klucz API Soloist", "Soloist API key", "Soloist-API-Schlüssel", "Clave API de Soloist"),
    ("Klucz zapisany ✓", "Key saved ✓", "Schlüssel gespeichert ✓", "Clave guardada ✓"),
    ("Zmień", "Change", "Ändern", "Cambiar"),
    ("Pokaż", "Show", "Anzeigen", "Mostrar"),
    ("Ukryj", "Hide", "Verbergen", "Ocultar"),
    ("Wklej", "Paste", "Einfügen", "Pegar"),
    ("Zapisz i uruchom ponownie odtwarzacz", "Save and restart the player", "Speichern und Player neu starten", "Guardar y reiniciar el reproductor"),
    ("Otwórz stronę Soloist", "Open the Soloist page", "Soloist-Seite öffnen", "Abrir la página de Soloist"),
    ("Uruchamianie odtwarzacza…", "Starting the player…", "Player wird gestartet…", "Iniciando el reproductor…"),
    ("Pobierz Soloist dla swojego systemu i wygeneruj klucz API (przycisk „Otwórz stronę Soloist”).", "Download Soloist for your system and generate an API key (the “Open the Soloist page” button).", "Lade Soloist für dein System herunter und erzeuge einen API-Schlüssel (Schaltfläche „Soloist-Seite öffnen“).", "Descarga Soloist para tu sistema y genera una clave API (botón «Abrir la página de Soloist»)."),
    ("Wskaż plik programu, wklej klucz i kliknij „Zapisz i uruchom ponownie odtwarzacz”.", "Choose the program file, paste the key and click “Save and restart the player”.", "Wähle die Programmdatei, füge den Schlüssel ein und klicke auf „Speichern und Player neu starten“.", "Elige el archivo del programa, pega la clave y pulsa «Guardar y reiniciar el reproductor»."),
    ("Otwórz Spotify na telefonie lub komputerze w tej samej sieci.", "Open Spotify on a phone or computer on the same network.", "Öffne Spotify auf einem Handy oder Computer im selben Netzwerk.", "Abre Spotify en un teléfono u ordenador de la misma red."),
    ("Kliknij ikonę urządzeń i wybierz „Oxytone”. Stan zmieni się na „Gotowy”.", "Click the devices icon and pick “Oxytone”. The status changes to “Ready”.", "Tippe auf das Geräte-Symbol und wähle „Oxytone“. Der Status wechselt zu „Bereit“.", "Pulsa el icono de dispositivos y elige «Oxytone». El estado cambiará a «Listo»."),
    ("Parowanie robisz tylko raz – sesja zostanie zapamiętana.", "You only pair once – the session is remembered.", "Die Kopplung ist nur einmal nötig – die Sitzung wird gespeichert.", "Solo hay que vincularlo una vez: la sesión se recuerda."),
    ("Jak sparować Oxytone ze Spotify", "How to pair Oxytone with Spotify", "So koppelst du Oxytone mit Spotify", "Cómo vincular Oxytone con Spotify"),
    ("Konto", "Account", "Konto", "Cuenta"),
    ("Zalogowano jako", "Logged in as", "Angemeldet als", "Sesión iniciada como"),
    ("Wyloguj", "Log out", "Abmelden", "Cerrar sesión"),
    ("Odtwarzanie (Soloist)", "Playback (Soloist)", "Wiedergabe (Soloist)", "Reproducción (Soloist)"),
    ("Soloist to oficjalny odtwarzacz Spotify bez interfejsu. Oxytone uruchamia go w tle i nim steruje.", "Soloist is Spotify's official player without a user interface. Oxytone runs it in the background and controls it.", "Soloist ist der offizielle Spotify-Player ohne Oberfläche. Oxytone startet ihn im Hintergrund und steuert ihn.", "Soloist es el reproductor oficial de Spotify sin interfaz. Oxytone lo ejecuta en segundo plano y lo controla."),
    ("Pamięć podręczna Soloist", "Soloist cache", "Soloist-Cache", "Caché de Soloist"),
    ("Nieprawidłowy rozmiar pamięci podręcznej Soloist.", "Invalid Soloist cache size.", "Ungültige Soloist-Cache-Größe.", "Tamaño de caché de Soloist no válido."),
    ("Ile miejsca na dysku może zająć pamięć podręczna Soloist. Nie jest to biblioteka offline; zmiana działa po ponownym uruchomieniu odtwarzacza.", "How much disk space Soloist's cache may use. This is not an offline library; the change applies when the player restarts.", "Wie viel Speicherplatz der Soloist-Cache nutzen darf. Dies ist keine Offline-Bibliothek; die Änderung gilt nach einem Neustart des Players.", "Cuánto espacio puede usar la caché de Soloist. No es una biblioteca sin conexión; el cambio se aplica al reiniciar el reproductor."),
    ("Informacje", "About", "Über", "Información"),
    ("Wersja", "Version", "Version", "Versión"),
    ("Licencja", "License", "Lizenz", "Licencia"),
    ("Folder danych", "Data folder", "Datenordner", "Carpeta de datos"),
    ("Otwórz folder", "Open folder", "Ordner öffnen", "Abrir carpeta"),
    ("Ustawienia", "Settings", "Einstellungen", "Ajustes"),
    ("Język", "Language", "Sprache", "Idioma"),
    ("Silnik odtwarzania", "Playback engine", "Wiedergabe-Engine", "Motor de reproducción"),
    ("Aktywny: {}", "Active: {}", "Aktiv: {}", "Activo: {}"),
    ("Soloist to oficjalny odtwarzacz Spotify bez interfejsu. Oxytone uruchamia go w tle i nim steruje. Pobierz Soloist dla swojego systemu i wygeneruj klucz na developer.spotify.com/documentation/soloist.",
     "Soloist is Spotify's official player without a user interface. Oxytone runs it in the background and controls it. Download Soloist for your system and generate a key at developer.spotify.com/documentation/soloist.",
     "Soloist ist Spotifys offizieller Player ohne Benutzeroberfläche. Oxytone startet ihn im Hintergrund und steuert ihn. Lade Soloist für dein System herunter und erstelle einen Schlüssel auf developer.spotify.com/documentation/soloist.",
     "Soloist es el reproductor oficial de Spotify sin interfaz. Oxytone lo ejecuta en segundo plano y lo controla. Descarga Soloist para tu sistema y genera una clave en developer.spotify.com/documentation/soloist."),
    ("Puste = wykryj automatycznie", "Empty = detect automatically", "Leer = automatisch erkennen", "Vacío = detectar automáticamente"),
    ("Ścieżka do programu Soloist", "Path to the Soloist program", "Pfad zum Soloist-Programm", "Ruta del programa Soloist"),
    ("Klucz API Soloist (zostaw puste, aby nie zmieniać)", "Soloist API key (leave empty to keep the current one)", "Soloist-API-Schlüssel (leer lassen, um ihn zu behalten)", "Clave API de Soloist (déjala vacía para no cambiarla)"),
    ("Klucz API: zapisany ✓ (wpisz nowy tylko, jeśli chcesz go zmienić)", "API key: saved ✓ (enter a new one only to change it)", "API-Schlüssel: gespeichert ✓ (nur zum Ändern einen neuen eingeben)", "Clave API: guardada ✓ (escribe una nueva solo para cambiarla)"),
    ("Klucz API: brak", "API key: missing", "API-Schlüssel: fehlt", "Clave API: no configurada"),
    ("Zapisz i uruchom", "Save & start", "Speichern & starten", "Guardar e iniciar"),
    ("Uruchamiam Soloist…", "Starting Soloist…", "Soloist wird gestartet…", "Iniciando Soloist…"),
    ("Pierwsze uruchomienie: otwórz Spotify na telefonie lub innym urządzeniu w tej samej sieci, kliknij ikonę urządzeń i wybierz „Oxytone”. Sesja zostanie zapamiętana.",
     "First run: open Spotify on your phone or another device on the same network, tap the devices icon and choose “Oxytone”. The session is remembered.",
     "Erster Start: Öffne Spotify auf dem Handy oder einem anderen Gerät im selben Netzwerk, tippe auf das Geräte-Symbol und wähle „Oxytone“. Die Sitzung wird gespeichert.",
     "Primera vez: abre Spotify en tu móvil u otro dispositivo de la misma red, toca el icono de dispositivos y elige «Oxytone». La sesión se recordará."),
    // ---- engine / backend messages
    ("Odtwarzacz nie jest uruchomiony", "The player is not running", "Der Player läuft nicht", "El reproductor no está en marcha"),
    ("Łączenie z Soloist…", "Connecting to Soloist…", "Verbinde mit Soloist…", "Conectando con Soloist…"),
    ("Spotify Soloist – gotowy", "Spotify Soloist – ready", "Spotify Soloist – bereit", "Spotify Soloist – listo"),
    ("Sparuj jednorazowo: otwórz Spotify (telefon lub PC w tej samej sieci), kliknij ikonę urządzeń i wybierz „Oxytone”",
     "Pair once: open Spotify (phone or PC on the same network), tap the devices icon and choose “Oxytone”",
     "Einmalig koppeln: Öffne Spotify (Handy oder PC im selben Netzwerk), tippe auf das Geräte-Symbol und wähle „Oxytone“",
     "Vincula una vez: abre Spotify (móvil o PC en la misma red), toca el icono de dispositivos y elige «Oxytone»"),
    ("Najpierw sparuj Soloist: w aplikacji Spotify wybierz urządzenie „Oxytone”", "Pair Soloist first: choose the “Oxytone” device in the Spotify app", "Koppel zuerst Soloist: Wähle in der Spotify-App das Gerät „Oxytone“", "Primero vincula Soloist: elige el dispositivo «Oxytone» en la app de Spotify"),
    ("Odtwarzacz nie jest gotowy – sprawdź Ustawienia", "The player is not ready – check Settings", "Der Player ist nicht bereit – prüfe die Einstellungen", "El reproductor no está listo – revisa los Ajustes"),
    ("Odtwarzacz się zamknął – uruchamiam ponownie…", "The player closed – restarting…", "Der Player wurde beendet – starte neu…", "El reproductor se cerró – reiniciando…"),
    ("{} – sprawdź Ustawienia", "{} – check Settings", "{} – prüfe die Einstellungen", "{} – revisa los Ajustes"),
    ("Brak soloist.exe i klucza API – uzupełnij je w Ustawieniach", "soloist.exe and the API key are missing – add them in Settings", "soloist.exe und der API-Schlüssel fehlen – trage sie in den Einstellungen ein", "Faltan soloist.exe y la clave API – añádelos en Ajustes"),
    ("Brak klucza API Soloist – wpisz go w Ustawieniach", "The Soloist API key is missing – enter it in Settings", "Der Soloist-API-Schlüssel fehlt – trage ihn in den Einstellungen ein", "Falta la clave API de Soloist – escríbela en Ajustes"),
    ("Nie znaleziono soloist.exe ({}) – wskaż ścieżkę w Ustawieniach", "soloist.exe not found ({}) – set the path in Settings", "soloist.exe nicht gefunden ({}) – gib den Pfad in den Einstellungen an", "No se encontró soloist.exe ({}) – indica la ruta en Ajustes"),
    ("Soloist nie wystartował: {}", "Soloist did not start: {}", "Soloist ist nicht gestartet: {}", "Soloist no se inició: {}"),
    ("Soloist: {}", "Soloist: {}", "Soloist: {}", "Soloist: {}"),
    ("błąd", "error", "Fehler", "error"),
    ("Brak połączenia ze Spotify – ponawiam…", "No connection to Spotify – retrying…", "Keine Verbindung zu Spotify – neuer Versuch…", "Sin conexión con Spotify – reintentando…"),
    ("Sesja wygasła: {}", "Session expired: {}", "Sitzung abgelaufen: {}", "La sesión ha caducado: {}"),
    ("zaloguj się ponownie", "log in again", "bitte erneut anmelden", "vuelve a iniciar sesión"),
    ("Logowanie nieudane: {}", "Login failed: {}", "Anmeldung fehlgeschlagen: {}", "Error al iniciar sesión: {}"),
    ("Wyszukiwanie: {}", "Search: {}", "Suche: {}", "Búsqueda: {}"),
    ("Polubione: {}", "Liked Songs: {}", "Lieblingssongs: {}", "Tus me gusta: {}"),
    ("Biblioteka: {}", "Library: {}", "Bibliothek: {}", "Biblioteca: {}"),
    ("Zmiana nazwy: {}", "Rename: {}", "Umbenennen: {}", "Cambiar nombre: {}"),
    ("Usuwanie playlisty: {}", "Deleting playlist: {}", "Playlist löschen: {}", "Eliminar playlist: {}"),
    ("Usuwanie z playlisty: {}", "Removing from playlist: {}", "Aus Playlist entfernen: {}", "Quitar de la playlist: {}"),
    ("Przenoszenie utworu: {}", "Moving song: {}", "Song verschieben: {}", "Mover canción: {}"),
    ("Usunięto playlistę z biblioteki", "Playlist removed from your library", "Playlist aus deiner Bibliothek entfernt", "Playlist eliminada de tu biblioteca"),
    ("Usunięto „{}” z playlisty", "Removed “{}” from the playlist", "„{}“ aus der Playlist entfernt", "Se quitó «{}» de la playlist"),
    ("Dodano „{}” do playlisty", "Added “{}” to the playlist", "„{}“ zur Playlist hinzugefügt", "Se añadió «{}» a la playlist"),
    ("Utworzono playlistę „{}”", "Created playlist “{}”", "Playlist „{}“ erstellt", "Playlist «{}» creada"),
    ("Nie udało się utworzyć playlisty: {}", "Could not create the playlist: {}", "Playlist konnte nicht erstellt werden: {}", "No se pudo crear la playlist: {}"),
    ("Nie udało się dodać do playlisty: {}", "Could not add to the playlist: {}", "Konnte nicht zur Playlist hinzufügen: {}", "No se pudo añadir a la playlist: {}"),
    ("nie można odtworzyć", "cannot be played", "kann nicht abgespielt werden", "no se puede reproducir"),
    ("pusta playlista", "empty playlist", "leere Playlist", "playlist vacía"),
    ("brak polubionych", "no liked songs", "keine Lieblingssongs", "no hay canciones que te gusten"),
    ("Brak utworów do odtworzenia", "Nothing to play", "Nichts zum Abspielen", "No hay nada que reproducir"),
    ("Radio: {}", "Radio: {}", "Radio: {}", "Radio: {}"),
    ("brak radia dla utworu", "no radio for this song", "kein Radio für diesen Song", "no hay radio para esta canción"),
    ("nieznany format radia", "unknown radio format", "unbekanntes Radioformat", "formato de radio desconocido"),
    ("utworu nie ma na tej playliście", "the song is not on this playlist", "der Song ist nicht in dieser Playlist", "la canción no está en esta playlist"),
    ("playlisty nie ma w bibliotece", "the playlist is not in your library", "die Playlist ist nicht in deiner Bibliothek", "la playlist no está en tu biblioteca"),
    ("nieoczekiwana odpowiedź przy tworzeniu playlisty", "unexpected reply while creating the playlist", "unerwartete Antwort beim Erstellen der Playlist", "respuesta inesperada al crear la playlist"),
    ("Spotify nie zwrócił danych dla {}", "Spotify returned no data for {}", "Spotify hat keine Daten für {} geliefert", "Spotify no devolvió datos para {}"),
    // ---- soloist process
    ("Nie można uruchomić {}: {}", "Cannot start {}: {}", "{} kann nicht gestartet werden: {}", "No se puede iniciar {}: {}"),
    ("kompilacja Soloist wygasła (90 dni) – pobierz nową wersję", "the Soloist build has expired (90 days) – download a new one", "der Soloist-Build ist abgelaufen (90 Tage) – lade eine neue Version herunter", "la versión de Soloist ha caducado (90 días) – descarga una nueva"),
    ("Soloist zakończył się ({}): {}", "Soloist exited ({}): {}", "Soloist wurde beendet ({}): {}", "Soloist terminó ({}): {}"),
    ("Soloist nie otworzył WebSocket API w ciągu 15 s", "Soloist did not open its WebSocket API within 15 s", "Soloist hat seine WebSocket-API nicht innerhalb von 15 s geöffnet", "Soloist no abrió su API WebSocket en 15 s"),
    ("Połączenie z Soloist zostało zamknięte", "The connection to Soloist was closed", "Die Verbindung zu Soloist wurde geschlossen", "Se cerró la conexión con Soloist"),
    ("Soloist połączony", "Soloist connected", "Soloist verbunden", "Soloist conectado"),
    // ---- core / web api
    ("port 8898 zajęty – zamknij inne programy logujące do Spotify", "port 8898 is busy – close other apps that log in to Spotify", "Port 8898 ist belegt – schließe andere Apps, die sich bei Spotify anmelden", "el puerto 8898 está ocupado – cierra otras apps que inicien sesión en Spotify"),
    ("Przekroczono czas logowania (5 min)", "Login timed out (5 min)", "Zeitüberschreitung bei der Anmeldung (5 Min.)", "Se agotó el tiempo para iniciar sesión (5 min)"),
    ("Spotify nie zwrócił refresh tokenu", "Spotify did not return a refresh token", "Spotify hat kein Refresh-Token geliefert", "Spotify no devolvió un token de actualización"),
    ("Spotify jest przeciążony – spróbuj za chwilę ({})", "Spotify is busy – try again in a moment ({})", "Spotify ist überlastet – versuche es gleich noch einmal ({})", "Spotify está saturado – inténtalo en un momento ({})"),
    ("nie udało się odczytać nazwy użytkownika (HTTP {})", "could not read the username (HTTP {})", "Benutzername konnte nicht gelesen werden (HTTP {})", "no se pudo leer el nombre de usuario (HTTP {})"),
    ("Spotify jest przeciążony – nie udało się odczytać nazwy użytkownika, spróbuj ponownie", "Spotify is busy – could not read the username, please try again", "Spotify ist überlastet – Benutzername konnte nicht gelesen werden, bitte erneut versuchen", "Spotify está saturado – no se pudo leer el nombre de usuario, inténtalo de nuevo"),
    ("odświeżenie tokenu nieudane (HTTP {}) – zaloguj się ponownie", "token refresh failed (HTTP {}) – log in again", "Token-Aktualisierung fehlgeschlagen (HTTP {}) – bitte erneut anmelden", "no se pudo renovar el token (HTTP {}) – vuelve a iniciar sesión"),
    ("Spotify odrzucił logowanie: {}", "Spotify rejected the login: {}", "Spotify hat die Anmeldung abgelehnt: {}", "Spotify rechazó el inicio de sesión: {}"),
    ("nieprawidłowy parametr state w przekierowaniu", "invalid state parameter in the redirect", "ungültiger state-Parameter in der Weiterleitung", "parámetro state no válido en la redirección"),
    ("Spotify ogranicza zapytania (429), spróbuj za {} s", "Spotify is rate limiting (429), try again in {} s", "Spotify begrenzt Anfragen (429), versuche es in {} s erneut", "Spotify está limitando las peticiones (429), inténtalo en {} s"),
    // ---- built-in player
    ("Odtwarzanie muzyki", "Music playback", "Musikwiedergabe", "Reproducción de música"),
    ("Wbudowany", "Built-in", "Integriert", "Integrado"),
    ("Soloist", "Soloist", "Soloist", "Soloist"),
    ("Silnik Oxytone – nic nie trzeba instalować. Utwory są pobierane i odszyfrowywane w aplikacji.",
     "Oxytone engine – nothing to install. Songs are fetched and decrypted inside the app.",
     "Oxytone-Engine – nichts zu installieren. Titel werden in der App geladen und entschlüsselt.",
     "Motor de Oxytone: no hay que instalar nada. Las canciones se descargan y descifran en la app."),
    ("Opcjonalny zewnętrzny odtwarzacz Spotify. Wymaga ścieżki do programu i klucza API.",
     "Optional external Spotify player. Requires the program path and an API key.",
     "Optionaler externer Spotify-Player. Erfordert den Programmpfad und einen API-Schlüssel.",
     "Reproductor externo opcional de Spotify. Requiere la ruta del programa y una clave API."),
    ("Wbudowany odtwarzacz – gotowy", "Built-in player – ready", "Integrierter Player – bereit", "Reproductor integrado – listo"),
    ("Jakość dźwięku", "Audio quality", "Klangqualität", "Calidad de audio"),
    ("Wybierz jakość strumienia. Wyższe jakości mogą być niedostępne na darmowym koncie – wtedy odtwarzacz użyje najlepszej dostępnej.",
     "Choose the stream quality. Higher qualities may be unavailable on a free account – the player then uses the best available one.",
     "Wähle die Stream-Qualität. Höhere Qualitäten sind mit einem kostenlosen Konto eventuell nicht verfügbar – der Player nutzt dann die beste verfügbare.",
     "Elige la calidad del stream. Las calidades más altas pueden no estar disponibles en una cuenta gratuita; el reproductor usará entonces la mejor disponible."),
    ("Automatyczna", "Automatic", "Automatisch", "Automática"),
    ("Bezstratna (FLAC)", "Lossless (FLAC)", "Verlustfrei (FLAC)", "Sin pérdida (FLAC)"),
    ("Wysoka (320 kbps)", "High (320 kbps)", "Hoch (320 kbps)", "Alta (320 kbps)"),
    ("Normalna (160 kbps)", "Normal (160 kbps)", "Normal (160 kbps)", "Normal (160 kbps)"),
    ("Niska (96 kbps)", "Low (96 kbps)", "Niedrig (96 kbps)", "Baja (96 kbps)"),
    ("Aktualny strumień: {}", "Current stream: {}", "Aktueller Stream: {}", "Stream actual: {}"),
    ("Ustawienia Soloist", "Soloist settings", "Soloist-Einstellungen", "Ajustes de Soloist"),
    ("Błąd dekodowania: {}", "Decoding error: {}", "Dekodierungsfehler: {}", "Error de decodificación: {}"),
    ("Błąd odtwarzania: {}", "Playback error: {}", "Wiedergabefehler: {}", "Error de reproducción: {}"),
    ("Błąd odtwarzacza audio: {}", "Audio player error: {}", "Audio-Player-Fehler: {}", "Error del reproductor de audio: {}"),
    ("Urządzenie audio zostało odłączone – ponawiam odtwarzanie…", "The audio device was disconnected – retrying playback…", "Das Audiogerät wurde getrennt – Wiedergabe wird erneut versucht…", "El dispositivo de audio se desconectó; reintentando la reproducción…"),
    ("Przenoszenie odtwarzania między urządzeniami wymaga silnika Soloist.", "Moving playback between devices requires the Soloist engine.", "Das Verschieben der Wiedergabe zwischen Geräten erfordert die Soloist-Engine.", "Mover la reproducción entre dispositivos requiere el motor Soloist."),
    ("DJ mówi", "DJ is talking", "DJ spricht", "El DJ está hablando"),
    ("Głos DJ-a", "DJ voice", "DJ-Stimme", "Voz del DJ"),
    ("Niech DJ wybierze", "Let the DJ pick", "DJ wählen lassen", "Que elija el DJ"),
    ("Zmień klimat", "Change the vibe", "Stimmung wechseln", "Cambiar de ambiente"),
    ("Na antenie", "On air", "Auf Sendung", "En directo"),
    ("Wstrzymane", "Paused", "Pausiert", "En pausa"),
    ("Prośba wysłana", "Request sent", "Anfrage gesendet", "Petición enviada"),
    ("DJ dobiera muzykę…", "DJ is choosing music…", "DJ sucht Musik aus…", "El DJ está eligiendo música…"),
    ("Chwila, szukam czegoś dla Ciebie.", "One moment, finding something for you.", "Moment, ich suche etwas für dich.", "Un momento, busco algo para ti."),
    ("Powiedz DJ-owi, na co masz ochotę.", "Tell the DJ what you're in the mood for.", "Sag dem DJ, worauf du Lust hast.", "Dile al DJ qué te apetece."),
    ("Ułoży set, zapowie go głosem i będzie dobierał kolejne utwory, dopóki go nie zatrzymasz.", "It builds a set, introduces it out loud and keeps picking songs until you stop it.", "Er stellt ein Set zusammen, moderiert es und sucht weiter Songs aus, bis du ihn stoppst.", "Prepara una sesión, la presenta con su voz y sigue eligiendo canciones hasta que lo pares."),
    ("Na co masz ochotę?", "What are you in the mood for?", "Worauf hast du Lust?", "¿Qué te apetece?"),
    ("Wyślij", "Send", "Senden", "Enviar"),
    ("{} / 500", "{} / 500", "{} / 500", "{} / 500"),
    ("Poproś DJ-a: „{}”", "Ask the DJ: “{}”", "DJ fragen: „{}“", "Pedir al DJ: «{}»"),
    ("Synthwave na późną noc", "Late night synthwave", "Synthwave für die späte Nacht", "Synthwave para la madrugada"),
    ("Melodyjne techno na poranny trening", "Melodic techno for a morning workout", "Melodic Techno fürs Morgentraining", "Techno melódico para entrenar por la mañana"),
    ("Moje dawne ulubione", "Play my old favorites", "Meine alten Lieblingssongs", "Mis favoritas de antes"),
    ("Nowi artyści, którzy mi się spodobają", "Find new artists I might like", "Neue Künstler, die mir gefallen könnten", "Artistas nuevos que me puedan gustar"),
    ("Spokojny jazz do gotowania", "Chill jazz for cooking", "Entspannter Jazz zum Kochen", "Jazz tranquilo para cocinar"),
    ("Twój set jest gotowy.", "Your set is ready.", "Dein Set ist fertig.", "Tu sesión está lista."),
    ("Części zapowiedzi nie udało się pobrać. Muzyka gra dalej.", "Some DJ speech is unavailable. The music goes on.", "Ein Teil der Ansagen fehlt. Die Musik läuft weiter.", "Faltan algunas locuciones del DJ. La música sigue."),
    ("DJ sam układa kolejność utworów.", "The DJ decides the order of songs.", "Der DJ bestimmt die Reihenfolge der Songs.", "El DJ decide el orden de las canciones."),
    ("Wpisz prośbę, do 500 znaków.", "Type a request of up to 500 characters.", "Gib eine Anfrage mit bis zu 500 Zeichen ein.", "Escribe una petición de hasta 500 caracteres."),
    ("Prośby do DJ-a działają z wbudowanym silnikiem. Zmienisz go w Ustawieniach.", "Requests to the DJ need the built-in engine. You can switch to it in Settings.", "Anfragen an den DJ brauchen die integrierte Engine. Du kannst sie in den Einstellungen wählen.", "Las peticiones al DJ necesitan el motor integrado. Puedes cambiarlo en Ajustes."),
    ("DJ nie odpowiedział na czas. Spróbuj ponownie.", "The DJ took too long to answer. Try again.", "Der DJ hat nicht rechtzeitig geantwortet. Versuch es noch einmal.", "El DJ tardó demasiado en responder. Inténtalo de nuevo."),
    ("DJ jest niedostępny na tym koncie lub w tym kraju.", "The DJ is unavailable for this account or country.", "Der DJ ist für dieses Konto oder Land nicht verfügbar.", "El DJ no está disponible para esta cuenta o país."),
    ("Nie udało się połączyć z DJ-em. Spróbuj ponownie.", "Couldn't reach the DJ. Try again.", "Der DJ ist nicht erreichbar. Versuch es noch einmal.", "No se pudo contactar con el DJ. Inténtalo de nuevo."),
    ("DJ nie znalazł utworów. Spróbuj innej prośby.", "The DJ found no songs. Try another request.", "Der DJ hat keine Songs gefunden. Versuch eine andere Anfrage.", "El DJ no encontró canciones. Prueba con otra petición."),
    ("Nie udało się wczytać utworów DJ-a. Spróbuj ponownie.", "Couldn't load the DJ's songs. Try again.", "Die Songs des DJs konnten nicht geladen werden. Versuch es noch einmal.", "No se pudieron cargar las canciones del DJ. Inténtalo de nuevo."),
    ("DJ nie ma teraz kolejnego setu.", "The DJ has no further set right now.", "Der DJ hat gerade kein weiteres Set.", "El DJ no tiene otra sesión por ahora."),
    ("Spotify nie włączył próśb do DJ-a na tym koncie.", "Spotify hasn't enabled DJ requests for this account.", "Spotify hat DJ-Anfragen für dieses Konto nicht freigeschaltet.", "Spotify no ha activado las peticiones al DJ en esta cuenta."),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_match_in_every_language() {
        for (key, en, de, es) in ROWS {
            let n = key.matches("{}").count();
            for t in [en, de, es] {
                assert_eq!(t.matches("{}").count(), n, "placeholder mismatch for {key:?}");
            }
        }
    }

    #[test]
    fn catalog_has_no_unicode_replacement_characters() {
        for (key, row) in table() {
            for text in [*key, row.0, row.1, row.2, row.3] {
                assert!(!text.contains('\u{fffd}'), "invalid catalog text: {text:?}");
            }
        }
    }

    #[test]
    fn literal_translation_calls_have_catalog_entries() {
        let count = table()["{} odtw."];
        assert_eq!([count.0, count.1, count.2, count.3],
            ["{} odtw.", "{} plays", "{} Wiedergaben", "{} reproducciones"]);
        let startup = table()["Uruchamianie Soloist…"];
        assert_eq!([startup.0, startup.1, startup.2, startup.3],
            ["Uruchamianie Soloist…", "Starting Soloist…", "Soloist wird gestartet…", "Iniciando Soloist…"]);
    }

    #[test]
    fn every_supported_language_has_nonempty_translations() {
        for (key, en, de, es) in ROWS {
            for (language, text) in [("en", *en), ("de", *de), ("es", *es)] {
                assert!(!text.trim().is_empty(), "empty {language} translation for {key:?}");
                assert_eq!(
                    text.matches("{}").count(),
                    key.matches("{}").count(),
                    "placeholder mismatch in {language} for {key:?}"
                );
            }
        }
    }

    #[test]
    fn trf_inserts_values() {
        set(Lang::En);
        assert_eq!(trf("{} utworów", &[&12]), "12 songs");
        set(Lang::Pl);
        assert_eq!(trf("{} utworów", &[&12]), "12 utworów");
        for (lang, expected) in [
            (Lang::En, "1 h 5 min"),
            (Lang::Pl, "1 godz. 5 min"),
            (Lang::De, "1 Std. 5 Min."),
            (Lang::Es, "1 h 5 min"),
        ] {
            set(lang);
            assert_eq!(trf("{} godz. {} min", &[&1, &5]), expected);
        }
        set(Lang::En);
    }
}
