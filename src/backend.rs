//! Backend: runs on a small tokio runtime in its own thread.
//! Owns Oxytone's own Spotify core (login + internal API), the Soloist player, the queue and the Web API client.
//! The UI talks to it only through `Cmd` (in) and `Event` (out).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Result, anyhow};
use futures::channel::mpsc::UnboundedSender;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use tokio::sync::{Semaphore, mpsc};

use crate::api::Api;
use crate::core::Core;
use crate::model::*;

#[derive(Debug)]
pub enum Cmd {
    Login,
    Logout,
    Load(Route),
    Search(String),
    PlayTracks {
        tracks: Arc<Vec<Track>>,
        index: usize,
        context: Option<Str>,
        context_uri: Option<Str>,
    },
    TogglePlay,
    Pause,
    Next,
    Prev,
    Seek(u32),
    SetVolume(u16),
    ToggleShuffle,
    CycleRepeat,
    Enqueue(Track),
    /// Jump to the i-th entry of the combined "next up" list (user queue first).
    JumpInQueue(usize),
    SetSaved(Str, bool),
    Follow(CardKind, Str, bool),
    /// Download a cover and shrink it to at most `px` x `px` (decoded off the UI thread).
    FetchImage(Str, u32),
    /// Remember the UI language.
    SetLanguage(String),
    /// Rebuild the liked / in-playlist index.
    RefreshIndex,
    /// Full metadata for tracks Soloist reported without it (playback on another device).
    TrackMeta(Vec<Track>),
    /// Fetch friend activity.
    LoadFriends,
    /// Restart the playback engine (after Soloist crashed).
    RestartEngine,
    /// Retry the automatic login (network was down).
    RetryLogin,
    /// Let Spotify play a whole context itself (used for the AI DJ).
    PlayContext(String),
    /// Ask the DJ for a set: a typed request, or None to let it pick.
    Dj(Option<String>),
    /// Go to the DJ's next segment.
    DjSkip,
    /// Move playback from another device to Oxytone ("listen here").
    TakeOver,
    /// Fetch the account's Spotify Connect devices.
    LoadDevices,
    /// Put a track right after the current one.
    PlayNext(Track),
    /// Drop the i-th entry of the combined "next up" list.
    RemoveFromQueue(usize),
    SetSleep(Sleep),
    /// A–B repeat points in ms.
    SetAb(Option<u32>, Option<u32>),
    /// Store and apply the user's preferences.
    SetPrefs(Prefs),
    /// List the audio outputs.
    LoadOutputs,
    LoadStats,
    ClearStats,
    /// Ask GitHub for a newer release.
    CheckUpdate,
    /// Remove everything added with "Add to queue".
    ClearQueue,
    /// Remember the window placement: x, y, width, height, maximized.
    SaveWindow([f32; 4], bool),
    /// Remember the library sidebar width.
    SaveSidebar(f32),
    /// Move playback to a Connect device (device id).
    TransferTo(Str),
    /// Smart shuffle recommendations arrived for queue generation `gen`.
    SmartRecs {
        generation: u64,
        recs: Vec<Track>,
    },
    /// Load a playlist / album / artist / liked songs and start playing it from the top.
    PlayRoute(Route),
    /// Start a radio (inspired-by mix) from a track.
    PlayRadio(Track),
    RenamePlaylist(Str, String),
    DeletePlaylist(Str),
    RemoveFromPlaylist(Str, Track),
    /// Move a track inside a playlist: (playlist id, from index, insert-before index).
    MovePlaylistItem(Str, usize, usize),
    /// Fetch lyrics: Spotify, then (if allowed) LRCLIB.
    LoadLyrics(Track),
    /// Create a playlist (name) and optionally add a first track.
    CreatePlaylist(String, Option<Track>),
    /// Add a track to an existing playlist (playlist id, track).
    AddToPlaylist(Str, Track),
    /// Save Soloist settings and (re)start the playback engine.
    ConfigureSoloist {
        path: String,
        key: String,
    },
    /// Soloist cache size in MB (applies when the player restarts).
    SetSoloistCache(u32),
    /// Pick the playback engine (built-in or Soloist).
    SetEngine(EngineKind),
    /// Preferred streaming audio quality.
    SetAudioQuality(crate::audio::AudioQuality),
    // internal
    /// Interactive login finished: refresh token or error text.
    LoginFinished(Result<String, String>),
    /// Event from the Soloist started as generation `.0` (older generations are ignored).
    Solo(u64, crate::soloist::SoloEvent),
    /// A DJ set arrived; `append` continues the current one.
    DjPage {
        gen_: u64,
        append: bool,
        page: Result<crate::dj::Page, String>,
    },
    /// Built-in engine finished downloading/decrypting a track for generation `.0`.
    BuiltinAudio {
        gen_: u64,
        result: Result<(u32, Arc<Vec<u8>>), (Option<u16>, String)>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthStatus {
    Connecting,
    NeedLogin,
    WaitingForBrowser,
    LoggedIn,
}

pub enum Event {
    Auth(AuthStatus),
    User(Str),
    Error(String),
    Playback(PlaybackState),
    Page(Route, PageData),
    Saved(Str, bool),
    /// Cover key, then BGRA pixels (width, height, data) or None on failure.
    Image(Str, Option<(u32, u32, Vec<u8>)>),
    /// Playback engine state for the Settings page.
    Engine(EngineInfo),
    /// Lyrics for a track id; None = Spotify has no lyrics for it.
    Lyrics(Str, Option<LyricsData>),
    /// Liked track ids and ids of tracks that are in the user's own playlists.
    LibraryIndex {
        liked: Vec<Str>,
        in_playlists: Vec<Str>,
    },
    Friends(Vec<FriendActivity>),
    Devices(Vec<ConnectDevice>),
    ConnectReceiverStatus(crate::connect::receiver::Status),
    Prefs(Prefs),
    /// Audio outputs: (id, name).
    Outputs(Vec<(String, String)>),
    Stats(Box<crate::stats::Stats>),
    Dj(DjView),
    /// Newer version found (version, page), or None when this one is current.
    Update(Option<(String, String)>),
}

/// Coarse state of the playback engine (drives the status badge in Settings).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EngineState {
    /// Not started yet (not logged in).
    #[default]
    Stopped,
    Starting,
    Ready,
    /// Running, but Spotify has not paired the device with the account yet.
    NotPaired,
    MissingFile,
    MissingKey,
    Error,
}

/// Which playback engine Oxytone uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EngineKind {
    /// Oxytone downloads/decrypts Spotify audio and plays it in-process.
    #[default]
    Builtin,
    /// Spotify Soloist runs as a local daemon; Oxytone controls it over its API.
    Soloist,
}

#[derive(Clone, Debug, Default)]
pub struct EngineInfo {
    pub state: EngineState,
    /// Human readable status / error text.
    pub status: Str,
    /// Soloist executable that will be used (found or configured).
    pub path: Str,
    pub key_set: bool,
    /// Soloist cache size in MB.
    pub cache_mb: u32,
    /// Selected playback engine.
    pub kind: EngineKind,
    /// Selected streaming quality.
    pub quality: crate::audio::AudioQuality,
}

/// Soloist cache sizes offered in Settings (MB).
pub const CACHE_SIZES: [u32; 4] = [300, 1024, 2048, 5120];

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    volume: Option<u16>,
    shuffle: bool,
    repeat: u8,
    refresh_token: Option<String>,
    /// Canonical Spotify username (cached after the first login).
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    soloist_path: Option<String>,
    #[serde(default)]
    soloist_key: Option<String>,
    /// 0 = off, 1 = shuffle, 2 = smart shuffle (replaces `shuffle`).
    #[serde(default)]
    shuffle_mode: Option<u8>,
    /// Window placement: [x, y, width, height] and maximized flag.
    #[serde(default)]
    window: Option<([f32; 4], bool)>,
    /// UI language code ("pl", "en", "de", "es").
    #[serde(default)]
    language: Option<String>,
    /// Soloist audio cache size in MB.
    #[serde(default)]
    soloist_cache_mb: Option<u32>,
    /// Library sidebar width in px.
    #[serde(default)]
    sidebar_w: Option<f32>,
    /// Playback engine ("builtin" or "soloist").
    #[serde(default)]
    engine: Option<EngineKind>,
    /// Preferred audio quality (0 Auto, 1 Lossless, 2 High, 3 Normal, 4 Low).
    #[serde(default)]
    audio_quality: Option<u8>,
    #[serde(default)]
    prefs: Prefs,
}

/// Equalizer settings and the spectrum tap, shared by every player and read by the UI.
pub fn eq() -> &'static Arc<oxytone_audio::EqShared> {
    static EQ: std::sync::OnceLock<Arc<oxytone_audio::EqShared>> = std::sync::OnceLock::new();
    EQ.get_or_init(Default::default)
}

/// `format_code` of a file from the user's own folder.
const FORMAT_LOCAL: u32 = 1000;
/// `format_code` of a DJ clip.
const FORMAT_VOICE: u32 = 1001;
/// The sleep timer turns the music down over its last seconds.
const SLEEP_FADE: f32 = 12.;
const FADE_MS: u64 = 190;

enum Engine {
    None,
    Builtin(BuiltinState),
    Soloist(SoloState),
}

/// How many consecutive license-restricted tracks auto-advance may skip before
/// stopping with the last error.
const MAX_AUTO_SKIPS: u8 = 8;

struct BuiltinState {
    eq: Arc<oxytone_audio::EqShared>,
    player: Option<oxytone_audio::Player>,
    /// Decrypted audio of the current track (replayed without re-downloading and
    /// used to reopen the output device if it disappears).
    data: Option<Arc<Vec<u8>>>,
    /// URI the cached audio/data belongs to.
    uri: Option<Str>,
    /// Spotify format enum of the loaded stream.
    format_code: Option<u32>,
    /// Human readable stream description, e.g. "FLAC 16-bit • 44.1 kHz".
    format_label: Str,
    /// User intent: true while playback should be running.
    want_play: bool,
    /// The in-flight load was triggered by automatic advance (eligible for 403 skipping).
    loading_auto: bool,
    /// Guards against a tight reopen loop when the output device is gone.
    last_reopen: Option<Instant>,
}

impl BuiltinState {
    fn new() -> Self {
        Self {
            eq: eq().clone(),
            player: None,
            data: None,
            uri: None,
            format_code: None,
            format_label: "".into(),
            want_play: false,
            loading_auto: false,
            last_reopen: None,
        }
    }
}

struct SoloState {
    s: crate::soloist::Soloist,
    logged_in: bool,
    active: bool,
    /// URI we asked Soloist to play; `confirmed` once Soloist reports it as the current item.
    expect: Option<Str>,
    confirmed: bool,
    status: String,
    /// Soloist reported its login state at least once.
    auth_seen: bool,
    /// The daemon or its socket went away.
    closed: bool,
    /// Soloist's own shuffle/repeat are switched off while Oxytone runs the queue.
    neutral: bool,
}

/// The DJ on the built-in engine. Its set is the ordinary queue; the clips are looked up here.
#[derive(Default)]
struct Dj {
    on: bool,
    /// Bumped by every request; late answers are dropped.
    gen_: u64,
    /// A set is on its way (true: it continues the current one).
    job: Option<bool>,
    next: Option<crate::dj::Cursor>,
    clips: std::collections::HashMap<Str, crate::dj::Clip>,
    /// Go on to the next set as soon as it arrives.
    advance: bool,
    /// Song during which a fresh set was already asked for.
    refill_for: Option<Str>,
    feed: VecDeque<DjLine>,
}

struct Conn {
    session: Arc<Core>,
    connect: Arc<crate::connect::Connect>,
    api: Arc<Api>,
    user: Str,
}

struct Backend {
    ev: UnboundedSender<Event>,
    cmd_tx: mpsc::UnboundedSender<Cmd>,
    dir: PathBuf,
    settings: Settings,
    conn: Option<Conn>,
    img_sem: Arc<Semaphore>,
    // queue
    ctx: Arc<Vec<Track>>,
    order: Vec<usize>,
    pos: usize,
    user_queue: VecDeque<Track>,
    current: Option<Track>,
    context_name: Option<Str>,
    context_uri: Option<Str>,
    playing: bool,
    loading: bool,
    position_ms: u32,
    position_at: Instant,
    history: Vec<Track>,
    engine: Engine,
    /// Why the playback engine isn't running (shown in the UI).
    engine_error: Option<String>,
    /// Kind of `engine_error` (MissingFile / MissingKey / Error).
    engine_error_state: EngineState,
    engine_restarts: u32,
    /// Bumped on every engine start; events from an older Soloist are dropped.
    engine_gen: u64,
    /// Bumped on every engine (re)start or built-in playback request; stale
    /// built-in fetch results are ignored.
    play_gen: u64,
    /// Consecutive automatic skips of 403-restricted tracks.
    auto_skips: u8,
    /// Spotify drives playback (see `PlaybackState::native`).
    native: bool,
    native_queue: Vec<Track>,
    native_context: Option<String>,
    elsewhere: bool,
    /// Smart shuffle bookkeeping.
    recommended: std::collections::HashSet<Str>,
    ctx_gen: u64,
    sleep: Sleep,
    ab: (Option<u32>, Option<u32>),
    dj: Dj,
    stats: crate::stats::Stats,
    stats_at: Instant,
    stats_saved: Instant,
    receiver: Option<crate::connect::receiver::Receiver>,
    receiver_tx: mpsc::Sender<crate::connect::receiver::Incoming>,
    occurrence: u64,
    receiver_status: crate::connect::receiver::Status,
}

pub fn spawn(ev: UnboundedSender<Event>) -> mpsc::UnboundedSender<Cmd> {
    let (tx, rx) = mpsc::unbounded_channel();
    let tx2 = tx.clone();
    std::thread::Builder::new()
        .name("oxytone-backend".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_stack_size(1024 * 1024)
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(run(ev, tx2, rx));
        })
        .expect("backend thread");
    tx
}

async fn run(
    ev: UnboundedSender<Event>,
    cmd_tx: mpsc::UnboundedSender<Cmd>,
    mut rx: mpsc::UnboundedReceiver<Cmd>,
) {
    let dir = crate::platform::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let settings: Settings = std::fs::read(dir.join("settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();

    let (receiver_tx, mut receiver_rx) = mpsc::channel(8);
    let mut b = new_backend(ev, cmd_tx, dir, settings, receiver_tx);
    b.run_loop(&mut rx, &mut receiver_rx).await;
}

fn new_backend(
    ev: UnboundedSender<Event>,
    cmd_tx: mpsc::UnboundedSender<Cmd>,
    dir: PathBuf,
    settings: Settings,
    receiver_tx: mpsc::Sender<crate::connect::receiver::Incoming>,
) -> Backend {
    Backend {
        ev,
        cmd_tx,
        dir,
        settings,
        conn: None,
        img_sem: Arc::new(Semaphore::new(6)),
        ctx: Arc::new(Vec::new()),
        order: Vec::new(),
        pos: 0,
        user_queue: VecDeque::new(),
        current: None,
        context_name: None,
        context_uri: None,
        playing: false,
        loading: false,
        position_ms: 0,
        position_at: Instant::now(),
        history: Vec::new(),
        engine: Engine::None,
        engine_error: None,
        engine_error_state: EngineState::Stopped,
        engine_gen: 0,
        play_gen: 0,
        auto_skips: 0,
        engine_restarts: 0,
        native: false,
        native_queue: Vec::new(),
        native_context: None,
        elsewhere: false,
        recommended: std::collections::HashSet::new(),
        ctx_gen: 0,
        sleep: Sleep::Off,
        ab: (None, None),
        dj: Dj::default(),
        stats: Default::default(),
        stats_at: Instant::now(),
        stats_saved: Instant::now(),
        receiver: None,
        receiver_tx,
        occurrence: 0,
        receiver_status: crate::connect::receiver::Status::Off,
    }
}

impl Backend {
async fn run_loop(
    &mut self,
    rx: &mut mpsc::UnboundedReceiver<Cmd>,
    receiver_rx: &mut mpsc::Receiver<crate::connect::receiver::Incoming>,
) {
    let b = self;
    b.stats = crate::stats::Stats::load(&b.dir);
    b.apply_eq();
    b.send(Event::Prefs(b.settings.prefs.clone()));
    let covers = b.dir.join("covers");
    std::thread::spawn(move || trim_covers(&covers));

    crate::audio::set_audio_quality(b.quality());
    if crate::platform::demo() {
        b.stats = crate::demo::stats();
        b.send(Event::User("Kaja".into()));
        b.send(Event::Auth(AuthStatus::LoggedIn));
        b.engine_status();
    } else {
        b.try_auto_login().await;
    }

    let mut tick = tokio::time::interval(std::time::Duration::from_millis(250));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = tick.tick() => {
                b.engine_tick();
                b.timers();
                b.publish_receiver();
                b.update_receiver_status();
            }
            Some((control, ack)) = receiver_rx.recv() => {
                if !ack.is_closed() {
                    let accepted = b.apply_receiver(control);
                    b.publish_receiver();
                    let _ = ack.send(accepted);
                }
            }
            cmd = rx.recv() => {
                let Some(cmd) = cmd else { break };
                b.handle(cmd).await;
            }
        }
    }
}

}

#[cfg(test)]
mod soloist_handoff_tests {
    use super::*;
    use crate::soloist::SoloEvent;
    use serde_json::{Value, json};

    const FIRST: &str = "spotify:track:0123456789abcdefghijkl";
    const SECOND: &str = "spotify:track:abcdefghijkl0123456789";
    const PLAYLIST: &str = "spotify:playlist:0123456789abcdefghijkl";

    fn item(uri: &str) -> Value {
        json!({"uri": uri, "decorations": {"identity": {"name": "Fixture track"}}})
    }

    fn fixture() -> (Backend, mpsc::UnboundedReceiver<String>) {
        let (events, _) = futures::channel::mpsc::unbounded();
        let (commands, _) = mpsc::unbounded_channel();
        let (receiver, _) = mpsc::channel(1);
        let mut b = new_backend(events, commands, PathBuf::new(), Settings::default(), receiver);
        let (s, outbound) = crate::soloist::Soloist::mock();
        b.engine = Engine::Soloist(SoloState {
            s, logged_in: true, active: false, expect: None, confirmed: true,
            status: String::new(), auth_seen: true, closed: false, neutral: true,
        });
        b.current = crate::soloist::entity_track(&item(FIRST));
        (b, outbound)
    }

    #[tokio::test]
    async fn invalid_soloist_cache_size_preserves_previous_setting() {
        let (mut b, _) = fixture();
        b.settings.soloist_cache_mb = Some(CACHE_SIZES[1]);
        for invalid in [0, CACHE_SIZES[1] + 1, u32::MAX] {
            b.handle(Cmd::SetSoloistCache(invalid)).await;
            assert_eq!(b.settings.soloist_cache_mb, Some(CACHE_SIZES[1]));
            assert_eq!(b.cache_mb(), CACHE_SIZES[1]);
        }
    }

    #[tokio::test]
    async fn soloist_cache_preset_is_saved_and_reported_to_settings() {
        use futures::{FutureExt, StreamExt};

        let (mut b, mut outbound) = fixture();
        let (events, mut ui) = futures::channel::mpsc::unbounded();
        b.ev = events;
        b.settings.engine = Some(EngineKind::Soloist);
        b.dir = std::env::temp_dir().join(format!(
            "oxytone-cache-settings-test-{:032x}",
            rand::random::<u128>()
        ));
        std::fs::create_dir(&b.dir).unwrap();

        let preset = CACHE_SIZES[2];
        b.handle(Cmd::SetSoloistCache(preset)).await;
        let saved = std::fs::read(b.dir.join("settings.json"));
        std::fs::remove_dir_all(&b.dir).unwrap();

        let saved: Settings = serde_json::from_slice(&saved.unwrap()).unwrap();
        assert_eq!(saved.soloist_cache_mb, Some(preset));
        assert!(matches!(
            ui.next().now_or_never(),
            Some(Some(Event::Engine(info)))
                if info.kind == EngineKind::Soloist && info.cache_mb == preset
        ));
        assert!(matches!(
            outbound.try_recv(),
            Err(mpsc::error::TryRecvError::Empty)
        ));
    }

    #[tokio::test]
    async fn playlist_takeover_follows_soloist_context_and_queue() {
        let (mut b, mut outbound) = fixture();
        b.handle(Cmd::TakeOver).await;
        for command in ["activate", "play"] {
            let message: Value = serde_json::from_str(&outbound.try_recv().unwrap()).unwrap();
            assert_eq!(message, json!({"type": "command", "command": command}));
        }
        b.on_solo(SoloEvent::Json(json!({
            "type": "playback_state", "is_active": true, "status": "playing",
            "item": item(FIRST), "context": {"uri": PLAYLIST}
        })));
        b.on_solo(SoloEvent::Json(json!({
            "type": "queue_changed", "upcoming": [{"item": item(SECOND)}]
        })));
        assert!(b.native && !b.elsewhere);
        assert_eq!(b.native_context.as_deref(), Some(PLAYLIST));
        assert_eq!(b.native_queue.len(), 1);
        assert_eq!(&*b.native_queue[0].uri, SECOND);
    }

    #[tokio::test]
    async fn phone_pause_resume_seek_events_preserve_playlist_handoff() {
        let (mut b, mut outbound) = fixture();
        b.handle(Cmd::TakeOver).await;
        assert_eq!(serde_json::from_str::<Value>(&outbound.try_recv().unwrap()).unwrap()["command"], "activate");
        assert_eq!(serde_json::from_str::<Value>(&outbound.try_recv().unwrap()).unwrap()["command"], "play");
        b.on_solo(SoloEvent::Json(json!({
            "type": "playback_state", "is_active": true, "status": "playing",
            "item": item(FIRST), "context": {"uri": PLAYLIST}
        })));
        b.on_solo(SoloEvent::Json(json!({
            "type": "queue_changed", "upcoming": [{"item": item(SECOND)}]
        })));
        assert_eq!(b.native_context.as_deref(), Some(PLAYLIST));
        assert_eq!(b.native_queue.len(), 1);
        b.playing = true;
        b.position_ms = 8_000;

        b.on_solo(SoloEvent::Json(json!({
            "type": "playback_changed", "status": "paused"
        })));
        assert!(!b.playing, "phone pause event must pause the local model");

        b.on_solo(SoloEvent::Json(json!({
            "type": "playback_changed", "status": "playing"
        })));
        assert!(b.playing, "phone resume event must resume the local model");

        b.on_solo(SoloEvent::Json(json!({
            "type": "position_sync",
            "position": {"position_ms": 42_500, "timestamp_ms": 0, "speed": 1.0}
        })));
        assert_eq!(b.position_ms, 42_500, "phone seek must update reported position");
        assert_eq!(b.native_context.as_deref(), Some(PLAYLIST));
        assert_eq!(&*b.native_queue[0].uri, SECOND);
    }

    #[test]
    fn different_track_handoff_keeps_context_and_position() {
        let (mut b, mut outbound) = fixture();
        b.on_solo(SoloEvent::Json(json!({
            "type": "playback_state", "is_active": true, "status": "paused",
            "item": item(SECOND), "context": {"uri": PLAYLIST},
            "position": {"position_ms": 2400}
        })));
        assert!(b.native && !b.playing);
        assert_eq!(b.current.as_ref().unwrap().uri.as_ref(), SECOND);
        assert_eq!(b.native_context.as_deref(), Some(PLAYLIST));
        assert_eq!(b.position_ms, 2400);
        let message: Value = serde_json::from_str(&outbound.try_recv().unwrap()).unwrap();
        assert_eq!(message["command"], "get_queue");
    }
}

impl Backend {
    fn send(&self, e: Event) {
        let _ = self.ev.unbounded_send(e);
    }

    fn save_settings(&self) {
        if let Ok(b) = serde_json::to_vec_pretty(&self.settings) {
            let _ = std::fs::write(self.dir.join("settings.json"), b);
        }
    }

    async fn try_auto_login(&mut self) {
        let Some(rt) = self.settings.refresh_token.clone() else {
            self.send(Event::Auth(AuthStatus::NeedLogin));
            return;
        };
        self.send(Event::Auth(AuthStatus::Connecting));
        if let Err(e) = self.connect(&rt).await {
            log::warn!("auto login failed: {e}");
            let auth_problem = e
                .to_string()
                .contains(crate::i18n::tr("zaloguj się ponownie"));
            if auth_problem {
                self.send(Event::Error(crate::i18n::trf("Sesja wygasła: {}", &[&e])));
                self.send(Event::Auth(AuthStatus::NeedLogin));
            } else {
                // Most likely no network yet (e.g. right after boot): keep trying quietly.
                self.send(Event::Error(
                    crate::i18n::tr("Brak połączenia ze Spotify – ponawiam…").into(),
                ));
                let tx = self.cmd_tx.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(8)).await;
                    let _ = tx.send(Cmd::RetryLogin);
                });
            }
        }
    }

    async fn connect(&mut self, refresh_token: &str) -> Result<()> {
        // Persist rotated refresh tokens straight into settings.json.
        let dir = self.dir.clone();
        let on_refresh: crate::core::RefreshCallback = Arc::new(move |rt: &str| {
            let path = dir.join("settings.json");
            let mut s: Settings = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            s.refresh_token = Some(rt.to_string());
            if let Ok(b) = serde_json::to_vec_pretty(&s) {
                let _ = std::fs::write(&path, b);
            }
        });
        let known = self.settings.username.clone();
        let core = Core::connect(refresh_token, known, Some(on_refresh)).await?;
        // Keep our in-memory copy in sync with what the callback wrote.
        if let Some(saved) = std::fs::read(self.dir.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
        {
            self.settings.refresh_token = saved.refresh_token;
        }
        if self.settings.username.as_deref() != Some(core.username()) {
            self.settings.username = Some(core.username().to_string());
            self.save_settings();
        }
        let user: Str = core.display_name().into();
        log::info!("logged in (country {})", core.country());
        let api = Arc::new(Api::new(core.clone()));

        if std::env::var("OXYTONE_SELFTEST").is_ok() {
            let s = core.clone();
            tokio::spawn(async move { selftest(s).await });
        }
        let connect = crate::connect::Connect::start(core.clone()).await;
        self.conn = Some(Conn {
            session: core,
            connect,
            api,
            user: user.clone(),
        });
        self.send(Event::User(user));
        self.send(Event::Auth(AuthStatus::LoggedIn));
        self.start_engine().await;
        let _ = self.cmd_tx.send(Cmd::RefreshIndex);
        self.emit_state();
        Ok(())
    }

    // ------------------------------------------------------------ engines

    fn sync_receiver(&mut self) {
        if !self.settings.prefs.connect_receiver || !matches!(self.engine, Engine::Builtin(_)) {
            self.receiver = None;
        } else if self.receiver.is_none() {
            if let Some(conn) = &self.conn {
                self.receiver = Some(crate::connect::receiver::Receiver::start(
                    conn.session.clone(),
                    self.receiver_tx.clone(),
                ));
                self.publish_receiver();
            }
        }
        self.update_receiver_status();
    }

    fn update_receiver_status(&mut self) {
        use crate::connect::receiver::Status;
        let next = match &self.receiver {
            Some(r) if *r.ready.borrow() => Status::Registered,
            Some(_) => Status::Connecting,
            None => Status::Off,
        };
        if next != self.receiver_status {
            self.receiver_status = next;
            self.send(Event::ConnectReceiverStatus(next));
        }
    }

    fn publish_receiver(&self) {
        use crate::connect::receiver::{Snapshot, track_uri};
        let Some(receiver) = &self.receiver else {
            return;
        };
        let track = self.current.as_ref().filter(|t| track_uri(&t.uri));
        let context_uri = self.context_uri.as_deref().unwrap_or_default().to_owned();
        let context_index = self.order.get(self.pos).copied().unwrap_or(0);
        let upcoming = self.order.iter().skip(self.pos + 1)
            .filter_map(|&i| self.ctx.get(i))
            .filter(|t| track_uri(&t.uri)).take(20)
            .map(|t| t.uri.to_string()).collect();
        let snapshot = Snapshot {
            uri: track.map(|t| t.uri.to_string()).unwrap_or_default(),
            label: track.map(|t| t.name.to_string()).unwrap_or_default(),
            duration: track.map_or(0, |t| t.duration_ms),
            position: track.map_or(0, |t| self.current_pos_ms().min(t.duration_ms)),
            volume: self.settings.volume.unwrap_or(u16::MAX / 2),
            playing: track.is_some() && self.playing && !self.elsewhere,
            loaded: track.is_some()
                && matches!(&self.engine, Engine::Builtin(st) if st.player.as_ref().is_some_and(|p| !p.is_finished())),
            loading: track.is_some() && self.loading,
            shuffle: self.shuffle_mode() > 0 && !self.dj.on,
            repeat: self.repeat(),
            occurrence: self.occurrence,
            context: context_uri,
            context_index,
            upcoming,
        };
        receiver.snapshot.send_if_modified(|old| {
            if *old == snapshot {
                return false;
            }
            *old = snapshot;
            true
        });
    }

    fn apply_receiver(&mut self, control: crate::connect::receiver::Control) -> bool {
        use crate::connect::receiver::{Control, track_uri};
        if !matches!(&self.receiver, Some(r) if *r.ready.borrow())
            || !matches!(self.engine, Engine::Builtin(_))
        {
            return false;
        }
        if let Control::Volume(value) = control {
            self.settings.volume = Some(value);
            self.e_volume(value);
            self.save_settings();
            self.emit_state();
            return true;
        }
        let Some(track) = self.current.as_ref().filter(|t| track_uri(&t.uri)) else {
            return false;
        };
        let loaded = matches!(&self.engine, Engine::Builtin(st) if st.player.as_ref().is_some_and(|p| !p.is_finished()));
        let duration = track.duration_ms;
        match control {
            Control::Pause(true) => self.e_pause(),
            Control::Pause(false) if loaded || self.loading => self.e_resume(),
            Control::Seek(position) if loaded || self.loading => {
                let position = position.min(duration);
                self.e_seek(position);
                self.set_pos(position);
            }
            Control::Select { uri, position, paused, .. } if loaded && *track.uri == uri => {
                let position = position.min(duration.saturating_sub(1));
                if paused {
                    self.e_pause();
                }
                self.e_seek(position);
                self.set_pos(position);
                if !paused {
                    self.e_resume();
                }
                self.elsewhere = false;
            }
            Control::Yield => {
                self.e_pause();
                self.elsewhere = true;
            }
            Control::Shuffle(on) if !self.dj.on => {
                let first = self.order.get(self.pos).copied().unwrap_or(0);
                self.settings.shuffle = on;
                self.settings.shuffle_mode = Some(u8::from(on));
                if !self.ctx.is_empty() {
                    self.build_order(first);
                }
                self.save_settings();
            }
            Control::Repeat(mode, on) => {
                if on || self.repeat() == mode {
                    self.settings.repeat = if on { mode as u8 } else { Repeat::Off as u8 };
                    self.save_settings();
                }
            }
            _ => return false,
        }
        self.emit_state();
        true
    }

    fn cache_mb(&self) -> u32 {
        self.settings
            .soloist_cache_mb
            .filter(|m| CACHE_SIZES.contains(m))
            .unwrap_or(CACHE_SIZES[0])
    }

    fn engine_kind(&self) -> EngineKind {
        self.settings.engine.unwrap_or_default()
    }

    fn quality(&self) -> crate::audio::AudioQuality {
        crate::audio::AudioQuality::from_u8(self.settings.audio_quality.unwrap_or(0))
    }

    fn volume_f32(&self) -> f32 {
        self.settings.volume.unwrap_or(u16::MAX / 2) as f32 / u16::MAX as f32
    }

    fn engine_status(&self) {
        let (state, status) = match &self.engine {
            Engine::None => match &self.engine_error {
                Some(e) => (self.engine_error_state, e.clone()),
                None => (
                    EngineState::Stopped,
                    crate::i18n::tr("Odtwarzacz nie jest uruchomiony").to_string(),
                ),
            },
            Engine::Builtin(_) => (
                EngineState::Ready,
                crate::i18n::tr("Wbudowany odtwarzacz – gotowy").to_string(),
            ),
            Engine::Soloist(st) => {
                let state = if st.closed {
                    EngineState::Error
                } else if st.logged_in {
                    EngineState::Ready
                } else if st.auth_seen {
                    EngineState::NotPaired
                } else {
                    EngineState::Starting
                };
                (state, st.status.clone())
            }
        };
        let path = crate::soloist::Soloist::find_exe(self.settings.soloist_path.as_deref())
            .map(|p| p.display().to_string())
            .or_else(|| self.settings.soloist_path.clone())
            .unwrap_or_default();
        self.send(Event::Engine(EngineInfo {
            state,
            status: status.into(),
            path: path.into(),
            key_set: self
                .settings
                .soloist_key
                .as_deref()
                .is_some_and(|k| !k.trim().is_empty()),
            cache_mb: self.cache_mb(),
            kind: self.engine_kind(),
            quality: self.quality(),
        }));
    }

    fn apply_eq(&self) {
        let p = &self.settings.prefs;
        eq().configure(oxytone_audio::eq::EqConfig {
            enabled: p.eq_on,
            gains: p.eq_gains,
            preamp: None,
            effect: oxytone_audio::eq::EqEffect::from_index(p.effect),
        });
    }

    /// Statistics, A–B repeat and the sleep timer.
    fn timers(&mut self) {
        let ms = std::mem::replace(&mut self.stats_at, Instant::now())
            .elapsed()
            .as_millis()
            .min(1000) as u32;
        let active = self.playing && !self.loading && !self.elsewhere;
        if active && self.settings.prefs.stats {
            if let Some(t) = self
                .current
                .clone()
                .filter(|t| !t.name.is_empty() && !t.is_clip())
            {
                self.stats.listen(&t, ms, crate::platform::local_time());
            }
        }
        if self.stats_saved.elapsed().as_secs() >= 30 && !crate::platform::demo() {
            self.stats_saved = Instant::now();
            self.stats.save(&self.dir);
        }
        if let (true, (Some(a), Some(b))) = (active, self.ab) {
            if self.current_pos_ms() >= b {
                self.e_seek(a);
                self.set_pos(a);
                self.emit_state();
            }
        }
        if let Sleep::At(end) = self.sleep {
            let left = end.saturating_duration_since(Instant::now()).as_secs_f32();
            let volume = self.settings.volume.unwrap_or(u16::MAX / 2);
            if left <= 0. {
                self.sleep = Sleep::Off;
                self.e_pause();
                self.e_volume(volume);
                self.emit_state();
            } else if left < SLEEP_FADE && self.playing {
                self.e_volume((volume as f32 * left / SLEEP_FADE) as u16);
            }
        }
    }

    async fn start_engine(&mut self) {
        // Dropping the old engine kills a running soloist.exe (kill_on_drop).
        self.stop_engine();
        self.engine = Engine::None;
        self.play_gen = self.play_gen.wrapping_add(1);
        self.engine_error = None;
        if self.engine_kind() == EngineKind::Builtin {
            self.engine_gen = self.engine_gen.wrapping_add(1);
            self.engine_restarts = 0;
            self.engine = Engine::Builtin(BuiltinState::new());
            self.sync_receiver();
            log::info!("playback engine: builtin");
            self.engine_status();
            return;
        }
        let key = self
            .settings
            .soloist_key
            .clone()
            .filter(|k| !k.trim().is_empty());
        let exe = crate::soloist::Soloist::find_exe(self.settings.soloist_path.as_deref());
        log::info!(
            "soloist config: exe={:?}, key_set={}",
            exe.as_ref().map(|p| p.display().to_string()),
            key.is_some()
        );
        self.engine_error = match (&key, &exe) {
            (None, None) => Some(
                crate::i18n::tr("Brak soloist.exe i klucza API – uzupełnij je w Ustawieniach")
                    .into(),
            ),
            (None, Some(_)) => {
                Some(crate::i18n::tr("Brak klucza API Soloist – wpisz go w Ustawieniach").into())
            }
            (Some(_), None) => Some(crate::i18n::trf(
                "Nie znaleziono soloist.exe ({}) – wskaż ścieżkę w Ustawieniach",
                &[&self
                    .settings
                    .soloist_path
                    .as_deref()
                    .unwrap_or("%LOCALAPPDATA%\\oxytone\\soloist")],
            )),
            _ => None,
        };
        self.engine_error_state = if exe.is_none() {
            EngineState::MissingFile
        } else {
            EngineState::MissingKey
        };
        if let (Some(key), Some(exe)) = (key, exe) {
            let tx = self.cmd_tx.clone();
            self.engine_gen += 1;
            let gen_ = self.engine_gen;
            let vol =
                (self.settings.volume.unwrap_or(u16::MAX / 2) as u32 * 100 / u16::MAX as u32) as u8;
            let started = crate::soloist::Soloist::start(
                &exe,
                key.trim(),
                &self.dir,
                vol,
                self.cache_mb(),
                move |e| {
                    let _ = tx.send(Cmd::Solo(gen_, e));
                },
            )
            .await;
            match started {
                Ok(s) => {
                    log::info!("playback engine: soloist ({})", exe.display());
                    self.engine = Engine::Soloist(SoloState {
                        s,
                        logged_in: false,
                        active: false,
                        expect: None,
                        confirmed: false,
                        status: crate::i18n::tr("Łączenie z Soloist…").into(),
                        auth_seen: false,
                        closed: false,
                        neutral: false,
                    });
                    self.engine_status();
                    return;
                }
                Err(e) => {
                    log::warn!("soloist failed: {e}");
                    self.engine_error =
                        Some(crate::i18n::trf("Soloist nie wystartował: {}", &[&e]));
                    self.engine_error_state = EngineState::Error;
                }
            }
        }
        if let (Engine::None, Some(msg)) = (&self.engine, &self.engine_error) {
            self.send(Event::Error(msg.clone()));
        }
        self.engine_status();
    }

    fn stop_engine(&mut self) {
        self.receiver = None;
        match &mut self.engine {
            Engine::Builtin(st) => {
                st.want_play = false;
                if let Some(p) = st.player.take() {
                    p.fade_out(std::time::Duration::from_millis(FADE_MS));
                }
            }
            Engine::Soloist(st) => st.s.pause(),
            Engine::None => {}
        }
    }

    fn e_pause(&mut self) {
        match &mut self.engine {
            Engine::Builtin(st) => {
                st.want_play = false;
                if let Some(p) = &st.player {
                    let pos = p.position_ms() as u32;
                    p.pause();
                    self.set_pos(pos);
                }
                if self.current.is_some() {
                    self.playing = false;
                }
            }
            Engine::Soloist(st) => st.s.pause(),
            Engine::None => {}
        }
    }

    fn e_resume(&mut self) {
        if matches!(self.engine, Engine::Builtin(_)) && self.current.is_some() {
            self.elsewhere = false;
        }
        let replay =
            matches!(&self.engine, Engine::Builtin(st) if st.player.is_none() && !self.loading);
        if replay {
            if let Some(t) = self.current.clone() {
                let pos = self.position_ms;
                self.play_track(t, pos, false);
            }
            return;
        }
        let mut rewind = false;
        match &mut self.engine {
            Engine::Builtin(st) => {
                if self.current.is_none() {
                    return;
                }
                st.want_play = true;
                if let Some(p) = &st.player {
                    if p.is_finished() {
                        let _ = p.seek_ms(0);
                        rewind = true;
                    }
                    p.resume();
                    self.playing = true;
                    self.loading = false;
                } else if self.loading {
                    // Still downloading; remember the intent and show "playing" (paused
                    // position is frozen because loading is true).
                    self.playing = true;
                }
            }
            Engine::Soloist(st) => {
                if !st.active {
                    st.s.activate();
                }
                st.s.resume()
            }
            Engine::None => {}
        }
        if rewind {
            self.set_pos(0);
        }
    }

    fn e_seek(&mut self, ms: u32) {
        match &mut self.engine {
            Engine::Builtin(st) => {
                if let Some(p) = &st.player {
                    let _ = p.seek_ms(ms as u64);
                }
            }
            Engine::Soloist(st) => st.s.seek(ms),
            Engine::None => {}
        }
    }

    fn e_volume(&mut self, v: u16) {
        match &mut self.engine {
            Engine::Builtin(st) => {
                if let Some(p) = &st.player {
                    p.set_volume(v as f32 / u16::MAX as f32);
                }
            }
            Engine::Soloist(st) => st.s.set_volume((v as u32 * 100 / u16::MAX as u32) as u8),
            Engine::None => {}
        }
    }

    fn engine_tick(&mut self) {
        match &self.engine {
            Engine::Builtin(_) => {
                self.builtin_tick();
                self.dj_tick();
            }
            Engine::Soloist(_) => self.solo_tick(),
            Engine::None => {}
        }
    }

    /// Built-in engine is process-driven: poll position/finish and output state.
    fn builtin_tick(&mut self) {
        let (lost, finished, err, pos) = match &self.engine {
            Engine::Builtin(st) => match &st.player {
                Some(p) => (
                    p.is_lost(),
                    p.is_finished(),
                    p.stream_error(),
                    p.position_ms() as u32,
                ),
                None => return,
            },
            _ => return,
        };
        if let Some(e) = err {
            self.fail_builtin(crate::i18n::trf("Błąd dekodowania: {}", &[&e]));
            return;
        }
        if lost {
            let can_retry = match &self.engine {
                Engine::Builtin(st) => st
                    .last_reopen
                    .map_or(true, |t| t.elapsed() >= std::time::Duration::from_secs(2)),
                _ => false,
            };
            if can_retry {
                if let Engine::Builtin(st) = &mut self.engine {
                    st.last_reopen = Some(Instant::now());
                }
                log::warn!("audio output lost at {pos} ms, reopening");
                self.send(Event::Error(
                    crate::i18n::tr("Urządzenie audio zostało odłączone – ponawiam odtwarzanie…")
                        .into(),
                ));
                self.reopen_builtin(pos);
            }
            return;
        }
        if self.loading {
            return;
        }
        self.set_pos(pos);
        if finished && self.playing {
            // Drop the finished stream before asking the queue for the next track so
            // the next tick cannot trigger a second advance while loading.
            if let Engine::Builtin(st) = &mut self.engine {
                st.player = None;
            }
            self.playing = false;
            self.next(true);
        }
    }

    fn reopen_builtin(&mut self, pos: u32) {
        let Some(t) = self.current.clone() else {
            return;
        };
        let (data, code, want_play) = match &self.engine {
            Engine::Builtin(st) => match (st.data.clone(), st.format_code, st.want_play) {
                (Some(d), Some(c), w) => (d, c, w),
                _ => return,
            },
            _ => return,
        };
        if let Err(e) = self.install_builtin(&t, data, code, pos, want_play) {
            self.fail_builtin(crate::i18n::trf("Błąd odtwarzacza audio: {}", &[&e]));
        }
    }

    fn install_builtin(
        &mut self,
        t: &Track,
        data: Arc<Vec<u8>>,
        format: u32,
        start_ms: u32,
        want_play: bool,
    ) -> Result<(), String> {
        let decoder = match crate::local::path_of(&t.uri) {
            Some(p) => oxytone_audio::StreamDecoder::file(&p)?,
            None => oxytone_audio::StreamDecoder::audio(data.clone())?,
        };
        let sample_rate = decoder.sample_rate();
        let title = stream_title(t);
        let volume = self.volume_f32();
        let output = self.settings.prefs.output.clone();
        let Engine::Builtin(st) = &mut self.engine else {
            return Err("playback engine changed".into());
        };
        if let Some(old) = st.player.take() {
            old.fade_out(std::time::Duration::from_millis(FADE_MS));
        }
        let eq = st.eq.clone();
        let play = |decoder, id: Option<&str>| {
            oxytone_audio::Player::play_decoder(
                decoder,
                t.duration_ms as u64,
                id,
                eq.clone(),
                volume,
                &title,
            )
        };
        let player = match play(decoder, output.as_deref()) {
            // The chosen output may be unplugged: use the default one instead of going silent.
            Err(e) if output.is_some() => {
                log::warn!("chosen output failed ({e}), using the default");
                let again = match crate::local::path_of(&t.uri) {
                    Some(p) => oxytone_audio::StreamDecoder::file(&p)?,
                    None => oxytone_audio::StreamDecoder::audio(data.clone())?,
                };
                play(again, None)?
            }
            other => other?,
        };
        let total = player.total_ms();
        let target = if total > 0 {
            (start_ms as u64).min(total)
        } else {
            start_ms as u64
        };
        if target > 0 {
            let _ = player.seek_ms(target);
        }
        if !want_play {
            player.pause();
        }
        let label = audio_format_label(format, sample_rate);
        let backend = player.backend();
        log::info!("built-in audio: {label} via {backend}");
        st.data = Some(data);
        st.uri = Some(t.uri.clone());
        st.format_code = Some(format);
        st.format_label = label.into();
        st.player = Some(player);
        st.want_play = want_play;
        st.loading_auto = false;
        self.loading = false;
        self.playing = want_play;
        self.auto_skips = 0;
        self.set_pos(target as u32);
        self.emit_state();
        Ok(())
    }

    fn fail_builtin(&mut self, msg: String) {
        if let Engine::Builtin(st) = &mut self.engine {
            st.player = None;
            st.data = None;
            st.uri = None;
            st.format_code = None;
            st.format_label = "".into();
            st.want_play = false;
            st.loading_auto = false;
        }
        self.playing = false;
        self.loading = false;
        self.send(Event::Error(msg));
        self.emit_state();
    }

    fn on_builtin_audio(
        &mut self,
        gen_: u64,
        result: Result<(u32, Arc<Vec<u8>>), (Option<u16>, String)>,
    ) {
        if gen_ != self.play_gen {
            return;
        }
        let (want_play, auto, target) = match &self.engine {
            Engine::Builtin(st) => (st.want_play, st.loading_auto, self.position_ms),
            _ => return,
        };
        match result {
            Ok((format, data)) => {
                let Some(t) = self.current.clone() else {
                    return;
                };
                if let Err(e) = self.install_builtin(&t, data, format, target, want_play) {
                    self.fail_builtin(crate::i18n::trf("Błąd odtwarzacza audio: {}", &[&e]));
                }
            }
            Err((status, msg)) => {
                if auto && status == Some(403) && self.auto_skips < MAX_AUTO_SKIPS {
                    self.auto_skips += 1;
                    log::warn!(
                        "skipping restricted track ({}/{}): {msg}",
                        self.auto_skips,
                        MAX_AUTO_SKIPS
                    );
                    if let Engine::Builtin(st) = &mut self.engine {
                        st.data = None;
                        st.uri = None;
                        st.format_code = None;
                        st.format_label = "".into();
                        st.want_play = false;
                    }
                    self.playing = false;
                    self.loading = false;
                    self.next_after_current(true);
                    return;
                }
                self.auto_skips = 0;
                self.fail_builtin(crate::i18n::trf("Błąd odtwarzania: {}", &[&msg]));
            }
        }
    }

    /// Soloist plays one track per request; we run the queue and detect the end of each track.
    fn solo_tick(&mut self) {
        let Engine::Soloist(st) = &self.engine else {
            return;
        };
        if self.native || !st.confirmed || !self.playing {
            return;
        }
        let Some(t) = &self.current else { return };
        if t.duration_ms > 0 && self.current_pos_ms() + 350 >= t.duration_ms {
            if let Engine::Soloist(st) = &mut self.engine {
                st.confirmed = false;
            }
            self.next(true);
        }
    }

    fn solo_volume(&mut self, v: &serde_json::Value) {
        if let Some(vol) = v.get("volume").and_then(|x| x.as_f64()) {
            self.settings.volume = Some((vol.clamp(0., 100.) / 100. * u16::MAX as f64) as u16);
        }
    }

    fn on_solo(&mut self, e: crate::soloist::SoloEvent) {
        use crate::soloist::{SoloEvent, entity_uri, position};
        let v = match e {
            SoloEvent::Status(s) => {
                if let Engine::Soloist(st) = &mut self.engine {
                    st.status = s;
                }
                self.engine_status();
                return;
            }
            SoloEvent::Closed(s) => {
                if let Engine::Soloist(st) = &mut self.engine {
                    st.status = s.clone();
                    st.closed = true;
                    st.logged_in = false;
                }
                self.playing = false;
                if self.engine_restarts < 3 {
                    self.engine_restarts += 1;
                    log::warn!(
                        "soloist closed ({s}), restarting (attempt {})",
                        self.engine_restarts
                    );
                    self.send(Event::Error(
                        crate::i18n::tr("Odtwarzacz się zamknął – uruchamiam ponownie…").into(),
                    ));
                    let tx = self.cmd_tx.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                        let _ = tx.send(Cmd::RestartEngine);
                    });
                } else {
                    self.send(Event::Error(crate::i18n::trf(
                        "{} – sprawdź Ustawienia",
                        &[&s],
                    )));
                }
                self.engine_status();
                self.emit_state();
                return;
            }
            SoloEvent::Json(v) => v,
        };
        let Engine::Soloist(st) = &mut self.engine else {
            return;
        };
        let kind = v
            .get("type")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string();
        match kind.as_str() {
            "auth_state" => {
                st.logged_in = v
                    .get("logged_in")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false);
                st.auth_seen = true;
                st.active = v
                    .get("is_active")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false);
                if st.logged_in {
                    self.engine_restarts = 0;
                }
                let Engine::Soloist(st) = &mut self.engine else {
                    return;
                };
                st.status = if st.logged_in {
                    crate::i18n::tr("Spotify Soloist – gotowy").into()
                } else {
                    crate::i18n::tr("Sparuj jednorazowo: otwórz Spotify (telefon lub PC w tej samej sieci), kliknij ikonę urządzeń i wybierz „Oxytone”").into()
                };
                self.engine_status();
            }
            "device_changed" => {
                st.active = v
                    .get("is_active")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false);
                if st.active {
                    self.elsewhere = false;
                    self.emit_state();
                }
            }
            "queue_changed" => {
                if self.native {
                    self.native_queue = v
                        .get("upcoming")
                        .and_then(|u| u.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|q| {
                                    q.get("item").and_then(crate::soloist::entity_track)
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let bare: Vec<String> = self
                        .native_queue
                        .iter()
                        .filter(|t| t.name.is_empty())
                        .take(50)
                        .map(|t| t.uri.to_string())
                        .collect();
                    self.hydrate(bare);
                    self.emit_state();
                }
            }
            "context_changed" => {
                if self.native {
                    self.native_context = v.get("context").and_then(entity_uri).map(str::to_string);
                    self.context_name = v
                        .get("context")
                        .and_then(|c| c.get("decorations")?.get("identity")?.get("name")?.as_str())
                        .filter(|n| !n.is_empty())
                        .map(Into::into)
                        .or_else(|| self.is_dj().then(|| crate::i18n::tr("DJ").into()));
                    self.emit_state();
                }
            }
            "error" => {
                let m = v
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or(crate::i18n::tr("błąd"))
                    .to_string();
                log::warn!("soloist error: {m}");
                self.send(Event::Error(crate::i18n::trf("Soloist: {}", &[&m])));
            }
            "track_changed" | "playback_state" => {
                let item = v.get("item").cloned();
                let item_uri = item.as_ref().and_then(entity_uri).map(str::to_string);
                if kind == "playback_state" {
                    if let Some(a) = v.get("is_active").and_then(|b| b.as_bool()) {
                        st.active = a;
                    }
                    let status = v.get("status").and_then(|s| s.as_str()).unwrap_or("");
                    // Spotify reports the account's session; if we are not the active device and it
                    // is playing, it is playing somewhere else.
                    self.elsewhere = !st.active && status == "playing";
                }
                if let (Some(u), Some(item)) = (item_uri.as_deref(), item.as_ref()) {
                    let expected = st.expect.as_deref() == Some(u);
                    let ours = self.current.as_ref().is_some_and(|t| &*t.uri == u);
                    let waiting = st.expect.is_some();
                    let was_confirmed = st.confirmed;
                    if self.native {
                        self.follow_spotify(item);
                    } else if expected || (ours && !waiting) {
                        st.confirmed = true;
                        st.expect = None;
                    } else if waiting {
                        // Still waiting for the track we asked for: ignore stale events.
                    } else if self.current.is_none() {
                        // Start-up: show the account's last session, paused where it stopped
                        // (this is also what was last playing on another device).
                        self.enter_native(item);
                    } else if was_confirmed && self.near_end() {
                        // Our track ended and Spotify moved on by itself: continue our queue.
                        if let Engine::Soloist(st) = &mut self.engine {
                            st.confirmed = false;
                        }
                        self.next(true);
                        return;
                    } else {
                        // Something else changed the track (Spotify app on the phone, DJ…): follow it.
                        self.enter_native(item);
                    }
                }
                let confirmed =
                    matches!(&self.engine, Engine::Soloist(st) if st.confirmed) || self.native;
                if kind == "playback_state" {
                    if self.native && let Some(context) = v.get("context") {
                        self.native_context = entity_uri(context).map(str::to_string);
                    }
                    if let Some(status) = v.get("status").and_then(|s| s.as_str()) {
                        let status = status.to_string();
                        self.apply_solo_status(&status);
                    }
                    self.solo_volume(&v);
                    if confirmed {
                        if let Some((ms, _)) = position(&v) {
                            self.set_pos(ms);
                        }
                    }
                }
                self.emit_state();
            }
            "playback_changed" => {
                if let Some(status) = v.get("status").and_then(|s| s.as_str()) {
                    let status = status.to_string();
                    self.apply_solo_status(&status);
                    self.emit_state();
                }
            }
            "position_sync" => {
                if st.confirmed || self.native {
                    if let Some((ms, _)) = position(&v) {
                        self.set_pos(ms);
                        self.emit_state();
                    }
                }
            }
            "volume_changed" => {
                self.solo_volume(&v);
                self.emit_state();
            }
            _ => {}
        }
    }

    fn apply_solo_status(&mut self, status: &str) {
        let confirmed = self.native || matches!(&self.engine, Engine::Soloist(st) if st.confirmed);
        let pos = self.current_pos_ms();
        match status {
            "playing" if confirmed => {
                self.set_pos(pos);
                self.playing = true;
                self.loading = false;
            }
            "paused" if confirmed => {
                self.set_pos(pos);
                self.playing = false;
                self.loading = false;
            }
            "buffering" => self.loading = true,
            "idle" if self.native => {
                self.playing = false;
                self.loading = false;
            }
            "idle" => {
                let near_end = self
                    .current
                    .as_ref()
                    .is_some_and(|t| pos + 3000 >= t.duration_ms);
                if confirmed && near_end {
                    if let Engine::Soloist(st) = &mut self.engine {
                        st.confirmed = false;
                    }
                    self.next(true);
                }
            }
            _ => {}
        }
    }

    async fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Login => {
                self.send(Event::Auth(AuthStatus::WaitingForBrowser));
                let tx = self.cmd_tx.clone();
                tokio::spawn(async move {
                    let res = Core::login_interactive().await.map_err(|e| e.to_string());
                    let _ = tx.send(Cmd::LoginFinished(res));
                });
            }
            Cmd::LoginFinished(res) => match res {
                Ok(rt) => {
                    self.send(Event::Auth(AuthStatus::Connecting));
                    self.settings.refresh_token = Some(rt.clone());
                    // The browser may have signed in a different account than last time.
                    self.settings.username = None;
                    self.save_settings();
                    if let Err(e) = self.connect(&rt).await {
                        self.send(Event::Error(crate::i18n::trf(
                            "Logowanie nieudane: {}",
                            &[&e],
                        )));
                        self.send(Event::Auth(AuthStatus::NeedLogin));
                    }
                }
                Err(e) => {
                    self.send(Event::Error(crate::i18n::trf(
                        "Logowanie nieudane: {}",
                        &[&e],
                    )));
                    self.send(Event::Auth(AuthStatus::NeedLogin));
                }
            },
            Cmd::Logout => {
                self.stop_engine();
                self.engine = Engine::None;
                self.play_gen = self.play_gen.wrapping_add(1);
                self.engine_gen = self.engine_gen.wrapping_add(1);
                self.conn = None;
                self.dj_stop();
                self.dj.feed.clear();
                self.emit_dj();
                self.settings.refresh_token = None;
                self.settings.username = None;
                self.save_settings();
                self.current = None;
                self.ctx = Arc::new(Vec::new());
                self.order.clear();
                self.user_queue.clear();
                self.playing = false;
                self.loading = false;
                self.emit_state();
                self.send(Event::Auth(AuthStatus::NeedLogin));
            }
            Cmd::Load(route) => self.load_page(route),
            Cmd::Search(q) if crate::platform::demo() => {
                self.send(Event::Page(
                    Route::Search,
                    PageData::Search(crate::demo::search(&q)),
                ));
            }
            Cmd::Search(q) => {
                let Some(c) = &self.conn else { return };
                let (session, api) = (c.session.clone(), c.api.clone());
                let ev = self.ev.clone();
                tokio::spawn(async move {
                    let mut res = crate::internal::search(&session, &q).await;
                    if let Ok(page) = &mut res {
                        // Playlists only come from the Web API; add them if it isn't rate-limited.
                        if let Ok(Ok(web)) =
                            tokio::time::timeout(std::time::Duration::from_secs(3), api.search(&q))
                                .await
                        {
                            page.playlists = web.playlists;
                            page.shows = web.shows;
                        }
                    }
                    let res = match res {
                        Ok(p) => Ok(p),
                        Err(e) => {
                            log::warn!("internal search failed: {e}");
                            api.search(&q).await
                        }
                    };
                    match res {
                        Ok(p) => {
                            let _ =
                                ev.unbounded_send(Event::Page(Route::Search, PageData::Search(p)));
                        }
                        Err(e) => {
                            let _ = ev.unbounded_send(Event::Error(crate::i18n::trf(
                                "Wyszukiwanie: {}",
                                &[&e],
                            )));
                        }
                    }
                });
            }
            Cmd::PlayTracks {
                tracks,
                index,
                context,
                context_uri,
            } => {
                if tracks.is_empty() {
                    return;
                }
                let index = index.min(tracks.len() - 1);
                self.leave_native();
                self.dj_stop();
                self.ctx = tracks;
                self.ctx_gen += 1;
                self.recommended.clear();
                self.context_name = context;
                self.context_uri = context_uri;
                self.build_order(index);
                self.auto_skips = 0;
                self.load_current(0, false);
                if self.shuffle_mode() == 2 {
                    self.fetch_smart_recs();
                }
            }
            Cmd::PlayContext(uri) if uri == DJ_URI => self.dj_ask(None),
            Cmd::PlayContext(uri) => self.play_context(&uri),
            Cmd::Dj(prompt) => self.dj_ask(prompt),
            Cmd::DjSkip => self.dj_skip(),
            Cmd::DjPage { gen_, append, page } => self.on_dj_page(gen_, append, page),
            Cmd::TakeOver => {
                if !matches!(self.engine, Engine::Soloist(_)) {
                    self.send(Event::Error(
                        crate::i18n::tr(
                            "Przenoszenie odtwarzania między urządzeniami wymaga silnika Soloist.",
                        )
                        .into(),
                    ));
                    return;
                }
                if let Engine::Soloist(st) = &self.engine {
                    st.s.activate();
                    st.s.resume();
                }
                self.native = true;
                self.elsewhere = false;
                self.emit_state();
            }
            Cmd::PlayNext(t) if self.native => {
                if let Engine::Soloist(st) = &self.engine {
                    st.s.add_to_queue(&t.uri);
                    st.s.get_queue();
                }
            }
            Cmd::PlayNext(t) => {
                self.user_queue.push_front(t);
                if self.current.is_none() {
                    self.next(false);
                } else {
                    self.emit_state();
                }
            }
            Cmd::RemoveFromQueue(i) if !self.native => {
                if i < self.user_queue.len() {
                    self.user_queue.remove(i);
                } else {
                    let j = self.pos + 1 + i - self.user_queue.len();
                    if j < self.order.len() {
                        self.order.remove(j);
                    }
                }
                self.emit_state();
            }
            Cmd::RemoveFromQueue(_) => {}
            Cmd::SetSleep(s) => {
                self.sleep = s;
                self.e_volume(self.settings.volume.unwrap_or(u16::MAX / 2));
                self.emit_state();
            }
            Cmd::SetAb(a, b) => {
                self.ab = (a, b.filter(|b| a.is_some_and(|a| *b >= a + 500)));
                self.emit_state();
            }
            Cmd::SetPrefs(p) => {
                let old = std::mem::replace(&mut self.settings.prefs, p);
                self.sync_receiver();
                self.save_settings();
                self.apply_eq();
                if old.output != self.settings.prefs.output
                    && matches!(&self.engine, Engine::Builtin(st) if st.player.is_some())
                {
                    self.reopen_builtin(self.current_pos_ms());
                }
                if old.dj_voice
                    && !self.settings.prefs.dj_voice
                    && self.dj.on
                    && self.current.as_ref().is_some_and(Track::is_clip)
                {
                    self.next_after_current(false);
                }
                if old.discord_id != self.settings.prefs.discord_id {
                    self.emit_state();
                }
                if old.local_dir != self.settings.prefs.local_dir {
                    self.load_page(Route::Local);
                }
            }
            Cmd::LoadOutputs => {
                let ev = self.ev.clone();
                tokio::task::spawn_blocking(move || {
                    let _ = ev.unbounded_send(Event::Outputs(oxytone_audio::Player::outputs()));
                });
            }
            Cmd::LoadStats => self.send(Event::Stats(Box::new(self.stats.clone()))),
            Cmd::ClearStats => {
                self.stats = Default::default();
                self.stats.dirty = true;
                self.stats.save(&self.dir);
                self.send(Event::Stats(Box::new(self.stats.clone())));
            }
            Cmd::CheckUpdate => {
                let ev = self.ev.clone();
                tokio::spawn(async move {
                    let _ = ev.unbounded_send(match latest_release().await {
                        Ok(v) => Event::Update(v),
                        Err(e) => Event::Error(crate::i18n::trf(
                            "Nie udało się sprawdzić aktualizacji: {}",
                            &[&e],
                        )),
                    });
                });
            }
            Cmd::SmartRecs { generation, recs } => self.apply_smart_recs(generation, recs),
            Cmd::ClearQueue => {
                self.user_queue.clear();
                self.emit_state();
            }
            Cmd::SaveSidebar(w) => {
                self.settings.sidebar_w = Some(w);
                self.save_settings();
            }
            Cmd::SaveWindow(rect, maximized) => {
                self.settings.window = Some((rect, maximized));
                self.save_settings();
            }
            Cmd::LoadDevices => {
                let Some(c) = &self.conn else { return };
                let connect = c.connect.clone();
                let ev = self.ev.clone();
                tokio::spawn(async move {
                    match connect.devices().await {
                        Ok((list, _)) => {
                            let _ = ev.unbounded_send(Event::Devices(list));
                        }
                        Err(e) => log::warn!("connect devices: {e}"),
                    }
                });
            }
            Cmd::TransferTo(target) => {
                let Some(c) = &self.conn else { return };
                let connect = c.connect.clone();
                let (ev, tx) = (self.ev.clone(), self.cmd_tx.clone());
                tokio::spawn(async move {
                    let res = async {
                        let (list, active) = connect.devices().await?;
                        let target_dev = list.iter().find(|d| d.id == target).cloned();
                        // Oxytone itself is driven through Soloist ("listen here").
                        if target_dev.as_ref().is_some_and(|d| &*d.name == "Oxytone") {
                            let _ = tx.send(Cmd::TakeOver);
                            return Ok(());
                        }
                        let from = active
                            .or_else(|| {
                                list.iter()
                                    .find(|d| &*d.name == "Oxytone")
                                    .map(|d| d.id.to_string())
                            })
                            .ok_or_else(|| anyhow!("{}", crate::i18n::tr("Nic teraz nie gra")))?;
                        if from == *target {
                            return Ok(());
                        }
                        connect.transfer(&from, &target).await?;
                        let name = target_dev.map(|d| d.name.to_string()).unwrap_or_default();
                        let _ = ev.unbounded_send(Event::Error(crate::i18n::trf(
                            "Przenoszę odtwarzanie na {}…",
                            &[&name],
                        )));
                        Ok::<_, anyhow::Error>(())
                    }
                    .await;
                    if let Err(e) = res {
                        let _ = ev.unbounded_send(Event::Error(crate::i18n::trf(
                            "Urządzenia: {}",
                            &[&e],
                        )));
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    let _ = tx.send(Cmd::LoadDevices);
                });
            }
            Cmd::TogglePlay => {
                if self.current.is_none() {
                    return;
                }
                if crate::platform::demo() {
                    self.set_pos(self.current_pos_ms());
                    self.playing = !self.playing;
                } else if self.playing {
                    self.e_pause();
                } else {
                    self.e_resume();
                }
                self.emit_state();
            }
            Cmd::Next if self.native => {
                if let Engine::Soloist(st) = &self.engine {
                    st.s.skip_next();
                }
            }
            Cmd::Prev if self.native => {
                if let Engine::Soloist(st) = &self.engine {
                    st.s.skip_prev();
                }
            }
            Cmd::Next => self.next(false),
            Cmd::Prev => self.prev(),
            Cmd::Seek(ms) => {
                self.e_seek(ms);
                self.set_pos(ms);
                self.emit_state();
            }
            Cmd::SetVolume(v) => {
                self.e_volume(v);
                self.settings.volume = Some(v);
                self.save_settings();
                self.emit_state();
            }
            Cmd::ToggleShuffle if self.dj.on => {
                self.send(Event::Error(
                    crate::i18n::tr("DJ sam układa kolejność utworów.").into(),
                ));
                self.emit_state();
            }
            Cmd::ToggleShuffle => {
                // Off → shuffle → smart shuffle → off
                let mode = (self.shuffle_mode() + 1) % 3;
                self.settings.shuffle_mode = Some(mode);
                self.settings.shuffle = mode > 0;
                self.save_settings();
                if self.native {
                    if let Engine::Soloist(st) = &self.engine {
                        st.s.set_shuffle(mode > 0);
                    }
                } else {
                    match mode {
                        1 => {
                            let cur = self.order.get(self.pos).copied().unwrap_or(0);
                            if !self.ctx.is_empty() {
                                self.build_order(cur);
                            }
                        }
                        2 => self.fetch_smart_recs(),
                        _ => {
                            // Off: drop pending recommendations, back to the original order.
                            let cur = self.order.get(self.pos).copied().unwrap_or(0);
                            let rec_ids = std::mem::take(&mut self.recommended);
                            let base: Vec<usize> = (0..self.ctx.len())
                                .filter(|&i| !rec_ids.contains(&self.ctx[i].id) || i == cur)
                                .collect();
                            self.order = base;
                            self.pos = self.order.iter().position(|&i| i == cur).unwrap_or(0);
                            self.ctx_gen += 1;
                        }
                    }
                }
                let msg = match mode {
                    1 => "Odtwarzanie losowe włączone",
                    2 => "Inteligentne odtwarzanie losowe – dodaję rekomendacje",
                    _ => "Odtwarzanie losowe wyłączone",
                };
                self.send(Event::Error(crate::i18n::tr(msg).into()));
                self.emit_state();
            }
            Cmd::CycleRepeat => {
                let r = self.repeat().cycle();
                self.settings.repeat = r as u8;
                self.save_settings();
                if self.native {
                    if let Engine::Soloist(st) = &self.engine {
                        st.s.set_repeat(r);
                    }
                }
                self.emit_state();
            }
            Cmd::Enqueue(t) if self.native => {
                if let Engine::Soloist(st) = &self.engine {
                    st.s.add_to_queue(&t.uri);
                    st.s.get_queue();
                }
            }
            Cmd::JumpInQueue(i) if self.native => {
                // Spotify has no "skip to"; skipping forward reaches the same item.
                if let Engine::Soloist(st) = &self.engine {
                    for _ in 0..=i {
                        st.s.skip_next();
                    }
                }
            }
            Cmd::Enqueue(t) => {
                self.user_queue.push_back(t);
                if self.current.is_none() {
                    self.next(false);
                } else {
                    self.emit_state();
                }
            }
            Cmd::JumpInQueue(i) => {
                if i < self.user_queue.len() {
                    self.user_queue.drain(..i);
                    self.next(false);
                } else {
                    let j = i - self.user_queue.len();
                    self.user_queue.clear();
                    if self.pos + 1 + j < self.order.len() {
                        self.pos += 1 + j;
                        self.load_current(0, false);
                    }
                }
            }
            Cmd::SetSaved(id, _) if id.starts_with(LOCAL) || id.starts_with(CLIP) => {}
            Cmd::SetSaved(id, saved) => {
                let Some(c) = &self.conn else { return };
                let session = c.session.clone();
                let ev = self.ev.clone();
                tokio::spawn(async move {
                    let uri = format!("spotify:track:{id}");
                    match crate::collection::write_set(&session, "collection", &[&uri], saved).await
                    {
                        Ok(()) => {
                            let _ = ev.unbounded_send(Event::Saved(id, saved));
                        }
                        Err(e) => {
                            let _ = ev.unbounded_send(Event::Saved(id.clone(), !saved));
                            let _ = ev.unbounded_send(Event::Error(crate::i18n::trf(
                                "Polubione: {}",
                                &[&e],
                            )));
                        }
                    }
                });
            }
            Cmd::Follow(kind, id, follow) => {
                let Some(c) = &self.conn else { return };
                let session = c.session.clone();
                let api = c.api.clone();
                let (ev, tx) = (self.ev.clone(), self.cmd_tx.clone());
                tokio::spawn(async move {
                    let res = match kind {
                        CardKind::Artist => {
                            crate::collection::write_set(
                                &session,
                                "artist",
                                &[&format!("spotify:artist:{id}")],
                                follow,
                            )
                            .await
                        }
                        CardKind::Album => {
                            crate::collection::write_set(
                                &session,
                                "collection",
                                &[&format!("spotify:album:{id}")],
                                follow,
                            )
                            .await
                        }
                        CardKind::Show => {
                            crate::collection::write_set(
                                &session,
                                "show",
                                &[&format!("spotify:show:{id}")],
                                follow,
                            )
                            .await
                        }
                        // Following someone else's playlist = adding it to your rootlist.
                        CardKind::Playlist => {
                            let res = if follow {
                                crate::internal::rootlist_add(
                                    &session,
                                    &format!("spotify:playlist:{id}"),
                                )
                                .await
                            } else {
                                crate::internal::rootlist_remove(&session, &id).await
                            };
                            match res {
                                Ok(()) => Ok(()),
                                Err(e) => {
                                    log::warn!(
                                        "follow via internal API failed ({e}), trying Web API"
                                    );
                                    api.set_following(kind, &id, follow).await
                                }
                            }
                        }
                    };
                    match res {
                        Ok(()) => {
                            crate::internal::invalidate_library().await;
                            let _ = tx.send(Cmd::Load(Route::Library));
                        }
                        Err(e) => {
                            let _ = ev.unbounded_send(Event::Error(crate::i18n::trf(
                                "Biblioteka: {}",
                                &[&e],
                            )));
                        }
                    }
                });
            }
            Cmd::SetSoloistCache(mb) => {
                if !CACHE_SIZES.contains(&mb) {
                    self.send(Event::Error(crate::i18n::tr("Nieprawidłowy rozmiar pamięci podręcznej Soloist.").into()));
                    return;
                }
                self.settings.soloist_cache_mb = Some(mb);
                self.save_settings();
                self.engine_status();
            }
            Cmd::ConfigureSoloist { path, key } => {
                let path = path.trim().trim_matches('"').trim().to_string();
                self.settings.soloist_path = Some(path).filter(|p| !p.is_empty());
                if !key.trim().is_empty() {
                    self.settings.soloist_key = Some(key.trim().to_string());
                }
                self.save_settings();
                if self.conn.is_some() && self.engine_kind() == EngineKind::Soloist {
                    self.start_engine().await;
                } else {
                    self.engine_status();
                }
            }
            Cmd::SetEngine(kind) => {
                if self.engine_kind() == kind && !matches!(self.engine, Engine::None) {
                    return;
                }
                self.settings.engine = Some(kind);
                self.save_settings();
                self.stop_engine();
                self.engine = Engine::None;
                self.play_gen = self.play_gen.wrapping_add(1);
                self.engine_gen = self.engine_gen.wrapping_add(1);
                self.auto_skips = 0;
                self.native = false;
                self.dj_stop();
                self.elsewhere = false;
                self.engine_error = None;
                self.engine_restarts = 0;
                self.playing = false;
                self.loading = false;
                if self.conn.is_some() {
                    self.start_engine().await;
                } else {
                    self.engine_status();
                }
                self.emit_state();
            }
            Cmd::SetAudioQuality(quality) => {
                self.settings.audio_quality = Some(quality as u8);
                self.save_settings();
                crate::audio::set_audio_quality(quality);
                self.engine_status();
            }
            Cmd::Solo(gen_, e) => {
                if gen_ == self.engine_gen {
                    self.on_solo(e);
                }
            }
            Cmd::BuiltinAudio { gen_, result } => self.on_builtin_audio(gen_, result),
            Cmd::Pause => {
                self.e_pause();
                self.emit_state();
            }
            Cmd::SetLanguage(code) => {
                self.settings.language = Some(code);
                self.save_settings();
                crate::internal::invalidate_library().await;
                self.engine_status();
            }
            Cmd::TrackMeta(tracks) => {
                let mut changed = false;
                for t in tracks {
                    if let Some(cur) = self
                        .current
                        .as_mut()
                        .filter(|c| c.uri == t.uri && c.name.is_empty())
                    {
                        *cur = t.clone();
                        changed = true;
                    }
                    for q in self
                        .native_queue
                        .iter_mut()
                        .filter(|q| q.uri == t.uri && q.name.is_empty())
                    {
                        *q = t.clone();
                        changed = true;
                    }
                    for h in self
                        .history
                        .iter_mut()
                        .filter(|h| h.uri == t.uri && h.name.is_empty())
                    {
                        *h = t.clone();
                    }
                }
                if changed {
                    self.emit_state();
                }
            }
            Cmd::RefreshIndex => {
                let Some(c) = &self.conn else { return };
                let session = c.session.clone();
                let ev = self.ev.clone();
                tokio::spawn(async move {
                    match crate::internal::library_index(&session).await {
                        Ok((liked, in_playlists)) => {
                            log::info!(
                                "library index: {} liked, {} in own playlists",
                                liked.len(),
                                in_playlists.len()
                            );
                            let _ = ev.unbounded_send(Event::LibraryIndex {
                                liked,
                                in_playlists,
                            });
                        }
                        Err(e) => log::warn!("library index failed: {e}"),
                    }
                });
            }
            Cmd::PlayRadio(seed) => self.start_radio(seed, true),
            Cmd::RenamePlaylist(id, name) => {
                let Some(c) = &self.conn else { return };
                let (core, api) = (c.session.clone(), c.api.clone());
                let (ev, tx) = (self.ev.clone(), self.cmd_tx.clone());
                tokio::spawn(async move {
                    let res = match crate::internal::playlist_rename(&core, &id, &name).await {
                        Ok(()) => Ok(()),
                        Err(e) => {
                            log::warn!("rename via internal API failed ({e}), trying Web API");
                            api.rename_playlist(&id, &name).await
                        }
                    };
                    match res {
                        Ok(()) => {
                            let _ = tx.send(Cmd::Load(Route::Playlist(id)));
                            let _ = tx.send(Cmd::Load(Route::Library));
                        }
                        Err(e) => {
                            let _ = ev.unbounded_send(Event::Error(crate::i18n::trf(
                                "Zmiana nazwy: {}",
                                &[&e],
                            )));
                        }
                    }
                });
            }
            Cmd::DeletePlaylist(id) => {
                let Some(c) = &self.conn else { return };
                let (core, api) = (c.session.clone(), c.api.clone());
                let (ev, tx) = (self.ev.clone(), self.cmd_tx.clone());
                tokio::spawn(async move {
                    let res = match crate::internal::rootlist_remove(&core, &id).await {
                        Ok(()) => Ok(()),
                        Err(e) => {
                            log::warn!("delete via internal API failed ({e}), trying Web API");
                            api.delete_playlist(&id).await
                        }
                    };
                    let msg = match res {
                        Ok(()) => {
                            let _ = tx.send(Cmd::Load(Route::Library));
                            let _ = tx.send(Cmd::RefreshIndex);
                            crate::i18n::tr("Usunięto playlistę z biblioteki").to_string()
                        }
                        Err(e) => crate::i18n::trf("Usuwanie playlisty: {}", &[&e]),
                    };
                    let _ = ev.unbounded_send(Event::Error(msg));
                });
            }
            Cmd::RemoveFromPlaylist(id, t) => {
                let Some(c) = &self.conn else { return };
                let (core, api) = (c.session.clone(), c.api.clone());
                let (ev, tx) = (self.ev.clone(), self.cmd_tx.clone());
                tokio::spawn(async move {
                    let res = match crate::internal::playlist_remove(&core, &id, &t.uri, None).await
                    {
                        Ok(()) => Ok(()),
                        Err(e) => {
                            log::warn!("remove via internal API failed ({e}), trying Web API");
                            api.remove_from_playlist(&id, &t.uri).await
                        }
                    };
                    let msg = match res {
                        Ok(()) => {
                            let _ = tx.send(Cmd::Load(Route::Playlist(id)));
                            let _ = tx.send(Cmd::RefreshIndex);
                            crate::i18n::trf("Usunięto „{}” z playlisty", &[&t.name])
                        }
                        Err(e) => crate::i18n::trf("Usuwanie z playlisty: {}", &[&e]),
                    };
                    let _ = ev.unbounded_send(Event::Error(msg));
                });
            }
            Cmd::MovePlaylistItem(id, from, before) => {
                let Some(c) = &self.conn else { return };
                let (core, api) = (c.session.clone(), c.api.clone());
                let (ev, tx) = (self.ev.clone(), self.cmd_tx.clone());
                tokio::spawn(async move {
                    let res = match crate::internal::playlist_move(&core, &id, from, before).await {
                        Ok(()) => Ok(()),
                        Err(e) => {
                            log::warn!("move via internal API failed ({e}), trying Web API");
                            api.move_in_playlist(&id, from, before).await
                        }
                    };
                    if let Err(e) = res {
                        let _ = ev.unbounded_send(Event::Error(crate::i18n::trf(
                            "Przenoszenie utworu: {}",
                            &[&e],
                        )));
                        let _ = tx.send(Cmd::Load(Route::Playlist(id)));
                    }
                });
            }
            Cmd::PlayRoute(Route::Dj) => self.dj_ask(None),
            Cmd::PlayRoute(Route::Playlist(id)) if &*id == DJ_PLAYLIST_ID => self.dj_ask(None),
            Cmd::PlayRoute(route) => {
                let Some(c) = &self.conn else { return };
                let session = c.session.clone();
                let tx = self.cmd_tx.clone();
                let ev = self.ev.clone();
                tokio::spawn(async move {
                    use crate::internal;
                    let mut last: Option<TrackListPage> = None;
                    let res: Result<(Arc<Vec<Track>>, Str)> = async {
                        Ok(match &route {
                            Route::Playlist(id) => {
                                internal::playlist(&session, id, |p| last = Some(p)).await?;
                                let p = last.take().ok_or_else(|| {
                                    anyhow!("{}", crate::i18n::tr("pusta playlista").to_string())
                                })?;
                                (p.tracks, p.title)
                            }
                            Route::Liked => {
                                internal::liked(&session, |p| last = Some(p)).await?;
                                let p = last.take().ok_or_else(|| {
                                    anyhow!("{}", crate::i18n::tr("brak polubionych").to_string())
                                })?;
                                (p.tracks, p.title)
                            }
                            Route::Album(id) => {
                                let p = internal::album(&session, id).await?;
                                (p.tracks, p.title)
                            }
                            Route::Artist(id) => {
                                let a = internal::artist(&session, id).await?;
                                (Arc::new(a.top_tracks), a.name)
                            }
                            Route::Show(id) => {
                                let p = internal::show(&session, id).await?;
                                (p.tracks, p.title)
                            }
                            _ => {
                                return Err(anyhow!(
                                    "{}",
                                    crate::i18n::tr("nie można odtworzyć").to_string()
                                ));
                            }
                        })
                    }
                    .await;
                    match res {
                        Ok((tracks, name)) if !tracks.is_empty() => {
                            let _ = tx.send(Cmd::PlayTracks {
                                tracks,
                                index: 0,
                                context: Some(name),
                                context_uri: crate::connect::receiver::context_uri(&route),
                            });
                        }
                        Ok(_) => {
                            let _ = ev.unbounded_send(Event::Error(
                                crate::i18n::tr("Brak utworów do odtworzenia").into(),
                            ));
                        }
                        Err(e) => {
                            let _ = ev.unbounded_send(Event::Error(format!("{e}")));
                        }
                    }
                });
            }
            Cmd::LoadLyrics(t) if t.is_clip() => self.send(Event::Lyrics(t.id, None)),
            Cmd::LoadLyrics(t) => {
                if crate::platform::demo() {
                    self.send(Event::Lyrics(
                        t.id.clone(),
                        Some(crate::demo::lyrics(&t.id)),
                    ));
                    return;
                }
                let session = self.conn.as_ref().map(|c| c.session.clone());
                let lrclib = self.settings.prefs.lrclib;
                let ev = self.ev.clone();
                tokio::spawn(async move {
                    let mut data = crate::local::lyrics(&t);
                    if let (None, Some(s), false) = (&data, session, t.is_local()) {
                        data = crate::internal::lyrics(&s, &t.id)
                            .await
                            .ok()
                            .filter(|d| !d.lines.is_empty());
                    }
                    // LRCLIB also helps when Spotify only has unsynced text.
                    if lrclib && !data.as_ref().is_some_and(|d| d.synced) && !t.artists.is_empty() {
                        let other = crate::lrclib::fetch(&t).await;
                        if data.is_none() || other.as_ref().is_some_and(|o| o.synced) {
                            data = other;
                        }
                    }
                    let _ = ev.unbounded_send(Event::Lyrics(t.id.clone(), data));
                });
            }
            Cmd::CreatePlaylist(name, first) => {
                let Some(c) = &self.conn else { return };
                let (core, api) = (c.session.clone(), c.api.clone());
                let (ev, tx) = (self.ev.clone(), self.cmd_tx.clone());
                tokio::spawn(async move {
                    let created = match crate::internal::playlist_create(&core, &name).await {
                        Ok(id) => Ok(id),
                        Err(e) => {
                            log::warn!("create via internal API failed ({e}), trying Web API");
                            api.create_playlist(&name).await
                        }
                    };
                    match created {
                        Ok(id) => {
                            if let Some(t) = first {
                                if crate::internal::playlist_add(&core, &id, &[t.uri.to_string()])
                                    .await
                                    .is_err()
                                {
                                    let _ = api.add_to_playlist(&id, &t.uri).await;
                                }
                            }
                            crate::internal::invalidate_library().await;
                            let _ = ev.unbounded_send(Event::Error(crate::i18n::trf(
                                "Utworzono playlistę „{}”",
                                &[&name],
                            )));
                            let _ = tx.send(Cmd::Load(Route::Library));
                            let _ = tx.send(Cmd::RefreshIndex);
                        }
                        Err(e) => {
                            let _ = ev.unbounded_send(Event::Error(crate::i18n::trf(
                                "Nie udało się utworzyć playlisty: {}",
                                &[&e],
                            )));
                        }
                    }
                });
            }
            Cmd::AddToPlaylist(pid, t) => {
                let Some(c) = &self.conn else { return };
                let (core, api) = (c.session.clone(), c.api.clone());
                let ev = self.ev.clone();
                tokio::spawn(async move {
                    let res = match crate::internal::playlist_add(&core, &pid, &[t.uri.to_string()])
                        .await
                    {
                        Ok(()) => Ok(()),
                        Err(e) => {
                            log::warn!("add via internal API failed ({e}), trying Web API");
                            api.add_to_playlist(&pid, &t.uri).await
                        }
                    };
                    let msg = match res {
                        Ok(()) => crate::i18n::trf("Dodano „{}” do playlisty", &[&t.name]),
                        Err(e) => crate::i18n::trf("Nie udało się dodać do playlisty: {}", &[&e]),
                    };
                    let _ = ev.unbounded_send(Event::Error(msg));
                });
            }
            Cmd::LoadFriends => {
                let Some(c) = &self.conn else { return };
                let core = c.session.clone();
                let ev = self.ev.clone();
                tokio::spawn(async move {
                    match crate::internal::friend_activity(&core).await {
                        Ok(f) => {
                            let _ = ev.unbounded_send(Event::Friends(f));
                        }
                        Err(e) => log::warn!("friend activity failed: {e}"),
                    }
                });
            }
            Cmd::RestartEngine => {
                if self.conn.is_some() {
                    self.start_engine().await;
                }
            }
            Cmd::RetryLogin => {
                if self.conn.is_none() {
                    self.try_auto_login().await;
                }
            }
            Cmd::FetchImage(key, size) => {
                let api = self.api();
                let ev = self.ev.clone();
                let sem = self.img_sem.clone();
                let covers = self.dir.join("covers");
                tokio::spawn(async move {
                    let _permit = sem.acquire().await;
                    let url = key
                        .split_once('|')
                        .map(|(_, u)| u.to_string())
                        .unwrap_or_else(|| key.to_string());
                    let pixels = match cover_bytes(api, &url, &covers).await {
                        Some(bytes) => tokio::task::spawn_blocking(move || thumbnail(&bytes, size))
                            .await
                            .ok()
                            .flatten(),
                        None => None,
                    };
                    let _ = ev.unbounded_send(Event::Image(key, pixels));
                });
            }
        }
    }

    fn api(&self) -> Option<Arc<Api>> {
        self.conn.as_ref().map(|c| c.api.clone())
    }

    fn load_page(&self, route: Route) {
        if route == Route::Local {
            let (ev, dir) = (self.ev.clone(), self.settings.prefs.local_dir.clone());
            tokio::task::spawn_blocking(move || {
                let page = crate::local::page(dir.as_deref());
                let _ = ev.unbounded_send(Event::Page(Route::Local, PageData::Tracks(page)));
            });
            return;
        }
        if crate::platform::demo() {
            if let Some(d) = crate::demo::page(&route) {
                self.send(Event::Page(route, d));
            }
            return;
        }
        let Some(c) = &self.conn else { return };
        let api = c.api.clone();
        let session = c.session.clone();
        let user = c.user.clone();
        let history = self.history.clone();
        let ev = self.ev.clone();
        tokio::spawn(async move {
            let r = route.clone();
            let send_page = |d: PageData| {
                let _ = ev.unbounded_send(Event::Page(r.clone(), d));
            };
            let res: Result<()> = async {
                match &route {
                    Route::Home => {
                        let _ = &api;
                        send_page(PageData::Home(
                            crate::internal::home(&session, user.clone(), history, None).await?,
                        ));
                    }
                    Route::Library => {
                        send_page(PageData::Library(
                            crate::internal::library_cached(&session, false).await?,
                        ));
                    }
                    Route::Liked => {
                        crate::internal::liked(&session, |p| send_page(PageData::Tracks(p))).await?
                    }
                    Route::Playlist(id) => {
                        crate::internal::playlist(&session, id, |p| send_page(PageData::Tracks(p)))
                            .await?
                    }
                    Route::Album(id) => send_page(PageData::Tracks(
                        crate::internal::album(&session, id).await?,
                    )),
                    Route::Artist(id) => send_page(PageData::Artist(
                        crate::internal::artist(&session, id).await?,
                    )),
                    Route::Show(id) => {
                        send_page(PageData::Tracks(crate::internal::show(&session, id).await?))
                    }
                    Route::Search
                    | Route::Queue
                    | Route::Settings
                    | Route::Lyrics
                    | Route::Dj
                    | Route::Sound
                    | Route::Stats
                    | Route::Local => {}
                }
                Ok(())
            }
            .await;
            if let Err(e) = res {
                let _ = ev.unbounded_send(Event::Error(format!("{e}")));
            }
        });
    }

    // ------------------------------------------------------------ queue

    fn repeat(&self) -> Repeat {
        match self.settings.repeat {
            1 => Repeat::All,
            2 => Repeat::One,
            _ => Repeat::Off,
        }
    }

    fn build_order(&mut self, first: usize) {
        let n = self.ctx.len();
        if self.settings.shuffle {
            let mut rest: Vec<usize> = (0..n).filter(|&i| i != first).collect();
            rest.shuffle(&mut rand::rng());
            self.order = std::iter::once(first).chain(rest).collect();
            self.pos = 0;
        } else {
            self.order = (0..n).collect();
            self.pos = first;
        }
    }

    fn set_pos(&mut self, ms: u32) {
        self.position_ms = ms;
        self.position_at = Instant::now();
    }

    fn current_pos_ms(&self) -> u32 {
        if self.playing {
            self.position_ms + self.position_at.elapsed().as_millis() as u32
        } else {
            self.position_ms
        }
    }

    fn load_current(&mut self, start_ms: u32, auto: bool) {
        let Some(&idx) = self.order.get(self.pos) else {
            return;
        };
        let Some(t) = self.ctx.get(idx).cloned() else {
            return;
        };
        self.play_track(t, start_ms, auto);
    }

    fn play_track(&mut self, t: Track, start_ms: u32, auto: bool) {
        if crate::platform::demo() {
            self.playing = true;
            self.after_play(t, start_ms);
            self.loading = false;
            self.emit_state();
            return;
        }
        if t.is_clip() {
            match self.dj.clips.get(&t.uri).map(|c| c.audio.clone()) {
                Some(audio) if matches!(self.engine, Engine::Builtin(_)) => {
                    self.play_own(t, audio, FORMAT_VOICE, start_ms)
                }
                _ => self.next_after_current(true),
            }
            return;
        }
        if t.is_local() {
            self.play_own(t, Arc::new(Vec::new()), FORMAT_LOCAL, start_ms);
            return;
        }
        if self.conn.is_none() {
            return;
        }
        if matches!(self.engine, Engine::Builtin(_)) {
            self.play_builtin(t, start_ms, auto);
            return;
        }
        if let Engine::Soloist(st) = &mut self.engine {
            if !st.logged_in {
                let _ = self.ev.unbounded_send(Event::Error(
                    crate::i18n::tr(
                        "Najpierw sparuj Soloist: w aplikacji Spotify wybierz urządzenie „Oxytone”",
                    )
                    .into(),
                ));
                return;
            }
            if !st.active {
                st.s.activate();
            }
            if !st.neutral {
                st.s.neutral_options();
                st.neutral = true;
            }
            st.s.play_uri(&t.uri);
            if start_ms > 0 {
                st.s.seek(start_ms);
            }
            st.expect = Some(t.uri.clone());
            st.confirmed = false;
            self.after_play(t, start_ms);
            return;
        }
        self.send(Event::Error(self.engine_error.clone().unwrap_or_else(
            || crate::i18n::tr("Odtwarzacz nie jest gotowy – sprawdź Ustawienia").into(),
        )));
    }

    /// Plays audio that needs no download: a file from the user's own folder or a DJ clip.
    fn play_own(&mut self, t: Track, data: Arc<Vec<u8>>, format: u32, start_ms: u32) {
        let Engine::Builtin(st) = &mut self.engine else {
            self.send(Event::Error(
                crate::i18n::tr("Pliki lokalne wymagają wbudowanego silnika.").into(),
            ));
            return;
        };
        if let Some(old) = st.player.take() {
            old.fade_out(std::time::Duration::from_millis(FADE_MS));
        }
        self.play_gen = self.play_gen.wrapping_add(1);
        self.playing = true;
        self.after_play(t.clone(), start_ms);
        if let Err(e) = self.install_builtin(&t, data, format, start_ms, true) {
            if t.is_clip() {
                log::warn!("dj clip: {e}");
                self.next_after_current(true);
                return;
            }
            self.fail_builtin(crate::i18n::trf("Błąd odtwarzacza audio: {}", &[&e]));
        }
    }

    /// Built-in playback: fetch + decrypt Spotify audio off the backend loop, then
    /// decode it into the in-process cpal output through `oxytone-audio`.
    fn play_builtin(&mut self, t: Track, start_ms: u32, auto: bool) {
        let Some(core) = self.conn.as_ref().map(|c| c.session.clone()) else {
            return;
        };
        self.play_gen = self.play_gen.wrapping_add(1);
        let gen_ = self.play_gen;
        if !auto {
            self.auto_skips = 0;
        }

        // Reuse already decrypted audio for the same track (repeat-one, reselecting).
        let reuse = match &self.engine {
            Engine::Builtin(st) if st.uri.as_deref() == Some(&*t.uri) => {
                st.data.clone().zip(st.format_code)
            }
            _ => None,
        };
        if let Some((data, format)) = reuse {
            if let Engine::Builtin(st) = &mut self.engine {
                st.want_play = true;
                st.loading_auto = auto;
            }
            self.playing = true;
            self.after_play(t.clone(), start_ms);
            if let Err(e) = self.install_builtin(&t, data, format, start_ms, true) {
                self.fail_builtin(crate::i18n::trf("Błąd odtwarzacza audio: {}", &[&e]));
            }
            return;
        }

        if let Engine::Builtin(st) = &mut self.engine {
            if let Some(old) = st.player.take() {
                old.fade_out(std::time::Duration::from_millis(FADE_MS));
            }
            st.data = None;
            st.uri = Some(t.uri.clone());
            st.format_code = None;
            st.format_label = "".into();
            st.want_play = true;
            st.loading_auto = auto;
        } else {
            return;
        }
        self.playing = true;
        let uri = t.uri.to_string();
        self.after_play(t, start_ms);
        let tx = self.cmd_tx.clone();
        log::info!("built-in: fetching {}", uri);
        tokio::spawn(async move {
            let result = core.fetch_decrypted_ogg(&uri).await;
            let result = match result {
                Ok((format, bytes)) => Ok((format, Arc::new(bytes))),
                Err(e) => Err((crate::audio::error_status(&e), format!("{e}"))),
            };
            let _ = tx.send(Cmd::BuiltinAudio { gen_, result });
        });
    }

    fn after_play(&mut self, t: Track, start_ms: u32) {
        self.occurrence = self.occurrence.wrapping_add(1);
        self.check_saved(&t.id);
        if t.is_clip() {
            if let Some(text) = self.dj.clips.get(&t.uri).map(|c| c.text.clone()) {
                self.dj_say(DjLine::Voice(text));
            }
        } else {
            self.history.retain(|h| h.id != t.id);
            self.history.insert(0, t.clone());
            self.history.truncate(30);
        }
        if self.current.as_ref().is_none_or(|c| c.uri != t.uri) {
            self.ab = (None, None);
        }
        self.stats.begin();
        self.current = Some(t);
        self.loading = true;
        self.set_pos(start_ms);
        self.emit_state();
    }

    fn check_saved(&self, _id: &Str) {
        // Liked state comes from the library index (internal collection service).
    }

    fn next(&mut self, auto: bool) {
        if auto && self.sleep == Sleep::EndOfTrack {
            self.sleep = Sleep::Off;
            self.e_pause();
            self.playing = false;
            self.set_pos(0);
            self.emit_state();
            return;
        }
        if auto && self.repeat() == Repeat::One {
            if let Some(t) = self.current.clone().filter(|t| !t.is_clip()) {
                self.play_track(t, 0, auto);
                return;
            }
        }
        self.next_after_current(auto);
    }

    /// Advance the queue without applying repeat-one (used for normal next and for
    /// skipping license-restricted tracks during auto-advance).
    fn next_after_current(&mut self, auto: bool) {
        if let Some(t) = self.user_queue.pop_front() {
            self.play_track(t, 0, auto);
            return;
        }
        // "Next" means the next song; the DJ only talks when a song ends by itself.
        let talk = auto && self.settings.prefs.dj_voice;
        let from = self.pos + 1;
        if let Some(next) = (from..self.order.len()).find(|&p| talk || !self.clip_at(p)) {
            self.pos = next;
            self.load_current(0, auto);
        } else if self.dj.on {
            self.dj_more(true);
        } else if self.repeat() != Repeat::Off && !self.order.is_empty() {
            self.pos = 0;
            self.load_current(0, auto);
        } else if auto
            && self.current.is_some()
            && self
                .current
                .as_ref()
                .is_some_and(|t| t.uri.starts_with("spotify:track:"))
        {
            let seed = self.current.clone().unwrap();
            self.start_radio(seed, false);
        } else if auto {
            self.e_pause();
            self.playing = false;
            self.set_pos(0);
            self.emit_state();
        }
    }

    fn prev(&mut self) {
        let back = (0..self.pos).rev().find(|&p| !self.clip_at(p));
        match back {
            Some(p) if self.current_pos_ms() <= 3000 => {
                self.pos = p;
                self.load_current(0, false);
            }
            _ => {
                self.e_seek(0);
                self.set_pos(0);
                self.emit_state();
            }
        }
    }

    // ================================================================ DJ

    fn clip_at(&self, pos: usize) -> bool {
        self.order
            .get(pos)
            .and_then(|&i| self.ctx.get(i))
            .is_some_and(Track::is_clip)
    }

    fn emit_dj(&self) {
        self.send(Event::Dj(DjView {
            busy: self.dj.job.is_some_and(|append| !append || self.dj.advance),
            feed: self.dj.feed.iter().cloned().collect(),
        }));
    }

    fn dj_say(&mut self, line: DjLine) {
        if self.dj.feed.back() != Some(&line) {
            self.dj.feed.push_back(line);
            if self.dj.feed.len() > 60 {
                self.dj.feed.pop_front();
            }
        }
        self.emit_dj();
    }

    /// Something else plays now: forget the set and any answer still on its way.
    fn dj_stop(&mut self) {
        let feed = std::mem::take(&mut self.dj.feed);
        self.dj = Dj {
            gen_: self.dj.gen_ + 1,
            feed,
            ..Default::default()
        };
        self.emit_dj();
    }

    fn dj_ask(&mut self, prompt: Option<String>) {
        let prompt = prompt
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty());
        let shown = prompt
            .clone()
            .unwrap_or_else(|| crate::i18n::tr("Niech DJ wybierze").into());
        self.dj_say(DjLine::You(shown.into()));
        if prompt
            .as_ref()
            .is_some_and(|p| p.chars().count() > crate::dj::MAX_PROMPT)
        {
            self.dj_say(DjLine::Error(
                crate::i18n::tr("Wpisz prośbę, do 500 znaków.").into(),
            ));
        } else if matches!(self.engine, Engine::Builtin(_)) || crate::platform::demo() {
            self.dj.advance = false;
            self.dj_load(false, prompt);
        } else if prompt.is_none() {
            self.play_context(DJ_URI);
        } else {
            self.dj_say(DjLine::Error(
                crate::i18n::tr(
                    "Prośby do DJ-a działają z wbudowanym silnikiem. Zmienisz go w Ustawieniach.",
                )
                .into(),
            ));
        }
    }

    fn dj_load(&mut self, append: bool, prompt: Option<String>) {
        self.dj.gen_ += 1;
        let gen_ = self.dj.gen_;
        let tx = self.cmd_tx.clone();
        if crate::platform::demo() {
            self.dj.job = Some(append);
            self.emit_dj();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
                let _ = tx.send(Cmd::DjPage {
                    gen_,
                    append,
                    page: Ok(crate::demo::dj(gen_ as usize, prompt.is_some())),
                });
            });
            return;
        }
        let Some(core) = self.conn.as_ref().map(|c| c.session.clone()) else {
            return;
        };
        self.dj.job = Some(append);
        let cursor = if append { self.dj.next.take() } else { None };
        self.emit_dj();
        tokio::spawn(async move {
            let work = async {
                match (cursor, prompt) {
                    (Some(c), _) => c.load(&core).await,
                    (None, Some(p)) => crate::dj::request(&core, &p).await,
                    (None, None) => crate::dj::start(&core).await,
                }
            };
            let page = tokio::time::timeout(std::time::Duration::from_secs(40), work)
                .await
                .unwrap_or_else(|_| {
                    Err(crate::i18n::tr("DJ nie odpowiedział na czas. Spróbuj ponownie.").into())
                });
            let _ = tx.send(Cmd::DjPage { gen_, append, page });
        });
    }

    /// Fetches the next set, or hurries up the one already on its way.
    fn dj_more(&mut self, advance: bool) {
        if advance {
            self.dj.advance = true;
            self.loading = !self.playing;
            self.emit_state();
        }
        if self.dj.job.is_none() {
            self.dj_load(true, None);
        } else {
            self.emit_dj();
        }
    }

    /// Keeps the DJ's queue filled.
    fn dj_tick(&mut self) {
        if !self.dj.on || !self.playing || self.loading || self.dj.job.is_some() {
            return;
        }
        let left = self.order.len().saturating_sub(self.pos + 1);
        let current = self.current.as_ref().map(|t| t.uri.clone());
        if (self.dj.next.is_some() && left <= 7) || (left == 0 && self.dj.refill_for != current) {
            self.dj.refill_for = current;
            self.dj_more(false);
        }
    }

    /// Jumps to the next thing the DJ says, or to a new set.
    fn dj_skip(&mut self) {
        if self.native {
            if let Engine::Soloist(st) = &self.engine {
                st.s.skip_next();
            }
            return;
        }
        if !self.dj.on {
            self.dj_ask(None);
            return;
        }
        // Clips right after the current one belong to the same segment.
        let song = (self.pos..self.order.len())
            .find(|&p| !self.clip_at(p))
            .unwrap_or(self.pos);
        match (song + 1..self.order.len()).find(|&p| self.clip_at(p)) {
            Some(p) if self.settings.prefs.dj_voice => {
                self.pos = p;
                self.load_current(0, true);
            }
            Some(p) => {
                self.pos = p;
                self.next_after_current(true);
            }
            None => self.dj_more(true),
        }
    }

    fn on_dj_page(&mut self, gen_: u64, append: bool, page: Result<crate::dj::Page, String>) {
        if gen_ != self.dj.gen_ {
            return;
        }
        self.dj.job = None;
        let advance = std::mem::take(&mut self.dj.advance);
        let page = match page {
            Ok(p) => p,
            Err(e) => {
                self.dj.next = None;
                self.dj_say(DjLine::Error(e.into()));
                if advance && !self.playing {
                    self.loading = false;
                    self.emit_state();
                }
                return;
            }
        };
        let voice = self.settings.prefs.dj_voice;
        if page.missed_voice && voice {
            self.dj_say(DjLine::Note(
                crate::i18n::tr("Części zapowiedzi nie udało się pobrać. Muzyka gra dalej.").into(),
            ));
        }
        self.dj.next = page.next;
        self.dj.refill_for = None;
        if append {
            for &i in self.order.iter().take(self.pos) {
                self.dj.clips.remove(&self.ctx[i].uri);
            }
            self.dj.clips.extend(page.clips);
            let base = self.ctx.len();
            let mut all = (*self.ctx).clone();
            all.extend(page.tracks);
            self.order.extend(base..all.len());
            self.ctx = Arc::new(all);
            if advance {
                self.next_after_current(true);
            } else {
                self.emit_state();
            }
        } else {
            self.leave_native();
            self.dj.on = true;
            self.dj.clips = page.clips;
            self.ctx = Arc::new(page.tracks);
            self.ctx_gen += 1;
            self.recommended.clear();
            self.context_name = Some(crate::i18n::tr("DJ").into());
            self.context_uri = None;
            self.order = (0..self.ctx.len()).collect();
            self.pos = if voice {
                0
            } else {
                (0..self.order.len())
                    .find(|&p| !self.clip_at(p))
                    .unwrap_or(0)
            };
            if !self.clip_at(self.pos) {
                self.dj_say(DjLine::Note(
                    crate::i18n::tr("Twój set jest gotowy.").into(),
                ));
            }
            self.auto_skips = 0;
            self.load_current(0, false);
        }
        self.emit_dj();
    }

    /// Plays the radio mix of `seed`. `from_seed`: start with the seed track itself.
    fn start_radio(&mut self, seed: Track, from_seed: bool) {
        let Some(c) = &self.conn else { return };
        let session = c.session.clone();
        let (tx, ev) = (self.cmd_tx.clone(), self.ev.clone());
        tokio::spawn(async move {
            match crate::internal::radio(&session, &seed).await {
                Ok(mut list) => {
                    list.retain(|t| t.id != seed.id);
                    if from_seed {
                        list.insert(0, seed.clone());
                    }
                    if list.is_empty() {
                        return;
                    }
                    let _ = tx.send(Cmd::PlayTracks {
                        tracks: Arc::new(list),
                        index: 0,
                        context: Some(crate::i18n::trf("Radio: {}", &[&seed.name]).into()),
                        context_uri: None,
                    });
                }
                Err(e) => {
                    let _ = ev.unbounded_send(Event::Error(crate::i18n::trf("Radio: {}", &[&e])));
                }
            }
        });
    }

    fn shuffle_mode(&self) -> u8 {
        self.settings
            .shuffle_mode
            .unwrap_or(if self.settings.shuffle { 1 } else { 0 })
    }

    fn is_dj(&self) -> bool {
        self.dj.on || self.native && self.native_context.as_deref() == Some(DJ_URI)
    }

    fn near_end(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|t| t.duration_ms > 0 && self.current_pos_ms() + 5000 >= t.duration_ms)
    }

    /// Spotify takes over: follow whatever Soloist plays.
    fn enter_native(&mut self, item: &serde_json::Value) {
        log::info!("following Spotify playback");
        self.native = true;
        self.user_queue.clear();
        self.recommended.clear();
        self.native_queue.clear();
        if let Engine::Soloist(st) = &mut self.engine {
            st.expect = None;
            st.confirmed = true;
            st.neutral = false;
            st.s.get_queue();
        }
        self.follow_spotify(item);
    }

    fn follow_spotify(&mut self, item: &serde_json::Value) {
        if let Some(t) = crate::soloist::entity_track(item) {
            let changed = self.current.as_ref().map(|c| &c.uri) != Some(&t.uri);
            if changed && t.uri.starts_with("spotify:track:") {
                self.history.retain(|h| h.id != t.id);
                self.history.insert(0, t.clone());
                self.history.truncate(30);
            }
            if t.name.is_empty() {
                self.hydrate(vec![t.uri.to_string()]);
            }
            self.current = Some(t);
            self.loading = false;
        }
    }

    /// Asks Spotify for the metadata of bare track URIs (Soloist reports remote playback
    /// without names or covers); the result comes back as `Cmd::TrackMeta`.
    fn hydrate(&self, uris: Vec<String>) {
        let uris: Vec<String> = uris
            .into_iter()
            .filter(|u| u.starts_with("spotify:track:"))
            .collect();
        let Some(c) = &self.conn else { return };
        if uris.is_empty() {
            return;
        }
        let session = c.session.clone();
        let tx = self.cmd_tx.clone();
        tokio::spawn(async move {
            match crate::internal::tracks(&session, &uris).await {
                Ok(t) if !t.is_empty() => {
                    let _ = tx.send(Cmd::TrackMeta(t));
                }
                Ok(_) => {}
                Err(e) => log::warn!("track metadata: {e}"),
            }
        });
    }

    fn leave_native(&mut self) {
        self.native = false;
        self.native_queue.clear();
        self.native_context = None;
        self.elsewhere = false;
    }

    /// Spotify plays a whole context itself (AI DJ).
    fn play_context(&mut self, uri: &str) {
        self.dj_stop();
        let Engine::Soloist(st) = &mut self.engine else {
            self.send(Event::Error(
                crate::i18n::tr("Odtwarzacz nie jest gotowy – sprawdź Ustawienia").into(),
            ));
            return;
        };
        if !st.logged_in {
            let _ = self.ev.unbounded_send(Event::Error(
                crate::i18n::tr(
                    "Najpierw sparuj Soloist: w aplikacji Spotify wybierz urządzenie „Oxytone”",
                )
                .into(),
            ));
            return;
        }
        if !st.active {
            st.s.activate();
        }
        st.s.play_uri(uri);
        st.expect = None;
        st.confirmed = true;
        st.neutral = false;
        self.native = true;
        self.native_context = Some(uri.to_string());
        self.native_queue.clear();
        self.user_queue.clear();
        self.recommended.clear();
        self.loading = true;
        self.context_name = (uri == DJ_URI).then(|| crate::i18n::tr("DJ").into());
        self.emit_state();
    }

    /// Smart shuffle: fetch songs similar to this list (radio of a few of its tracks).
    fn fetch_smart_recs(&mut self) {
        let Some(c) = &self.conn else { return };
        if self.ctx.is_empty() {
            return;
        }
        let core = c.session.clone();
        let ctx = self.ctx.clone();
        let generation = self.ctx_gen;
        let tx = self.cmd_tx.clone();
        // Seeds: the current song plus two random ones from the list.
        let mut seeds: Vec<Track> = self.current.iter().cloned().collect();
        let mut pool: Vec<&Track> = ctx
            .iter()
            .filter(|t| t.uri.starts_with("spotify:track:"))
            .collect();
        pool.shuffle(&mut rand::rng());
        seeds.extend(pool.into_iter().take(2).cloned());
        tokio::spawn(async move {
            let have: std::collections::HashSet<&str> = ctx.iter().map(|t| &*t.id).collect();
            let wanted = (ctx.len() / 3).clamp(5, 30);
            let mut recs: Vec<Track> = Vec::new();
            for seed in &seeds {
                if let Ok(list) = crate::internal::radio(&core, seed).await {
                    for t in list {
                        if !have.contains(&*t.id) && !recs.iter().any(|r| r.id == t.id) {
                            recs.push(t);
                        }
                    }
                }
            }
            recs.shuffle(&mut rand::rng());
            recs.truncate(wanted);
            let _ = tx.send(Cmd::SmartRecs { generation, recs });
        });
    }

    /// Inserts recommendations after the current song, one in every three places.
    fn apply_smart_recs(&mut self, generation: u64, recs: Vec<Track>) {
        if generation != self.ctx_gen || self.shuffle_mode() != 2 || self.native || recs.is_empty()
        {
            return;
        }
        let base = self.ctx.len();
        let mut all = (*self.ctx).clone();
        all.extend(recs.iter().cloned());
        self.ctx = Arc::new(all);
        for t in &recs {
            self.recommended.insert(t.id.clone());
        }
        let mut at = self.pos + 3;
        for i in 0..recs.len() {
            let at_clamped = at.min(self.order.len());
            self.order.insert(at_clamped, base + i);
            at = at_clamped + 3;
        }
        log::info!("smart shuffle: {} recommendations added", recs.len());
        self.emit_state();
    }

    fn emit_state(&self) {
        crate::discord::update(
            &self.settings.prefs.discord_id,
            self.current
                .as_ref()
                .filter(|t| !self.elsewhere && !t.is_clip()),
            self.playing && !self.loading,
            self.current_pos_ms(),
        );
        crate::mediakeys::update(crate::mediakeys::NowPlaying::from_track(
            self.current.as_ref(),
            self.playing,
        ));
        let upcoming: Vec<Track> = if self.native {
            self.native_queue.iter().take(50).cloned().collect()
        } else {
            self.order
                .iter()
                .skip(self.pos + 1)
                .take(50)
                .filter_map(|&i| self.ctx.get(i).cloned())
                .collect()
        };
        let volume = self.settings.volume.unwrap_or(u16::MAX / 2);
        self.send(Event::Playback(PlaybackState {
            track: self.current.clone(),
            playing: self.playing,
            loading: self.loading,
            position_ms: self.current_pos_ms(),
            shuffle: self.shuffle_mode() > 0 && !self.dj.on,
            repeat: self.repeat(),
            volume,
            user_queue: self.user_queue.iter().take(50).cloned().collect(),
            upcoming,
            context_name: self.context_name.clone(),
            native: self.native,
            is_dj: self.is_dj(),
            elsewhere: self.elsewhere,
            shuffle_mode: if self.dj.on { 0 } else { self.shuffle_mode() },
            recommended: self.recommended.iter().cloned().collect(),
            format: match &self.engine {
                Engine::Builtin(st) if !st.format_label.is_empty() => Some(st.format_label.clone()),
                _ => crate::platform::demo().then(|| "FLAC 16-bit • 44.1 kHz".into()),
            },
            sleep: self.sleep,
            ab: self.ab,
        }));
    }
}

/// Cover file from a local song, the disk cache or the network.
async fn cover_bytes(
    api: Option<Arc<Api>>,
    url: &str,
    covers: &std::path::Path,
) -> Option<Vec<u8>> {
    if let Some(p) = crate::local::path_of(url) {
        return tokio::task::spawn_blocking(move || oxytone_audio::local::probe_embedded_cover(&p))
            .await
            .ok()
            .flatten();
    }
    if let Some(n) = url.strip_prefix("demo:") {
        return Some(crate::demo::cover(n.parse().ok()?));
    }
    use sha2::Digest;
    let name: String = sha2::Sha256::digest(url.as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect();
    let file = covers.join(name);
    if let Ok(b) = tokio::fs::read(&file).await {
        if !b.is_empty() {
            return Some(b);
        }
    }
    let bytes = api?.fetch_bytes(url).await.ok()?;
    let _ = tokio::fs::create_dir_all(covers).await;
    let _ = tokio::fs::write(&file, &bytes).await;
    Some(bytes)
}

/// Keeps the cover cache under 200 MB, dropping the oldest files.
fn trim_covers(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<_> = rd
        .flatten()
        .filter_map(|e| {
            e.metadata()
                .ok()
                .filter(|m| m.is_file())
                .and_then(|m| Some((m.modified().ok()?, m.len(), e.path())))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, path) in files {
        if total <= 200 << 20 {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= len;
        }
    }
}

/// Newest GitHub release if its version is higher than ours: (version, page).
async fn latest_release() -> Result<Option<(String, String)>> {
    let v: serde_json::Value = reqwest::Client::builder()
        .user_agent("Oxytone")
        .timeout(std::time::Duration::from_secs(15))
        .build()?
        .get("https://api.github.com/repos/ItsSKYT/Oxytone/releases/latest")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let tag = v["tag_name"]
        .as_str()
        .unwrap_or("")
        .trim_start_matches('v')
        .to_string();
    let page = v["html_url"]
        .as_str()
        .filter(|u| u.starts_with("https://github.com/"))
        .unwrap_or("")
        .to_string();
    Ok(
        (version_key(&tag) > version_key(env!("CARGO_PKG_VERSION")) && !page.is_empty())
            .then_some((tag, page)),
    )
}

fn version_key(v: &str) -> Vec<u32> {
    v.split(['.', '-'])
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

fn stream_title(t: &Track) -> String {
    if t.artists.is_empty() {
        t.name.to_string()
    } else {
        format!("{} - {}", t.artists, t.name)
    }
}

fn audio_format_label(format: u32, sample_rate: u32) -> String {
    let label = match format {
        0 => "Ogg Vorbis 96 kbps",
        1 => "Ogg Vorbis 160 kbps",
        2 => "Ogg Vorbis 320 kbps",
        16 => "FLAC 16-bit",
        22 => "FLAC 24-bit",
        FORMAT_LOCAL => crate::i18n::tr("Plik lokalny"),
        FORMAT_VOICE => crate::i18n::tr("Głos DJ-a"),
        _ => "Audio",
    };
    if sample_rate > 0 {
        format!("{} • {:.1} kHz", label, sample_rate as f32 / 1000.0)
    } else {
        label.to_string()
    }
}

/// Debug-only smoke test of the internal API (enable with OXYTONE_SELFTEST=1).
/// Logs only counts and timings, never content.
async fn selftest(s: Arc<Core>) {
    use crate::internal;
    let t = Instant::now();
    match internal::rootlist(&s).await {
        Ok(pl) => {
            log::info!(
                "SELFTEST rootlist: {} playlists ({:?})",
                pl.len(),
                t.elapsed()
            );
            if let Some(first) = pl.first() {
                let mut n = 0;
                let r = internal::playlist(&s, &first.id, |p| n = p.tracks.len()).await;
                log::info!("SELFTEST playlist: {n} tracks, err={:?}", r.err());
            }
        }
        Err(e) => log::error!("SELFTEST rootlist failed: {e}"),
    }
    let mut liked: Vec<Track> = Vec::new();
    let r = internal::liked(&s, |p| liked = (*p.tracks).clone()).await;
    log::info!(
        "SELFTEST liked: {} tracks, err={:?} ({:?})",
        liked.len(),
        r.err(),
        t.elapsed()
    );
    if let Some(tr) = liked.first() {
        match internal::lyrics(&s, &tr.id).await {
            Ok(l) => log::info!(
                "SELFTEST lyrics: {} lines, synced={}",
                l.lines.len(),
                l.synced
            ),
            Err(e) => log::info!("SELFTEST lyrics: none ({e})"),
        }
        log::info!("SELFTEST first liked has cover: {}", tr.image.is_some());
        if let Some(al) = &tr.album_id {
            match internal::album(&s, al).await {
                Ok(a) => log::info!(
                    "SELFTEST album: {} tracks, cover={}",
                    a.tracks.len(),
                    a.image.is_some()
                ),
                Err(e) => log::error!("SELFTEST album failed: {e}"),
            }
        }
        if let Some(ar) = &tr.artist_id {
            match internal::artist(&s, ar).await {
                Ok(a) => log::info!(
                    "SELFTEST artist: top {} albums {} singles {} related {} bio {} chars",
                    a.top_tracks.len(),
                    a.albums.len(),
                    a.singles.len(),
                    a.related.len(),
                    a.bio.len()
                ),
                Err(e) => log::error!("SELFTEST artist failed: {e}"),
            }
        }
        match internal::radio(&s, tr).await {
            Ok(r) => log::info!("SELFTEST radio: {} tracks", r.len()),
            Err(e) => log::error!("SELFTEST radio failed: {e}"),
        }
    }
    match internal::show(&s, "4rOoJ6Egrf8K2IrywzwOMk").await {
        Ok(p) => log::info!("SELFTEST show: {} episodes", p.tracks.len()),
        Err(e) => log::warn!("SELFTEST show failed: {e}"),
    }
    match internal::library(&s).await {
        Ok(l) => log::info!(
            "SELFTEST library: {} playlists, {} albums, {} artists, {} shows",
            l.playlists.len(),
            l.albums.len(),
            l.artists.len(),
            l.shows.len()
        ),
        Err(e) => log::error!("SELFTEST library failed: {e}"),
    }
    match internal::home(&s, "x".into(), Vec::new(), None).await {
        Ok(h) => log::info!(
            "SELFTEST home: {} recent contexts, {} playlists",
            h.recent_contexts.len(),
            h.playlists.len()
        ),
        Err(e) => log::error!("SELFTEST home failed: {e}"),
    }
    match internal::library_index(&s).await {
        Ok((l, p)) => log::info!(
            "SELFTEST index: {} liked, {} in playlists",
            l.len(),
            p.len()
        ),
        Err(e) => log::error!("SELFTEST index failed: {e}"),
    }
    match internal::search(&s, "daft punk").await {
        Ok(p) => log::info!(
            "SELFTEST search: {} tracks, {} albums, {} artists",
            p.tracks.len(),
            p.albums.len(),
            p.artists.len()
        ),
        Err(e) => log::error!("SELFTEST search failed: {e}"),
    }
    log::info!("SELFTEST done ({:?})", t.elapsed());
}

/// Decodes a cover and shrinks it to fit `size` x `size`, returning BGRA pixels for GPUI.
/// Keeping covers at display size is what keeps RAM/VRAM low with hundreds of thumbnails.
fn thumbnail(bytes: &[u8], size: u32) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > size || img.height() > size {
        img.resize_to_fill(size, size, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut rgba = img.to_rgba8();
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let (w, h) = rgba.dimensions();
    Some((w, h, rgba.into_raw()))
}
