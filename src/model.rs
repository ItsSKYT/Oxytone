//! Lightweight data types shared between the backend and the UI.
//! Everything here is plain data: cheap to clone (strings are `SharedString`-like Arcs).

use std::sync::Arc;

pub type Str = Arc<str>;

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: Str,
    pub uri: Str,
    pub name: Str,
    pub artists: Str,
    pub artist_id: Option<Str>,
    pub album: Str,
    pub album_id: Option<Str>,
    pub duration_ms: u32,
    /// Small cover (~64px) used in lists and the player bar.
    pub image: Option<Str>,
    pub explicit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CardKind {
    Playlist,
    Album,
    Artist,
    Show,
}

#[derive(Clone, Debug)]
pub struct Card {
    pub kind: CardKind,
    pub id: Str,
    pub title: Str,
    pub subtitle: Str,
    pub image: Option<Str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn cycle(self) -> Self {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PlaybackState {
    pub track: Option<Track>,
    pub playing: bool,
    pub loading: bool,
    pub position_ms: u32,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub volume: u16,
    /// Tracks the user explicitly queued ("Dodaj do kolejki").
    pub user_queue: Vec<Track>,
    /// Next tracks from the current context (album / playlist), max ~50.
    pub upcoming: Vec<Track>,
    pub context_name: Option<Str>,
    /// Spotify (Soloist) drives playback: DJ, a session taken over from another device, or the
    /// last session restored at start-up. Next/previous/queue then go to Spotify.
    pub native: bool,
    /// The current context is Spotify's AI DJ.
    pub is_dj: bool,
    /// Another device is playing right now (offer "listen here").
    pub elsewhere: bool,
    /// 0 = off, 1 = shuffle, 2 = smart shuffle.
    pub shuffle_mode: u8,
    /// Ids of tracks smart shuffle added as recommendations.
    pub recommended: Vec<Str>,
    /// Selected streaming format label for the built-in engine (e.g. "FLAC 16-bit • 44.1 kHz").
    pub format: Option<Str>,
    pub sleep: Sleep,
    /// A–B repeat points in ms.
    pub ab: (Option<u32>, Option<u32>),
}

/// Sleep timer.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Sleep {
    #[default]
    Off,
    EndOfTrack,
    At(std::time::Instant),
}

/// User preferences edited in the UI and stored by the backend.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub theme: String,
    /// Colour the app after the current cover.
    pub cover_accent: bool,
    pub eq_on: bool,
    pub eq_gains: [f32; 12],
    pub effect: usize,
    /// Audio output id; None = system default.
    pub output: Option<String>,
    /// Ask LRCLIB when Spotify has no lyrics.
    pub lrclib: bool,
    pub discord_id: String,
    pub local_dir: Option<String>,
    /// Keep local listening statistics.
    pub stats: bool,
    pub show_library: bool,
    pub show_deck: bool,
    /// Let the DJ talk between songs.
    pub dj_voice: bool,
    pub connect_receiver: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: "indigo".into(),
            cover_accent: false,
            eq_on: false,
            eq_gains: [0.; 12],
            effect: 0,
            output: None,
            lrclib: true,
            discord_id: String::new(),
            local_dir: None,
            stats: true,
            show_library: true,
            show_deck: true,
            dj_voice: true,
            connect_receiver: false,
        }
    }
}

/// Files from the user's own folder use `local:<path>` as URI.
pub const LOCAL: &str = "local:";
/// Lines spoken by the DJ, queued between its songs.
pub const CLIP: &str = "oxytone:dj:";

impl Track {
    /// Not a Spotify item: the user's own file or the DJ's voice.
    pub fn is_local(&self) -> bool {
        self.uri.starts_with(LOCAL) || self.is_clip()
    }

    pub fn is_clip(&self) -> bool {
        self.uri.starts_with(CLIP)
    }
}

/// What the DJ page shows, oldest line first.
#[derive(Clone, Debug, Default)]
pub struct DjView {
    /// A set is being prepared.
    pub busy: bool,
    pub feed: Vec<DjLine>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DjLine {
    /// The user's request.
    You(Str),
    /// Spoken by the DJ.
    Voice(Str),
    Note(Str),
    Error(Str),
}

/// Spotify's AI DJ is a per-user playlist.
pub const DJ_PLAYLIST_ID: &str = "37i9dQZF1EYkqdzj48dyYq";
pub const DJ_URI: &str = "spotify:playlist:37i9dQZF1EYkqdzj48dyYq";

/// What a page (route) shows. Used both as navigation key and API request.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Home,
    Search,
    Library,
    Liked,
    Playlist(Str),
    Album(Str),
    Artist(Str),
    Show(Str),
    #[allow(dead_code)] // reserved for a full-page queue view
    Queue,
    Settings,
    /// Full-screen lyrics of the current track.
    Lyrics,
    /// Spotify's AI DJ.
    Dj,
    /// Equalizer, effects and output device.
    Sound,
    /// Listening statistics (kept on this computer only).
    Stats,
    /// Audio files from a folder on this computer.
    Local,
}

/// Lyrics as returned by Spotify for a track (displayed in-app only).
#[derive(Clone, Debug)]
pub struct LyricsData {
    #[allow(dead_code)]
    pub track_id: Str,
    /// (start time in ms, line text). Start is 0 for unsynced lyrics.
    pub lines: Vec<(u32, Str)>,
    pub synced: bool,
    pub provider: Str,
}

#[derive(Clone, Debug)]
pub struct TrackListPage {
    pub title: Str,
    pub subtitle: Str,
    pub kind_label: Str,
    pub image: Option<Str>,
    pub tracks: Arc<Vec<Track>>,
    /// True while more pages are still being downloaded.
    pub loading_more: bool,
}

#[derive(Clone, Debug, Default)]
pub struct HomePage {
    pub greeting_name: Str,
    pub recent: Vec<Track>,
    pub top_tracks: Vec<Track>,
    pub top_artists: Vec<Card>,
    pub playlists: Vec<Card>,
    pub new_releases: Vec<Card>,
    /// Recently played playlists / albums / artists (from Spotify's play history).
    pub recent_contexts: Vec<Card>,
}

#[derive(Clone, Debug, Default)]
pub struct LibraryPage {
    pub playlists: Vec<Card>,
    pub albums: Vec<Card>,
    pub artists: Vec<Card>,
    pub shows: Vec<Card>,
}

#[derive(Clone, Debug)]
pub struct ArtistPage {
    pub name: Str,
    pub image: Option<Str>,
    pub followers: u64,
    pub top_tracks: Vec<Track>,
    pub albums: Vec<Card>,
    pub singles: Vec<Card>,
    pub compilations: Vec<Card>,
    /// Releases of other artists this artist appears on.
    pub appears_on: Vec<Card>,
    pub related: Vec<Card>,
    /// Artist biography (plain text, may be empty).
    pub bio: Str,
}

#[derive(Clone, Debug, Default)]
pub struct SearchPage {
    pub query: Str,
    pub tracks: Vec<Track>,
    pub artists: Vec<Card>,
    pub albums: Vec<Card>,
    pub playlists: Vec<Card>,
    pub shows: Vec<Card>,
}

#[derive(Clone, Debug)]
pub enum PageData {
    Home(HomePage),
    Library(LibraryPage),
    Tracks(TrackListPage),
    Artist(ArtistPage),
    Search(SearchPage),
}

/// A Spotify Connect device of the account.
#[derive(Clone, Debug)]
pub struct ConnectDevice {
    pub id: Str,
    pub name: Str,
    /// COMPUTER, SMARTPHONE, SPEAKER, TV, …
    pub kind: Str,
    pub volume: Option<u8>,
    pub is_active: bool,
}

/// A friend's current/last played track (friend activity panel).
#[derive(Clone, Debug)]
pub struct FriendActivity {
    pub name: Str,
    pub image: Option<Str>,
    pub track_uri: Str,
    pub track_name: Str,
    pub artist_name: Str,
    pub context_name: Str,
    pub timestamp_ms: u64,
}

pub fn fmt_duration(ms: u32) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
