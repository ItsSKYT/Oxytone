//! Fictional content for `--demo`: shows the whole interface without an account or network.

use std::sync::Arc;

use crate::i18n::{tr, trf};
use crate::model::*;

const ARTISTS: [&str; 10] = [
    "Nina Zawrat", "Port Osiem", "Lato w Kłodzku", "The Paper Lanterns", "Ósma Rano",
    "Mirela Voss", "Kwartet Podwórkowy", "Glasshouse Radio", "Tomek i Fale", "Halina Mróz",
];
const SONGS: [&str; 24] = [
    "Ostatni tramwaj", "Blue Kitchen Light", "Sól na szybie", "Northbound", "Kasztany",
    "Slow Elevator", "Nie dzwoń przed ósmą", "Paper Boats", "Dach", "Every Second Sunday",
    "Mgła nad Odrą", "Telephone Wires", "Zimne ognie", "Half a Mile", "Echo w bramie",
    "Good Morning, Marta", "Winda na strych", "Low Tide", "Papierosy i mandarynki", "Copper Rooftops",
    "Drugie piętro", "The Long Way Home", "Cicho", "Window Seat",
];
const ALBUMS: [&str; 8] = [
    "Mieszkanie 14", "Glass Season", "Kable i korzenie", "Sundays Only", "Wszystkie okna",
    "Postcards", "Dwie strony", "Night Bus Atlas",
];
const LISTS: [&str; 8] = [
    "Kawa i deszcz", "Do biegania", "Late Desk", "Polskie wieczory", "Gotowanie w sobotę",
    "Focus, no vocals", "Trasa nad morze", "Winyle taty",
];

fn cover_url(n: usize) -> Option<Str> {
    Some(format!("demo:{n}").into())
}

pub fn track(i: usize) -> Track {
    let i = i % 240;
    let (a, al) = (i * 7 % ARTISTS.len(), i * 5 % ALBUMS.len());
    Track {
        id: format!("demo{i}").into(),
        uri: format!("spotify:track:demo{i}").into(),
        name: SONGS[i % SONGS.len()].into(),
        artists: ARTISTS[a].into(),
        artist_id: Some(format!("{a}").into()),
        album: ALBUMS[al].into(),
        album_id: Some(format!("{al}").into()),
        duration_ms: 150_000 + (i as u32 * 7919 % 140) * 1000,
        image: cover_url(al),
        explicit: i % 9 == 4,
    }
}

fn card(kind: CardKind, i: usize) -> Card {
    let (title, subtitle, img) = match kind {
        CardKind::Playlist => (LISTS[i % 8], format!("{} • Kaja", tr("Playlista")), 8 + i % 8),
        CardKind::Album => (ALBUMS[i % 8], format!("{} • {}", 2016 + i, ARTISTS[i * 3 % 10]), i % 8),
        CardKind::Artist => (ARTISTS[i % 10], tr("Wykonawca").to_string(), 16 + i % 10),
        CardKind::Show => (["Rozmowy przy zlewie", "Field Notes"][i % 2], tr("Podcast").to_string(), 26 + i % 2),
    };
    Card { kind, id: format!("{i}").into(), title: title.into(), subtitle: subtitle.into(), image: cover_url(img) }
}

fn cards(kind: CardKind, n: usize) -> Vec<Card> {
    (0..n).map(|i| card(kind, i)).collect()
}

pub fn page(route: &Route) -> Option<PageData> {
    let list = |title: &str, label: &str, image, n: usize, from: usize| {
        PageData::Tracks(TrackListPage {
            title: title.into(),
            subtitle: trf("{} utworów", &[&n]).into(),
            kind_label: label.into(),
            image,
            tracks: Arc::new((from..from + n).map(track).collect()),
            loading_more: false,
        })
    };
    let ix = |id: &Str| id.parse::<usize>().unwrap_or(0);
    Some(match route {
        Route::Home => PageData::Home(HomePage {
            greeting_name: "Kaja".into(),
            recent: (3..13).map(track).collect(),
            top_tracks: Vec::new(),
            top_artists: cards(CardKind::Artist, 10),
            playlists: cards(CardKind::Playlist, 8),
            new_releases: cards(CardKind::Album, 8),
            recent_contexts: vec![
                card(CardKind::Playlist, 0),
                card(CardKind::Album, 1),
                card(CardKind::Artist, 5),
                card(CardKind::Playlist, 3),
                card(CardKind::Album, 4),
                card(CardKind::Playlist, 6),
                card(CardKind::Album, 7),
            ],
        }),
        Route::Library => PageData::Library(LibraryPage {
            playlists: cards(CardKind::Playlist, 8),
            albums: cards(CardKind::Album, 8),
            artists: cards(CardKind::Artist, 10),
            shows: cards(CardKind::Show, 2),
        }),
        Route::Liked => list(tr("Polubione utwory"), tr("Playlista"), None, 140, 0),
        Route::Playlist(id) => list(LISTS[ix(id) % 8], tr("Playlista"), cover_url(8 + ix(id) % 8), 36, ix(id) * 11),
        Route::Album(id) => list(ALBUMS[ix(id) % 8], tr("Album"), cover_url(ix(id) % 8), 11, ix(id) * 13),
        Route::Show(id) => list(["Rozmowy przy zlewie", "Field Notes"][ix(id) % 2], tr("Podcast"), cover_url(26 + ix(id) % 2), 9, 50),
        Route::Artist(id) => PageData::Artist(ArtistPage {
            name: ARTISTS[ix(id) % 10].into(),
            image: cover_url(16 + ix(id) % 10),
            followers: 48_213,
            top_tracks: (0..10).map(|i| track(i * 10 + ix(id))).collect(),
            albums: cards(CardKind::Album, 5),
            singles: cards(CardKind::Album, 3),
            compilations: Vec::new(),
            appears_on: Vec::new(),
            related: cards(CardKind::Artist, 8),
            bio: tr("Postać wymyślona na potrzeby trybu demo.").into(),
        }),
        _ => return None,
    })
}

/// A DJ set: a welcome, three songs, another line, three more songs.
pub fn dj(seed: usize, asked: bool) -> crate::dj::Page {
    let lines = if asked {
        [
            "Got it. Slow lights, wet asphalt, synths that never quite resolve. Here's something for the drive home.",
            "That one always sounds better after midnight. Let's stay in that lane a little longer.",
        ]
    } else {
        [
            "Hey Kaja, good to have you back. You've had this artist on repeat all week, so let's start right there.",
            "Switching gears. Here are a few songs you loved two winters ago and haven't touched since.",
        ]
    };
    let mut page = crate::dj::Page::default();
    for (n, text) in lines.into_iter().enumerate() {
        let t = crate::dj::clip_track(text, 9000, None);
        page.clips.insert(t.uri.clone(), crate::dj::Clip { audio: Default::default(), text: text.into() });
        page.tracks.push(t);
        page.tracks.extend((0..3).map(|i| track(seed * 31 + n * 11 + i * 7)));
    }
    page
}

pub fn search(q: &str) -> SearchPage {
    SearchPage {
        query: q.into(),
        tracks: (5..20).map(track).collect(),
        artists: cards(CardKind::Artist, 6),
        albums: cards(CardKind::Album, 7),
        playlists: cards(CardKind::Playlist, 5),
        shows: Vec::new(),
    }
}

pub fn lyrics(id: &Str) -> LyricsData {
    const L: [&str; 12] = [
        "Na stole stygnie druga kawa", "za oknem jedzie nocny wóz", "ktoś w bramie cicho nuci",
        "to samo, co przed rokiem", "", "A miasto świeci do połowy", "a reszta śpi na siebie zła",
        "zostaw światło w kuchni", "wrócę, zanim zgaśnie", "", "Zostaw światło w kuchni", "wrócę, zanim zgaśnie",
    ];
    LyricsData {
        track_id: id.clone(),
        lines: (0..48).map(|i| (i as u32 * 4200, L[i % 12].into())).collect(),
        synced: true,
        provider: "demo".into(),
    }
}

pub fn stats() -> crate::stats::Stats {
    let mut s = crate::stats::Stats::default();
    let (y, m, d, _) = crate::platform::local_time();
    let today = crate::stats::to_days((y, m, d));
    for ago in 0..126i64 {
        let (y, m, d) = crate::stats::from_days(today - ago);
        let n = if ago % 11 == 10 { 0 } else { (ago * 37 % 17) as usize + 3 };
        for i in 0..n {
            let t = track((i * i + ago as usize * 3) % 60);
            s.begin();
            s.listen(&t, t.duration_ms, (y, m, d, [8, 9, 13, 17, 18, 21, 21, 22, 22, 23][i % 10]));
        }
    }
    s
}

/// A geometric cover (PNG): two-colour stripes, discs or blocks picked by `n`.
pub fn cover(n: usize) -> Vec<u8> {
    const P: [([u8; 3], [u8; 3], [u8; 3]); 9] = [
        ([232, 93, 58], [250, 220, 180], [60, 20, 40]),
        ([28, 84, 110], [240, 196, 80], [230, 240, 238]),
        ([244, 178, 190], [150, 30, 60], [255, 244, 230]),
        ([36, 60, 44], [214, 226, 150], [240, 110, 70]),
        ([240, 232, 214], [40, 40, 48], [220, 70, 60]),
        ([92, 52, 130], [255, 170, 90], [245, 230, 250]),
        ([250, 200, 70], [30, 60, 120], [250, 250, 240]),
        ([20, 24, 40], [120, 190, 230], [250, 120, 150]),
        ([170, 200, 190], [70, 90, 110], [250, 240, 220]),
    ];
    let (a, b, d) = P[n % 9];
    const S: i32 = 300;
    let img = image::RgbImage::from_fn(S as u32, S as u32, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let r2 = |cx: i32, cy: i32| (x - cx).pow(2) + (y - cy).pow(2);
        image::Rgb(match n % 5 {
            0 if r2(200, 190) < 9000 => d,
            0 => if y > 190 { b } else { a },
            1 => if r2(0, 300) % 24_000 < 12_000 { a } else { b },
            2 if r2(150, 150) < 2500 => d,
            2 => if (x + y) / 50 % 2 == 0 { a } else { b },
            3 => match (x / 100 + y / 100 * 2) % 3 { 0 => a, 1 => b, _ => d },
            _ if x > 90 && x < 210 && y > 60 => b,
            _ if r2(150, 70) < 3600 => d,
            _ => a,
        })
    });
    let mut out = std::io::Cursor::new(Vec::new());
    let _ = img.write_to(&mut out, image::ImageFormat::Png);
    out.into_inner()
}
