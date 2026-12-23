//! Spotify's DJ without Spotify's player: sets come from the "lexicon" session, typed requests go
//! through playlist signals, and the spoken lines are fetched as MP3 clips that sit between songs.
//!
//! Protocol ported from Davidonchik/rustify (MIT licence, © Davidonchik).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use base64::{Engine, prelude::BASE64_STANDARD as B64};
use reqwest::Method;
use serde_json::{Value, json};

use crate::audio::{field_string, field_varint, first_bytes, parse_fields};
use crate::core::Core;
use crate::i18n::tr;
use crate::model::{CLIP, DJ_PLAYLIST_ID, DJ_URI, Str, Track};

const SESSION: &str = "lexicon-session-provider/context-resolve/v2/session";
const NEXT: &str = "list-next-page";
/// Longest typed request Spotify accepts.
pub const MAX_PROMPT: usize = 500;
type Result<T> = std::result::Result<T, String>;

#[derive(Clone)]
pub struct Clip {
    pub audio: Arc<Vec<u8>>,
    pub text: Str,
}

impl std::fmt::Debug for Clip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Clip({} B)", self.audio.len())
    }
}

/// One set: songs with the DJ's clips in between (`Track::is_clip`).
#[derive(Debug, Default)]
pub struct Page {
    pub tracks: Vec<Track>,
    pub clips: HashMap<Str, Clip>,
    pub next: Option<Cursor>,
    pub missed_voice: bool,
}

/// Where the next set comes from.
#[derive(Clone, Debug)]
pub enum Cursor {
    Radio(String),
    Request { revision: Value, action: Value, ids: Vec<String> },
}

#[derive(Default)]
struct Line {
    ssml: String,
    provider: String,
    voice: String,
    image: String,
}

fn nested(buf: &[u8], tag: u32) -> Option<&[u8]> {
    first_bytes(&parse_fields(buf).ok()?, tag)
}

/// Readable text of a spoken line.
fn plain(ssml: &str) -> String {
    let mut out = String::with_capacity(ssml.len());
    let mut tag = false;
    for ch in ssml.chars() {
        match ch {
            '<' => tag = true,
            '>' if tag => {
                tag = false;
                out.push(' ');
            }
            _ if !tag => out.push(ch),
            _ => {}
        }
    }
    let out = out
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    let mut text = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for p in [".", ",", "!", "?", ";", ":"] {
        text = text.replace(&format!(" {p}"), p);
    }
    text
}

pub fn clip_track(text: &str, duration_ms: u32, image: Option<Str>) -> Track {
    static ID: AtomicU64 = AtomicU64::new(1);
    let uri: Str = format!("{CLIP}{}", ID.fetch_add(1, Ordering::Relaxed)).into();
    log::debug!("dj clip {uri}: {} chars", text.len());
    Track {
        id: uri.clone(),
        uri,
        name: tr("DJ mówi").into(),
        artists: "Spotify DJ".into(),
        artist_id: None,
        album: "".into(),
        album_id: None,
        duration_ms,
        image,
        explicit: false,
    }
}

impl Line {
    fn metadata(v: &Value, slot: &str) -> Option<Self> {
        let value = |k: &str| v[format!("narration.{slot}.{k}")].as_str().unwrap_or("").to_owned();
        let ssml = value("ssml");
        (!ssml.is_empty()).then(|| Self { ssml, provider: value("tts_provider"), voice: value("voice"), image: value("image") })
    }

    fn auxiliary(attrs: &Value, slot: u32) -> Option<Self> {
        let list = attrs["formatAttributes"].as_array()?;
        let encoded = list.iter().find(|kv| kv["key"] == "auxiliary_media")?["value"].as_str()?;
        if encoded.len() > 200_000 {
            return None;
        }
        let data = B64.decode(encoded).ok()?;
        let item = nested(nested(&data, slot)?, 1)?;
        let tts = nested(nested(item, 2)?, 1)?;
        let value = |n| String::from_utf8_lossy(nested(tts, n).unwrap_or_default()).into_owned();
        let ssml = value(2);
        (!ssml.is_empty()).then(|| Self { ssml, voice: value(3), provider: value(4), ..Default::default() })
    }

    fn request(&self) -> Vec<u8> {
        let provider = match self.provider.as_str() {
            "CLOUD_TTS" => 1,
            "READSPEAKER" => 2,
            "POLLY" => 3,
            "WELL_SAID" => 4,
            "SONANTIC_DEPRECATED" => 5,
            "OPENAI" => 7,
            "SONANTIC_LARGE" => 8,
            "ELEVEN_LABS" => 9,
            _ => 6,
        };
        let mut b = Vec::new();
        field_string(&mut b, 2, &self.ssml);
        field_varint(&mut b, 3, 5); // MP3
        field_varint(&mut b, 5, self.voice.trim_start_matches("VOICE").parse().unwrap_or(1));
        field_varint(&mut b, 6, provider);
        field_varint(&mut b, 7, 44_100);
        b
    }

    async fn speak(self, core: &Core) -> Option<(Track, Clip)> {
        // Spotify answers with a redirect to the audio CDN, which reqwest follows without our token.
        let audio = core
            .request(Method::POST, "/client-tts/v1/fulfill", Some("application/x-protobuf"), None, Some(self.request()))
            .await
            .map_err(|e| log::warn!("dj voice: {e}"))
            .ok()?;
        if audio.is_empty() || audio.len() > 8_000_000 {
            return None;
        }
        // Decoding here gives the real length and weeds out broken clips early.
        let ms = oxytone_audio::decode_file_bytes(audio.clone(), "mp3").ok()?.duration_ms();
        if ms < 100 {
            return None;
        }
        let text: Str = plain(&self.ssml).into();
        let image = self.image.starts_with("https://i.scdn.co/").then(|| self.image.as_str().into());
        Some((clip_track(&text, ms as u32, image), Clip { audio: Arc::new(audio), text }))
    }
}

fn failed(e: anyhow::Error) -> String {
    let e = e.to_string();
    log::warn!("dj: {e}");
    if e.starts_with("HTTP 403") || e.starts_with("Nie znaleziono") {
        tr("DJ jest niedostępny na tym koncie lub w tym kraju.").into()
    } else {
        tr("Nie udało się połączyć z DJ-em. Spróbuj ponownie.").into()
    }
}

/// Only pages of the session endpoint are followed.
fn page_path(v: &Value) -> Option<String> {
    let path = v["next_page_url"].as_str()?.strip_prefix("hm://")?;
    let tail = path.strip_prefix(SESSION)?.strip_prefix('/')?;
    if tail.is_empty() || tail.split('?').next()?.contains("..") {
        return None;
    }
    Some(format!("/{path}"))
}

fn song(v: &Value) -> Option<String> {
    let uri = v["uri"].as_str()?;
    let id = uri.strip_prefix("spotify:track:")?;
    (id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| uri.to_owned())
}

/// Loads songs and voice at the same time and puts them in order. Slots: song `i` sits at
/// `i * 3 + 2`, its intro right before and its outro right after; the welcome line is 0.
async fn assemble(core: &Arc<Core>, uris: Vec<String>, lines: Vec<(usize, Line)>, next: Option<Cursor>) -> Result<Page> {
    if uris.is_empty() {
        return Err(tr("DJ nie znalazł utworów. Spróbuj innej prośby.").into());
    }
    let count = lines.len();
    let mut tasks = tokio::task::JoinSet::new();
    for (pos, line) in lines.into_iter().take(12) {
        let core = core.clone();
        tasks.spawn(async move { (pos, tokio::time::timeout(Duration::from_secs(10), line.speak(&core)).await.ok().flatten()) });
    }
    let songs = crate::internal::tracks(core, &uris).await.map_err(failed)?;
    let mut page = Page { next, ..Default::default() };
    let mut ordered: Vec<(usize, Track)> = uris
        .iter()
        .enumerate()
        .filter_map(|(i, u)| songs.iter().find(|t| *t.uri == **u).map(|t| (i * 3 + 2, t.clone())))
        .collect();
    if ordered.is_empty() {
        return Err(tr("Nie udało się wczytać utworów DJ-a. Spróbuj ponownie.").into());
    }
    while let Some(res) = tasks.join_next().await {
        if let Ok((pos, Some((track, clip)))) = res {
            page.clips.insert(track.uri.clone(), clip);
            ordered.push((pos, track));
        }
    }
    page.missed_voice = page.clips.len() != count;
    ordered.sort_by_key(|(i, _)| *i);
    page.tracks = ordered.into_iter().map(|(_, t)| t).collect();
    log::info!("dj set: {} songs, {} clips, more: {}", page.tracks.len() - page.clips.len(), page.clips.len(), page.next.is_some());
    Ok(page)
}

async fn radio(core: &Arc<Core>, path: String, welcome: Option<Line>) -> Result<Page> {
    let page = core.get_json(&path).await.map_err(failed)?;
    let mut lines: Vec<_> = welcome.into_iter().map(|l| (0, l)).collect();
    let mut uris = Vec::new();
    for item in page["tracks"].as_array().into_iter().flatten().take(30) {
        let Some(uri) = song(item) else { continue };
        let i = uris.len() * 3;
        uris.push(uri);
        for (slot, pos) in [("intro", i + 1), ("outro", i + 3)] {
            if let Some(line) = Line::metadata(&item["metadata"], slot) {
                lines.push((pos, line));
            }
        }
    }
    let next = page_path(&page).filter(|p| *p != path).map(Cursor::Radio);
    assemble(core, uris, lines, next).await
}

/// "Let the DJ pick".
pub async fn start(core: &Arc<Core>) -> Result<Page> {
    let session = core.get_json(&format!("/{SESSION}?contextUri={DJ_URI}&reason=interactive")).await.map_err(failed)?;
    let first = page_path(&session["pages"][0]).ok_or_else(|| tr("Nie udało się połączyć z DJ-em. Spróbuj ponownie.").to_string())?;
    radio(core, first, Line::metadata(&session["metadata"], "welcome")).await
}

fn action(v: &Value, name: &str) -> Option<Value> {
    v["availableSignals"].as_array()?.iter().find(|a| a["identifier"] == name).cloned()
}

fn payload(text: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_PROMPT || text.chars().any(char::is_control) {
        return Err(tr("Wpisz prośbę, do 500 znaków.").into());
    }
    let mut b = Vec::new();
    field_string(&mut b, 1, text);
    field_varint(&mut b, 2, 2);
    // The signal's payload is a bytes field that itself holds base64 text.
    Ok(B64.encode(B64.encode(b)))
}

async fn list(core: &Core, signal: Option<(&Value, Value)>) -> Result<Value> {
    let token = core.client_token_cached().await.map_err(failed)?;
    let mut path = format!(
        "/playlist/v2/playlist/{DJ_PLAYLIST_ID}{}?format=json&product=0",
        if signal.is_some() { "/signals" } else { "" }
    );
    let market = core.country();
    if market.len() == 2 && market.bytes().all(|b| b.is_ascii_alphabetic()) {
        path.push_str(&format!("&country={market}"));
    }
    let headers = [
        ("client-token", token),
        ("spotify-list-player-enabled", "true".into()),
        ("x-accept-list-items", "audio-track, audio-episode, video-episode, audiobook".into()),
    ];
    let json = Some("application/json");
    let (method, body) = match signal {
        Some((revision, action)) => {
            (Method::POST, Some(json!({ "baseRevision": revision, "emittedSignals": [action] }).to_string().into_bytes()))
        }
        None => (Method::GET, None),
    };
    let bytes = core.request_with_headers(method, &path, json, json, body, &headers).await.map_err(failed)?;
    serde_json::from_slice(&bytes).map_err(|e| failed(e.into()))
}

fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v["contents"]["items"].as_array().into_iter().flatten()
}

fn prompt_action(v: &Value) -> Option<Value> {
    items(v).find_map(|i| action(&i["attributes"], "prompt"))
}

async fn more(core: &Core, v: &Value) -> Result<Value> {
    let a = action(&v["contents"], NEXT).ok_or_else(|| tr("DJ nie ma teraz kolejnego setu.").to_string())?;
    list(core, Some((&v["revision"], a))).await
}

/// A set for a typed request.
pub async fn request(core: &Arc<Core>, text: &str) -> Result<Page> {
    let input = payload(text)?;
    let mut v = list(core, None).await?;
    if prompt_action(&v).is_none() {
        v = more(core, &v).await?;
    }
    let mut a = prompt_action(&v).ok_or_else(|| tr("Spotify nie włączył próśb do DJ-a na tym koncie.").to_string())?;
    a["clientPayload"] = Value::String(input);
    let response = list(core, Some((&v["revision"], a))).await?;
    let ack = Line::auxiliary(&response["attributes"], 1);
    let page = if items(&response).next().is_none() { more(core, &response).await? } else { response };
    requested(core, &page, &[], ack).await
}

async fn requested(core: &Arc<Core>, page: &Value, previous: &[String], ack: Option<Line>) -> Result<Page> {
    let mut lines: Vec<_> = ack.into_iter().map(|l| (0, l)).collect();
    let (mut uris, mut ids) = (Vec::new(), Vec::new());
    for item in items(page).take(100) {
        let attrs = &item["attributes"];
        let Some(uri) = song(item) else { continue };
        let id = attrs["itemId"].as_str().unwrap_or(&uri).to_owned();
        let seen = previous.contains(&id);
        ids.push(id);
        if seen {
            continue;
        }
        let i = uris.len() * 3;
        uris.push(uri);
        for (slot, pos) in [(1, i + 1), (2, i + 3)] {
            if let Some(line) = Line::auxiliary(attrs, slot) {
                lines.push((pos, line));
            }
        }
    }
    let next = action(&page["contents"], NEXT).map(|action| Cursor::Request { revision: page["revision"].clone(), action, ids });
    assemble(core, uris, lines, next).await
}

impl Cursor {
    pub async fn load(self, core: &Arc<Core>) -> Result<Page> {
        match self {
            Cursor::Radio(path) => radio(core, path, None).await,
            Cursor::Request { revision, action, ids } => {
                let v = list(core, Some((&revision, action))).await?;
                requested(core, &v, &ids, None).await
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{field_bytes, first_varint};

    #[test]
    fn text_payload() {
        let b = B64.decode(B64.decode(payload("  jazz żółć ").unwrap()).unwrap()).unwrap();
        assert_eq!(nested(&b, 1), Some("jazz żółć".as_bytes()));
        assert_eq!(first_varint(&parse_fields(&b).unwrap(), 2), Some(2));
        assert!(payload(" ").is_err());
        assert!(payload("a\nb").is_err());
        assert!(payload(&"é".repeat(501)).is_err());
    }

    #[test]
    fn trusted_page() {
        assert!(page_path(&json!({ "next_page_url": format!("hm://{SESSION}/abc?page=1") })).is_some());
        assert!(page_path(&json!({ "next_page_url": format!("hm://{SESSION}/../x") })).is_none());
        assert!(page_path(&json!({ "next_page_url": "https://other.invalid" })).is_none());
    }

    #[test]
    fn spoken_lines() {
        assert_eq!(plain("<speak>Hey <break time=\"1s\"/>you &amp; me<mark/>.</speak>"), "Hey you & me.");
        let v = json!({ "narration.intro.ssml": "<speak>Hi</speak>", "narration.intro.voice": "VOICE12" });
        let line = Line::metadata(&v, "intro").unwrap();
        let fields = line.request();
        assert_eq!(first_varint(&parse_fields(&fields).unwrap(), 5), Some(12));
        assert!(Line::metadata(&v, "outro").is_none());
    }

    #[test]
    fn auxiliary_line() {
        let wrap = |tag, inner: &[u8]| {
            let mut b = Vec::new();
            field_bytes(&mut b, tag, inner);
            b
        };
        let mut tts = Vec::new();
        field_string(&mut tts, 2, "Late night");
        field_string(&mut tts, 4, "OPENAI");
        let data = wrap(2, &wrap(1, &wrap(2, &wrap(1, &tts))));
        let attrs = json!({ "formatAttributes": [{ "key": "auxiliary_media", "value": B64.encode(data) }] });
        assert_eq!(Line::auxiliary(&attrs, 2).unwrap().ssml, "Late night");
        assert!(Line::auxiliary(&attrs, 1).is_none());
    }
}
