//! Spotify audio download + PlayPlay decryption pipeline, on top of [`Core`].
//!
//! Same flow as Davidonchik/rustify's spclient audio path:
//! extended metadata (AUDIO_FILES) -> Client-Token -> `/playplay/v1/key/{file_id}`
//! -> storage-resolve -> CDN object -> PlayPlay stream decrypt.
//!
//! Only the audio formats served by the Spotify 1.3.8.620 protocol used by
//! the clean-room PlayPlay resources in [`crate::playplay`] are understood
//! (Ogg Vorbis 96/160/320 and FLAC 16/24).

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Result, anyhow, bail};
use protobuf::{EnumOrUnknown, Message};
use reqwest::Method;

use crate::core::Core;
use crate::playplay::{PLAYPLAY_TOKEN, PLAYPLAY_VERSION, PlayPlayEngine};
use crate::proto::extended_metadata::{
    BatchedEntityRequest, BatchedExtensionResponse, EntityRequest, ExtensionQuery,
};
use crate::proto::extension_kind::ExtensionKind;

const SPCLIENT_BASE: &str = "https://spclient.wg.spotify.com";
const PATH_EXTENDED_METADATA: &str = "/extended-metadata/v0/extended-metadata";
const PATH_STORAGE_RESOLVE_AUDIO: &str = "/storage-resolve/v2/files/audio/";
const CLIENT_TOKEN_URL: &str = "https://clienttoken.spotify.com/v1/clienttoken";

/// Desktop client identification used for clienttoken and storage-resolve.
const DESKTOP_VERSION: &str = "1.3.14.3042";
const DESKTOP_USER_AGENT: &str = "Spotify/1.3.14.3042";
const CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";

/// PlayPlay v5 wants the spec of the client the resources came from.
const PLAYPLAY_APP_VERSION: &str = "130800620";
const PLAYPLAY_USER_AGENT: &str = "Spotify/130800620 Linux/0 (PC desktop)";

/// One entry from the AUDIO_FILES extended-metadata extension.
#[derive(Debug, Clone)]
pub struct AudioFileEntry {
    /// Hex-encoded Spotify file id (the PlayPlay / storage-resolve key).
    pub file_id: String,
    /// Format enum: 0 = Ogg 96, 1 = Ogg 160, 2 = Ogg 320, 16 = FLAC, 22 = FLAC 24-bit.
    pub format: u32,
    /// Expected encrypted object size in bytes (informational).
    #[allow(dead_code)]
    pub size_hint: u64,
}

/// HTTP error carrying the status code so callers can tell 401/403/429 apart.
#[derive(Debug)]
pub struct HttpStatusError {
    pub status: u16,
    pub body: String,
}

impl std::fmt::Display for HttpStatusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HTTP {}: {}", self.status, self.body)
    }
}

impl std::error::Error for HttpStatusError {}

fn http_error(status: u16, body: impl Into<String>) -> anyhow::Error {
    HttpStatusError {
        status,
        body: body.into(),
    }
    .into()
}

pub(crate) fn error_status(e: &anyhow::Error) -> Option<u16> {
    e.downcast_ref::<HttpStatusError>().map(|e| e.status)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum AudioQuality {
    #[default]
    Auto = 0,
    Lossless = 1,
    High = 2,
    Normal = 3,
    Low = 4,
}

impl AudioQuality {
    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Lossless,
            2 => Self::High,
            3 => Self::Normal,
            4 => Self::Low,
            _ => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatyczna",
            Self::Lossless => "Bezstratna (FLAC)",
            Self::High => "Wysoka (320 kbps)",
            Self::Normal => "Normalna (160 kbps)",
            Self::Low => "Niska (96 kbps)",
        }
    }

    pub fn rank(self, format: u32) -> Option<u8> {
        match self {
            Self::Auto => match format {
                22 => Some(0),
                16 => Some(1),
                2 => Some(2),
                1 => Some(3),
                0 => Some(4),
                _ => None,
            },
            Self::Lossless => match format {
                22 => Some(0),
                16 => Some(1),
                2 => Some(2),
                1 => Some(3),
                0 => Some(4),
                _ => None,
            },
            Self::High => match format {
                2 => Some(0),
                1 => Some(1),
                0 => Some(2),
                _ => None,
            },
            Self::Normal => match format {
                1 => Some(0),
                0 => Some(1),
                _ => None,
            },
            Self::Low => (format == 0).then_some(0),
        }
    }
}

static AUDIO_QUALITY: AtomicU8 = AtomicU8::new(AudioQuality::Auto as u8);

pub fn audio_quality() -> AudioQuality {
    AudioQuality::from_u8(AUDIO_QUALITY.load(Ordering::Relaxed))
}

pub fn set_audio_quality(quality: AudioQuality) {
    if AUDIO_QUALITY.swap(quality as u8, Ordering::Relaxed) != quality as u8 {
        clear_format_hint();
    }
}

// Process-wide caches mirror the upstream implementation: one Client-Token at
// a time, a learned preferred format (free accounts reject 320/FLAC with 403),
// a rate-limit cooldown and a single PlayPlay VM (each one allocates a large
// clean-room memory image).
fn shared_client_token() -> &'static Mutex<Option<(String, Instant)>> {
    static CACHE: OnceLock<Mutex<Option<(String, Instant)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn shared_format_hint() -> &'static Mutex<Option<(u32, Instant)>> {
    static CACHE: OnceLock<Mutex<Option<(u32, Instant)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn shared_license_cooldown() -> &'static Mutex<Option<Instant>> {
    static CACHE: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn shared_playplay() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn clear_format_hint() {
    if let Ok(mut guard) = shared_format_hint().lock() {
        *guard = None;
    }
}

fn invalidate_client_token() {
    if let Ok(mut guard) = shared_client_token().lock() {
        *guard = None;
    }
}

fn license_cooldown_remaining() -> Option<Duration> {
    let guard = shared_license_cooldown().lock().ok()?;
    let until = (*guard)?;
    let now = Instant::now();
    (until > now).then(|| until - now)
}

fn license_rate_limited() -> anyhow::Error {
    if let Ok(mut guard) = shared_license_cooldown().lock() {
        *guard = Some(Instant::now() + Duration::from_secs(60));
    }
    http_error(
        429,
        "PlayPlay license endpoint rate-limited this session; try again in a minute",
    )
}

/// Stable 40-hex device id used by the Client-Token request, persisted in the
/// same cache directory as the rest of Oxytone's local data.
fn stable_device_id() -> String {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let dir = crate::platform::data_dir();
        let path = dir.join("device_id");
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let id = raw.trim().to_ascii_lowercase();
            if id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return id;
            }
        }
        let mut bytes = [0u8; 20];
        rand::Rng::fill(&mut rand::rng(), &mut bytes[..]);
        let id: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, &id);
        id
    })
    .clone()
}

// ------------------------------------------------------------------ protobuf wire helpers

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let b = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

pub(crate) fn field_varint(out: &mut Vec<u8>, field: u32, value: u64) {
    write_varint(out, ((field as u64) << 3) | 0);
    write_varint(out, value);
}

pub(crate) fn field_bytes(out: &mut Vec<u8>, field: u32, bytes: &[u8]) {
    write_varint(out, ((field as u64) << 3) | 2);
    write_varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

pub(crate) fn field_string(out: &mut Vec<u8>, field: u32, value: &str) {
    field_bytes(out, field, value.as_bytes());
}

#[derive(Clone, Copy)]
pub(crate) struct Field<'a> {
    num: u32,
    wire: u8,
    varint: u64,
    bytes: &'a [u8],
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u64> {
    let mut value = 0u64;
    let mut shift = 0u32;
    loop {
        let b = *buf.get(*pos).ok_or_else(|| anyhow!("protobuf: eof"))?;
        *pos += 1;
        value |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Ok(value);
        }
        shift += 7;
        if shift > 63 {
            bail!("protobuf: varint overflow");
        }
    }
}

pub(crate) fn parse_fields(buf: &[u8]) -> Result<Vec<Field<'_>>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < buf.len() {
        let key = read_varint(buf, &mut pos)?;
        let num = (key >> 3) as u32;
        let wire = (key & 7) as u8;
        let mut varint = 0u64;
        let mut bytes = &buf[0..0];
        match wire {
            0 => varint = read_varint(buf, &mut pos)?,
            1 => {
                if pos + 8 > buf.len() {
                    bail!("protobuf: fixed64");
                }
                bytes = &buf[pos..pos + 8];
                pos += 8;
            }
            2 => {
                let len = read_varint(buf, &mut pos)? as usize;
                if len > buf.len() - pos {
                    bail!("protobuf: len");
                }
                bytes = &buf[pos..pos + len];
                pos += len;
            }
            5 => {
                if pos + 4 > buf.len() {
                    bail!("protobuf: fixed32");
                }
                bytes = &buf[pos..pos + 4];
                pos += 4;
            }
            _ => bail!("protobuf: unsupported wire type"),
        }
        out.push(Field {
            num,
            wire,
            varint,
            bytes,
        });
    }
    Ok(out)
}

pub(crate) fn first_bytes<'a>(fields: &[Field<'a>], num: u32) -> Option<&'a [u8]> {
    fields
        .iter()
        .find(|f| f.num == num && f.wire == 2)
        .map(|f| f.bytes)
}

pub(crate) fn first_varint(fields: &[Field<'_>], num: u32) -> Option<u64> {
    fields
        .iter()
        .find(|f| f.num == num && f.wire == 0)
        .map(|f| f.varint)
}

/// Reads a response body, turning non-2xx statuses into [`HttpStatusError`].
async fn checked_bytes(resp: reqwest::Response) -> Result<Vec<u8>> {
    let status = resp.status().as_u16();
    let url = resp.url().clone();
    let bytes = resp.bytes().await?;
    if !(200..=299).contains(&status) {
        let body: String = String::from_utf8_lossy(&bytes).chars().take(300).collect();
        log::debug!("HTTP {status} from {url}: {body}");
        return Err(http_error(status, body));
    }
    Ok(bytes.to_vec())
}

// ------------------------------------------------------------------ Core audio methods

impl Core {
    /// Fetch one extended-metadata extension and return its raw payload.
    async fn extended_extension(&self, track_uri: &str, kind: ExtensionKind) -> Result<Vec<u8>> {
        let req = BatchedEntityRequest {
            entity_request: vec![EntityRequest {
                entity_uri: track_uri.to_string(),
                query: vec![ExtensionQuery {
                    extension_kind: EnumOrUnknown::new(kind),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        let bytes = self
            .post_protobuf(PATH_EXTENDED_METADATA, req.write_to_bytes()?)
            .await?;
        let res = BatchedExtensionResponse::parse_from_bytes(&bytes)?;
        for arr in res.extended_metadata {
            for d in arr.extension_data {
                if let Some(any) = d.extension_data.into_option() {
                    return Ok(any.value);
                }
            }
        }
        Err(http_error(200, "xmeta: no extension payload"))
    }

    async fn audio_files_for_track(&self, track_uri: &str) -> Result<Vec<AudioFileEntry>> {
        let value = self
            .extended_extension(track_uri, ExtensionKind::AUDIO_FILES)
            .await?;
        let mut out = Vec::new();
        parse_audio_files(&value, &mut out)?;
        if out.is_empty() {
            return Err(http_error(200, "xmeta: no audio files found"));
        }
        Ok(out)
    }

    /// Alternative track versions (e.g. a re-release or clean version when
    /// the requested one is withdrawn or refuses every audio format).
    async fn alternative_tracks(&self, track_uri: &str) -> Result<Vec<String>> {
        let value = self
            .extended_extension(track_uri, ExtensionKind::TRACK_V4)
            .await?;
        parse_alternatives(&value)
    }

    /// Request a spclient Client-Token from clienttoken.spotify.com.
    pub async fn fetch_client_token(&self) -> Result<String> {
        let device_id = stable_device_id();

        let mut win = Vec::new();
        field_varint(&mut win, 1, 10);
        field_varint(&mut win, 3, 22631);
        field_varint(&mut win, 4, 2);
        field_varint(&mut win, 6, 9);
        field_varint(&mut win, 7, 34404);
        field_varint(&mut win, 8, 34404);
        field_varint(&mut win, 10, 1);

        let mut inner = Vec::new();
        field_bytes(&mut inner, 4, &win);
        let mut conn = Vec::new();
        field_bytes(&mut conn, 1, &inner);
        field_string(&mut conn, 2, &device_id);

        let mut client_data = Vec::new();
        field_string(&mut client_data, 1, DESKTOP_VERSION);
        field_string(&mut client_data, 2, CLIENT_ID);
        field_bytes(&mut client_data, 3, &conn);

        let mut req = Vec::new();
        field_varint(&mut req, 1, 1);
        field_bytes(&mut req, 2, &client_data);

        let token = self.token().await?;
        let resp = self
            .http()
            .post(CLIENT_TOKEN_URL)
            .bearer_auth(&token)
            .header("Content-Type", "application/x-protobuf")
            .header("Accept", "application/x-protobuf")
            .header("User-Agent", DESKTOP_USER_AGENT)
            .body(req)
            .send()
            .await?;
        let resp = checked_bytes(resp).await?;
        let outer = parse_fields(&resp)?;
        let granted = first_bytes(&outer, 2)
            .ok_or_else(|| http_error(200, "clienttoken: no granted field"))?;
        let fields = parse_fields(granted)?;
        let token = first_bytes(&fields, 1)
            .ok_or_else(|| http_error(200, "clienttoken: no token field"))?;
        let token = String::from_utf8(token.to_vec())
            .map_err(|_| http_error(200, "clienttoken: token not utf8"))?;
        if token.is_empty() {
            return Err(http_error(200, "clienttoken: empty token"));
        }
        Ok(token)
    }

    /// Cached Client-Token lookup (valid for hours; refreshed on 401).
    pub(crate) async fn client_token_cached(&self) -> Result<String> {
        if let Ok(guard) = shared_client_token().lock() {
            if let Some((token, at)) = guard.as_ref() {
                if at.elapsed() < Duration::from_secs(6 * 3600) {
                    return Ok(token.clone());
                }
            }
        }
        let token = self.fetch_client_token().await?;
        if let Ok(mut guard) = shared_client_token().lock() {
            *guard = Some((token.clone(), Instant::now()));
        }
        Ok(token)
    }

    /// POST /playplay/v1/key/{file_id} -> 24-byte PlayPlay license response.
    pub async fn playplay_license(
        &self,
        file_id_hex: &str,
        client_token: &str,
    ) -> Result<Vec<u8>> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut body = Vec::new();
        field_varint(&mut body, 1, PLAYPLAY_VERSION as u64);
        field_bytes(&mut body, 2, &PLAYPLAY_TOKEN);
        field_varint(&mut body, 4, 1); // INTERACTIVE (accepted for free accounts)
        field_varint(&mut body, 5, 1); // AUDIO_TRACK
        field_varint(&mut body, 6, now);
        let url = format!("{SPCLIENT_BASE}/playplay/v1/key/{file_id_hex}");
        let token = self.token().await?;
        let resp = self
            .http()
            .request(Method::POST, &url)
            .bearer_auth(&token)
            .header("Client-Token", client_token)
            .header("App-Platform", "Linux")
            .header("Spotify-App-Version", PLAYPLAY_APP_VERSION)
            .header("User-Agent", PLAYPLAY_USER_AGENT)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("Origin", SPCLIENT_BASE)
            .body(body)
            .send()
            .await?;
        let raw = checked_bytes(resp).await?;
        if raw.len() != 24 {
            return Err(http_error(
                200,
                format!("playplay: expected 24 bytes, got {}", raw.len()),
            ));
        }
        Ok(raw)
    }

    /// Resolve an encrypted audio object's CDN URLs for a concrete format.
    pub async fn storage_resolve_audio_format(
        &self,
        format: u32,
        file_id_hex: &str,
    ) -> Result<serde_json::Value> {
        let url = format!(
            "{SPCLIENT_BASE}{PATH_STORAGE_RESOLVE_AUDIO}interactive/{format}/{file_id_hex}?version=10000000&product=9&platform=39&alt=json"
        );
        let token = self.token().await?;
        let resp = self
            .http()
            .get(&url)
            .bearer_auth(&token)
            .header("Accept", "application/json")
            .header("App-Platform", "Win32")
            .header("Spotify-App-Version", DESKTOP_VERSION)
            .header("User-Agent", DESKTOP_USER_AGENT)
            .send()
            .await?;
        let bytes = checked_bytes(resp).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Resolve and download an encrypted audio object from the CDN.
    pub async fn download_audio_interactive(
        &self,
        format: u32,
        file_id_hex: &str,
    ) -> Result<Vec<u8>> {
        let js = self.storage_resolve_audio_format(format, file_id_hex).await?;
        let urls = js
            .get("cdnurl")
            .and_then(|v| v.as_array())
            .ok_or_else(|| http_error(200, "storage-resolve response has no cdnurl array"))?;
        let mut last = None;
        for url in urls.iter().filter_map(|u| u.as_str()) {
            let resp = self
                .http()
                .get(url)
                .header("User-Agent", DESKTOP_USER_AGENT)
                .header("Range", "bytes=0-")
                .send()
                .await;
            match resp {
                Ok(resp) => match checked_bytes(resp).await {
                    Ok(data) => return Ok(data),
                    Err(e) => last = Some(e),
                },
                Err(e) => last = Some(e.into()),
            }
        }
        Err(last.unwrap_or_else(|| http_error(404, "no CDN URL worked")))
    }

    /// Full audio pipeline for one track: extended metadata -> Client-Token ->
    /// PlayPlay license (best format -> 96 kbps fallback) -> CDN -> decrypt.
    /// Withdrawn or replaced releases that refuse every format fall back to
    /// Spotify's alternative track versions from extended metadata.
    pub async fn fetch_decrypted_ogg(&self, track_uri: &str) -> Result<(u32, Vec<u8>)> {
        let refused = match self.fetch_release(track_uri).await {
            Err(e) if error_status(&e) == Some(403) => e,
            result => return result,
        };
        for uri in self.alternative_tracks(track_uri).await.unwrap_or_default() {
            match self.fetch_release(&uri).await {
                Ok(audio) => return Ok(audio),
                Err(e) if error_status(&e) == Some(429) => return Err(e),
                Err(_) => {}
            }
        }
        Err(refused)
    }

    async fn fetch_release(&self, track_uri: &str) -> Result<(u32, Vec<u8>)> {
        if let Some(remaining) = license_cooldown_remaining() {
            return Err(http_error(
                429,
                format!(
                    "PlayPlay license rate-limited; retry in {}s",
                    remaining.as_secs().max(1)
                ),
            ));
        }
        crate::playplay::preload();
        let files = self.audio_files_for_track(track_uri).await?;
        let quality = audio_quality();
        let mut candidates: Vec<&AudioFileEntry> = files
            .iter()
            .filter(|f| quality.rank(f.format).is_some())
            .collect();
        candidates.sort_by_key(|f| quality.rank(f.format).unwrap_or(99));
        if candidates.is_empty() {
            return Err(http_error(
                200,
                "no supported audio format for the selected streaming quality",
            ));
        }

        // Free accounts only license 160/96. Remember the last playable format
        // and overlap its license call with the CDN download.
        let preferred = shared_format_hint()
            .lock()
            .ok()
            .and_then(|g| *g)
            .filter(|(_, at)| at.elapsed() < Duration::from_secs(6 * 3600))
            .map(|(f, _)| f);
        if let Some(pref) = preferred {
            if let Some(pos) = candidates.iter().position(|c| c.format == pref) {
                let c = candidates.remove(pos);
                candidates.insert(0, c);
            }
        }

        let mut retried_client_token = false;
        let mut retried_auth = false;
        let (chosen, license, predownloaded) = loop {
            let mut order: Vec<&AudioFileEntry> = candidates.clone();
            let mut picked = None;
            let mut last_err: Option<anyhow::Error> = None;
            let mut all_forbidden = true;
            let mut retry_token = false;
            while !order.is_empty() {
                let candidate = order[0];
                let fast = preferred == Some(candidate.format);
                let client_token = self.client_token_cached().await?;
                let (license_res, predownload) = if fast {
                    let (license_res, download_res) = tokio::join!(
                        self.playplay_license(&candidate.file_id, &client_token),
                        self.download_audio_interactive(candidate.format, &candidate.file_id)
                    );
                    (license_res, Some(download_res))
                } else {
                    (
                        self.playplay_license(&candidate.file_id, &client_token).await,
                        None,
                    )
                };
                match license_res {
                    Ok(license) => {
                        let predownloaded = match predownload {
                            Some(Ok(bytes)) => Some(bytes),
                            Some(Err(e)) => {
                                clear_format_hint();
                                all_forbidden = false;
                                last_err = Some(e);
                                order.remove(0);
                                continue;
                            }
                            None => None,
                        };
                        picked = Some((candidate, license, predownloaded));
                        break;
                    }
                    Err(e) => {
                        let status = error_status(&e).unwrap_or(0);
                        if status == 429 {
                            return Err(license_rate_limited());
                        }
                        if status == 403 {
                            clear_format_hint();
                            last_err = Some(e);
                            order.remove(0);
                            continue;
                        }
                        if status == 401 {
                            invalidate_client_token();
                            if !retried_client_token {
                                retried_client_token = true;
                                retry_token = true;
                                last_err = Some(e);
                                break;
                            }
                        }
                        all_forbidden = false;
                        last_err = Some(e);
                        order.remove(0);
                        break;
                    }
                }
            }
            if let Some(selected) = picked {
                break selected;
            }
            if retry_token {
                continue;
            }
            // A token invalidated by another Spotify process can fail as 403
            // on every format; refresh once and retry all before giving up.
            if all_forbidden && !retried_auth {
                self.force_refresh().await;
                if self.token().await.is_ok() {
                    retried_auth = true;
                    continue;
                }
            }
            return Err(last_err.unwrap_or_else(|| http_error(200, "no playable audio format")));
        };

        let mut enc = match predownloaded {
            Some(bytes) => bytes,
            None => {
                self.download_audio_interactive(chosen.format, &chosen.file_id)
                    .await?
            }
        };
        {
            let _playplay = shared_playplay()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut engine = PlayPlayEngine::new().map_err(|e| anyhow!("playplay: {e}"))?;
            let key = engine.derive(&license).map_err(|e| anyhow!("playplay: {e}"))?;
            engine
                .init_cipher(&key)
                .map_err(|e| anyhow!("playplay: {e}"))?;
            engine
                .decrypt(0, &mut enc)
                .map_err(|e| anyhow!("playplay: {e}"))?;
        }
        if let Ok(mut guard) = shared_format_hint().lock() {
            *guard = Some((chosen.format, Instant::now()));
        }
        Ok((chosen.format, enc))
    }
}

fn parse_alternatives(track: &[u8]) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for field in parse_fields(track)? {
        if field.num != 13 || field.wire != 2 {
            continue;
        }
        if let Some(uri) = first_bytes(&parse_fields(field.bytes)?, 1)
            .and_then(|gid| track_uri_from_gid(gid))
        {
            out.push(uri);
        }
    }
    Ok(out)
}

/// Spotify track GIDs are a 16-byte big-endian integer in base62.
fn track_uri_from_gid(gid: &[u8]) -> Option<String> {
    const DIGITS: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut n = u128::from_be_bytes(gid.try_into().ok()?);
    let mut id = [0u8; 22];
    for c in id.iter_mut().rev() {
        *c = DIGITS[(n % 62) as usize];
        n /= 62;
    }
    Some(format!("spotify:track:{}", std::str::from_utf8(&id).ok()?))
}

fn parse_audio_files(value: &[u8], out: &mut Vec<AudioFileEntry>) -> Result<()> {
    for field in parse_fields(value)? {
        if field.num != 1 || field.wire != 2 {
            continue;
        }
        let entry_fields = parse_fields(field.bytes)?;
        let Some(audio_file) = first_bytes(&entry_fields, 1) else {
            continue;
        };
        let af = parse_fields(audio_file)?;
        let Some(file_id_bytes) = first_bytes(&af, 1) else {
            continue;
        };
        let file_id: String = file_id_bytes.iter().map(|b| format!("{b:02x}")).collect();
        let format = first_varint(&af, 2).unwrap_or(0) as u32;
        let size_hint = first_varint(&entry_fields, 4).unwrap_or(0);
        out.push(AudioFileEntry {
            file_id,
            format,
            size_hint,
        });
    }
    Ok(())
}

/// Headless helper for `oxytone --decrypt <track-uri> [output]`.
/// Signs in with the refresh token saved by the desktop app (`settings.json`
/// in the cache directory), fetches the track through the PlayPlay pipeline
/// and writes the decrypted audio to disk.
pub async fn decrypt_track_to_file(uri: &str, output: Option<std::path::PathBuf>) -> Result<std::path::PathBuf> {
    let dir = crate::platform::data_dir();
    let settings_path = dir.join("settings.json");
    let settings: serde_json::Value = std::fs::read(&settings_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let refresh_token = settings
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("no saved Spotify login in {}", settings_path.display()))?;
    let known_username = settings
        .get("username")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let path = settings_path.clone();
    let on_refresh: crate::core::RefreshCallback = std::sync::Arc::new(move |token: &str| {
        let mut v: serde_json::Value = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_else(|| serde_json::json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert(
                "refresh_token".to_string(),
                serde_json::Value::String(token.to_string()),
            );
        }
        if let Ok(b) = serde_json::to_vec_pretty(&v) {
            let _ = std::fs::write(&path, b);
        }
    });

    let core = Core::connect(refresh_token, known_username, Some(on_refresh)).await?;
    eprintln!("decrypting {uri} ...");
    let (format, bytes) = core.fetch_decrypted_ogg(uri).await?;
    let ext = if bytes.starts_with(b"fLaC") { "flac" } else { "ogg" };
    let id = uri.rsplit(':').next().unwrap_or("track");
    let output = output.unwrap_or_else(|| std::path::PathBuf::from(format!("{id}.{ext}")));
    std::fs::write(&output, &bytes)?;
    eprintln!(
        "saved {} ({} bytes, format {format} {})",
        output.display(),
        bytes.len(),
        ext
    );
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_ranking_prefers_lossless_then_ogg() {
        let q = AudioQuality::Auto;
        assert_eq!(q.rank(22), Some(0));
        assert_eq!(q.rank(16), Some(1));
        assert_eq!(q.rank(2), Some(2));
        assert_eq!(q.rank(1), Some(3));
        assert_eq!(q.rank(0), Some(4));
        assert_eq!(q.rank(99), None);
    }

    #[test]
    fn protobuf_fields_roundtrip() {
        let mut buf = Vec::new();
        field_varint(&mut buf, 1, 5);
        field_bytes(&mut buf, 2, &[1, 2, 3, 4]);
        field_string(&mut buf, 6, "hi");
        let fields = parse_fields(&buf).unwrap();
        assert_eq!(first_varint(&fields, 1), Some(5));
        assert_eq!(first_bytes(&fields, 2), Some(&[1u8, 2, 3, 4][..]));
        assert_eq!(first_bytes(&fields, 6), Some(&b"hi"[..]));
    }

    #[test]
    fn parses_audio_files_extension_value() {
        // One audio file entry: field 1 -> { field 1 -> { field 1: file id, field 2: format }, field 4: size }
        let mut af = Vec::new();
        field_bytes(&mut af, 1, &[0xaa, 0xbb, 0xcc]);
        field_varint(&mut af, 2, 2);
        let mut entry = Vec::new();
        field_bytes(&mut entry, 1, &af);
        field_varint(&mut entry, 4, 1234);
        let mut value = Vec::new();
        field_bytes(&mut value, 1, &entry);

        let mut out = Vec::new();
        parse_audio_files(&value, &mut out).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].file_id, "aabbcc");
        assert_eq!(out[0].format, 2);
        assert_eq!(out[0].size_hint, 1234);
    }

    #[test]
    fn parses_alternative_track_gids() {
        let gid = [
            0x8a, 0x37, 0x51, 0x7b, 0xa6, 0x9f, 0x47, 0xc3, 0xae, 0xee, 0xe1, 0x64, 0xee, 0xce,
            0xe9, 0x33,
        ];
        let mut item = Vec::new();
        field_bytes(&mut item, 1, &gid);
        let mut track = Vec::new();
        field_bytes(&mut track, 13, &item);
        let uris = parse_alternatives(&track).unwrap();
        assert_eq!(uris, vec!["spotify:track:4cOdK2wGLETKBW3PvgPWqT".to_string()]);
    }
}
