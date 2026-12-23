//! Same-account receiver, independent of the audio source and decoder.
use crate::{core::Core, proto::connect_wire::*};
use anyhow::{Result, anyhow, bail};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures::{SinkExt, StreamExt};
use protobuf::{Message as _, MessageField};
use serde_json::{Value, json};
use std::{
    io::Read,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::{Instant, timeout},
};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};

const BASE: &str = "https://spclient.wg.spotify.com/connect-state/v1";
const LIMIT: usize = 2 * 1024 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(8);
const VERSION: &str = "1.3.14.3042";

pub(crate) fn clock() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Snapshot {
    pub uri: String,
    pub label: String,
    pub position: u32,
    pub duration: u32,
    pub volume: u16,
    pub playing: bool,
    pub loaded: bool,
    pub loading: bool,
    pub shuffle: bool,
    pub repeat: crate::model::Repeat,
    pub occurrence: u64,
    pub context: String,
    pub context_index: usize,
    pub upcoming: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Control {
    Pause(bool),
    Next,
    Previous,
    Seek(u32),
    Volume(u16),
    Shuffle(bool),
    Repeat(crate::model::Repeat, bool),
    Select {
        uri: String,
        position: u32,
        paused: bool,
        context: Option<String>,
    },
    Yield,
}

pub(crate) fn track_uri(uri: &str) -> bool {
    uri.strip_prefix("spotify:track:")
        .is_some_and(valid_id)
}

fn valid_id(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn valid_context(uri: &str) -> bool {
    uri == "spotify:collection:tracks" || uri.rsplit_once(':').is_some_and(|(kind, id)| {
        matches!(kind, "spotify:playlist" | "spotify:album" | "spotify:artist" | "spotify:track") && valid_id(id)
    })
}

pub(crate) fn context_uri(route: &crate::model::Route) -> Option<crate::model::Str> {
    use crate::model::Route;
    let (kind, id) = match route {
        Route::Playlist(id) => ("playlist", id),
        Route::Album(id) => ("album", id),
        Route::Artist(id) => ("artist", id),
        Route::Liked => return Some("spotify:collection:tracks".into()),
        _ => return None,
    };
    valid_id(id).then(|| format!("spotify:{kind}:{id}").into())
}

fn payload(v: &Value) -> Option<Vec<u8>> {
    let text = v.as_str()?;
    if text.len() > LIMIT * 2 {
        return None;
    }
    let bytes = STANDARD.decode(text).ok()?;
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return (bytes.len() <= LIMIT).then_some(bytes);
    }
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes.as_slice())
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut out)
        .ok()?;
    (out.len() <= LIMIT).then_some(out)
}

fn control(v: &Value, now: u64) -> Option<Control> {
    use crate::model::Repeat;
    let ms = |n: u64| n.min(u32::MAX as u64) as u32;
    Some(match v["endpoint"].as_str()? {
        "pause" => Control::Pause(true),
        "resume" => Control::Pause(false),
        "skip_next" | "skip_to_next_track"
            if v["track"]["uri"].as_str().is_none_or(str::is_empty) =>
        {
            Control::Next
        }
        "skip_prev" | "skip_to_prev_track" => Control::Previous,
        "seek_to" => Control::Seek(ms(v["value"]
            .as_u64()
            .or_else(|| v["position"].as_u64())?)),
        "set_shuffling_context" => Control::Shuffle(v["value"].as_bool()?),
        "set_repeating_track" => Control::Repeat(Repeat::One, v["value"].as_bool()?),
        "set_repeating_context" => Control::Repeat(Repeat::All, v["value"].as_bool()?),
        "play" => {
            let opts = &v["options"];
            let uri = opts["skip_to"]["track_uri"]
                .as_str()
                .or_else(|| v["context"]["uri"].as_str())?;
            if !track_uri(uri) {
                return None;
            }
            Control::Select {
                uri: uri.into(),
                position: ms(opts["seek_to"].as_u64().unwrap_or(0)),
                paused: opts["initially_paused"].as_bool().unwrap_or(false),
                context: v["context"]["uri"].as_str().filter(|uri| valid_context(uri)).map(str::to_owned),
            }
        }
        "transfer" => {
            let data = TransferState::parse_from_bytes(&payload(&v["data"])?).ok()?;
            let p = data.playback.as_ref()?;
            let track = p.current_track.as_ref()?;
            let uri = if track.uri.is_empty() {
                format!("spotify:track:{}", crate::core::gid_to_b62(&track.gid)?)
            } else {
                track.uri.clone()
            };
            if !track_uri(&uri) {
                return None;
            }
            let paused = match v["options"]["restore_paused"].as_str() {
                Some("pause") => true,
                Some("resume") => false,
                _ => p.is_paused,
            };
            let elapsed = now.saturating_sub(p.timestamp.max(0) as u64);
            let advance = if !p.is_paused
                && elapsed < 300_000
                && v["options"]["restore_position"] != "last_known"
            {
                elapsed
            } else {
                0
            };
            Control::Select {
                uri,
                position: ms(p.position_as_of_timestamp.max(0) as u64 + advance),
                paused,
                context: data.current_session.as_ref().map(|s| s.context.uri.clone()).filter(|s| valid_context(s)),
            }
        }
        _ => return None,
    })
}

fn random_id() -> String {
    crate::core::hex(&rand::random::<[u8; 16]>())
}

fn initial(id: &str) -> PutStateRequest {
    PutStateRequest {
        member_type: MemberType::CONNECT_STATE.into(),
        put_state_reason: PutStateReason::NEW_CONNECTION.into(),
        device: MessageField::some(Device {
            device_info: MessageField::some(DeviceInfo {
                device_id: id.into(),
                name: "Oxytone".into(),
                device_type: DeviceType::COMPUTER.into(),
                device_software_version: VERSION.into(),
                spirc_version: "3.2.6".into(),
                client_id: crate::core::CLIENT_ID.into(),
                can_play: true,
                is_private_session: true,
                capabilities: MessageField::some(Capabilities {
                    can_be_player: true,
                    is_controllable: true,
                    is_observable: true,
                    volume_steps: 100,
                    command_acks: true,
                    needs_full_player_state: true,
                    supports_command_request: true,
                    supports_transfer_command: true,
                    supports_gzip_pushes: true,
                    supports_ping_request: true,
                    supported_types: vec!["audio/track".into()],
                    ..Default::default()
                }),
                ..Default::default()
            }),
            player_state: MessageField::some(RemoteState::new()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn publish(r: &mut PutStateRequest, s: &Snapshot, active: bool) {
    r.client_side_timestamp = clock();
    r.message_id = r.message_id.wrapping_add(1);
    r.is_active = active && track_uri(&s.uri);
    let device = r.device.mut_or_insert_default();
    device.device_info.mut_or_insert_default().volume = s.volume.into();
    if !r.is_active {
        device.player_state = MessageField::some(RemoteState::new());
        device.transfer_data.clear();
        return;
    }
    let p = device.player_state.mut_or_insert_default();
    if p.track.uri != s.uri || p.logical_playback_identifier != s.occurrence.to_string() {
        p.playback_id = random_id();
        p.logical_playback_identifier = s.occurrence.to_string();
        p.session_id = random_id();
        r.started_playing_at = r.client_side_timestamp;
    }
    p.timestamp = r.client_side_timestamp as i64;
    p.context_uri = if valid_context(&s.context) { s.context.clone() } else { s.uri.clone() };
    p.context_url = format!("context://{}", p.context_uri);
    p.index = MessageField::some(ContextIndex { track: s.context_index.min(u32::MAX as usize) as u32, ..Default::default() });
    p.track = MessageField::some(ProvidedTrack {
        uri: s.uri.clone(),
        provider: "context".into(),
        metadata: [("title".into(), s.label.clone())].into(),
        ..Default::default()
    });
    p.duration = s.duration.into();
    p.position_as_of_timestamp = s.position.into();
    p.position = p.position_as_of_timestamp;
    p.is_playing = true;
    p.is_paused = !s.playing;
    p.is_buffering = s.loading;
    p.playback_speed = 1.0;
    p.options = MessageField::some(ContextPlayerOptions {
        shuffling_context: s.shuffle,
        repeating_track: s.repeat == crate::model::Repeat::One,
        repeating_context: s.repeat == crate::model::Repeat::All,
        ..Default::default()
    });
    let upcoming: Vec<_> = s.upcoming.iter().filter(|uri| track_uri(uri)).take(20).collect();
    if !p.next_tracks.iter().map(|t| &t.uri).eq(upcoming.iter().copied()) {
        p.queue_revision = random_id();
        p.next_tracks = upcoming.iter().map(|uri| ProvidedTrack {
            uri: (*uri).clone(), provider: "context".into(), ..Default::default()
        }).collect();
    }
    let current = ContextTrack { uri: s.uri.clone(), ..Default::default() };
    let page = ContextPage {
        tracks: std::iter::once(current.clone()).chain(upcoming.into_iter().map(|uri| ContextTrack { uri: uri.clone(), ..Default::default() })).collect(),
        ..Default::default()
    };
    device.transfer_data = TransferState {
        options: p.options.clone(),
        playback: MessageField::some(Playback {
            timestamp: p.timestamp,
            position_as_of_timestamp: s.position.min(i32::MAX as u32) as i32,
            playback_speed: 1.0,
            is_paused: p.is_paused,
            current_track: MessageField::some(current),
            ..Default::default()
        }),
        current_session: MessageField::some(Session {
            context: MessageField::some(PlaybackContext {
                uri: p.context_uri.clone(),
                pages: vec![page],
                ..Default::default()
            }),
            original_session_id: p.session_id.clone(),
            ..Default::default()
        }),
        logical_playback_identifier: p.logical_playback_identifier.clone(),
        ..Default::default()
    }
    .write_to_bytes()
    .unwrap_or_default();
}

pub(crate) type Incoming = (Control, oneshot::Sender<bool>);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Status {
    #[default]
    Off,
    Connecting,
    Registered,
}

pub(crate) struct Receiver {
    pub snapshot: watch::Sender<Snapshot>,
    pub ready: watch::Receiver<bool>,
    stop: Option<oneshot::Sender<()>>,
}

impl Drop for Receiver {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

impl Receiver {
    pub fn start(core: Arc<Core>, commands: mpsc::Sender<Incoming>) -> Self {
        let id = random_id();
        let worker_id = id;
        let (snapshot, state) = watch::channel(Snapshot::default());
        let (status, ready) = watch::channel(false);
        let (stop, mut shutdown) = oneshot::channel();
        tokio::spawn(async move {
            let Ok(http) = reqwest::Client::builder()
                .timeout(IO_TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .user_agent(format!("Spotify/{VERSION}"))
                .build()
            else {
                return;
            };
            let mut delay = 2;
            loop {
                let ended = session(
                    &core,
                    &http,
                    &worker_id,
                    &state,
                    &status,
                    &commands,
                    &mut shutdown,
                )
                .await;
                status.send_replace(false);
                match ended {
                    Ok(()) => break,
                    Err(_) => log::debug!("Spotify Connect receiver disconnected"),
                }
                tokio::select! { _ = &mut shutdown => break, _ = tokio::time::sleep(Duration::from_secs(delay)) => {} }
                delay = (delay * 2).min(120);
            }
        });
        Self {
            snapshot,
            ready,
            stop: Some(stop),
        }
    }
}

async fn session(
    core: &Core,
    http: &reqwest::Client,
    id: &str,
    state: &watch::Receiver<Snapshot>,
    status: &watch::Sender<bool>,
    commands: &mpsc::Sender<Incoming>,
    shutdown: &mut oneshot::Receiver<()>,
) -> Result<()> {
    let open = async {
        let token = core.token().await?;
        let mut url = reqwest::Url::parse("wss://dealer.g2.spotify.com/")?;
        url.query_pairs_mut().append_pair("access_token", &token);
        let mut req = url.as_str().into_client_request()?;
        req.headers_mut().insert("app-platform", "Win32".parse()?);
        req.headers_mut()
            .insert("spotify-app-version", VERSION.parse()?);
        req.headers_mut()
            .insert("user-agent", format!("Spotify/{VERSION}").parse()?);
        let (mut socket, _) = tokio_tungstenite::connect_async(req).await?;
        while let Some(frame) = socket.next().await {
            if let Message::Text(text) = frame? {
                let Ok(v) = serde_json::from_str::<Value>(&text) else {
                    continue;
                };
                if let Some(conn) = v["headers"]["Spotify-Connection-Id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                {
                    return Ok((socket, conn.to_owned()));
                }
            }
        }
        Err(anyhow!("missing Dealer connection ID"))
    };
    let (mut socket, conn) = tokio::select! { _ = &mut *shutdown => return Ok(()), r = timeout(Duration::from_secs(15), open) => r?? };
    let device_url = format!("{BASE}/devices/{id}");
    let request = |method, url: String, body: Vec<u8>| {
        let conn = &conn;
        async move {
            let token = core.token().await?;
            let response = http
                .request(method, url)
                .bearer_auth(token)
                .header("X-Spotify-Connection-Id", conn.as_str())
                .header("app-platform", "Win32")
                .header("content-type", "application/x-protobuf")
                .header("accept", "application/x-protobuf")
                .body(body)
                .send()
                .await?;
            if response.status().as_u16() == 401 {
                core.force_refresh().await;
            }
            Ok::<_, anyhow::Error>(response.error_for_status()?.bytes().await?)
        }
    };
    use reqwest::Method;
    let run = async {
        let mut r = initial(id);
        let mut sent = state.borrow().clone();
        publish(&mut r, &sent, false);
        let cluster = Cluster::parse_from_bytes(
            &request(Method::PUT, device_url.clone(), r.write_to_bytes()?).await?,
        )?;
        if cluster.device.get(id).is_none_or(|d| d.is_offline) {
            bail!("device not registered");
        }
        status.send_replace(true);
        let mut claimed = false;
        let mut blocked =
            cluster.active_device_id != id && !cluster.active_device_id.is_empty() && sent.playing;
        let mut revision = cluster.changed_timestamp_ms;
        let mut dirty = false;
        let mut last_key = String::new();
        let mut last_sent = Instant::now();
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut heartbeat = tokio::time::interval_at(
            Instant::now() + Duration::from_secs(15),
            Duration::from_secs(15),
        );
        let mut ping = None::<Instant>;
        loop {
            tokio::select! {
                _ = heartbeat.tick() => {
                    if ping.is_some() { bail!("Dealer heartbeat timed out"); }
                    timeout(IO_TIMEOUT, socket.send(Message::text(r#"{"type":"ping"}"#))).await??;
                    ping = Some(Instant::now());
                }
                _ = tick.tick() => {
                    if ping.is_some_and(|t| t.elapsed() > Duration::from_secs(10)) { bail!("Dealer heartbeat timed out"); }
                    let current = state.borrow().clone();
                    if blocked && current.playing && (!sent.playing || current.occurrence != sent.occurrence) { blocked = false; }
                    let active = !blocked && track_uri(&current.uri) && (claimed || current.playing || (r.is_active && current.loaded));
                    let elapsed = last_sent.elapsed();
                    let predicted = sent.position.saturating_add(if sent.playing && !sent.loading { elapsed.as_millis().min(u32::MAX as u128) as u32 } else { 0 });
                    let mut comparable = current.clone(); comparable.position = sent.position;
                    if dirty || active != r.is_active || (active && (comparable != sent || current.position.abs_diff(predicted) > 800 || elapsed >= Duration::from_secs(30))) || current.volume != sent.volume {
                        let inactive = r.is_active && !active;
                        publish(&mut r, &current, active);
                        r.put_state_reason = PutStateReason::PLAYER_STATE_CHANGED.into();
                        if inactive && !dirty {
                            request(Method::PUT, format!("{device_url}/inactive?notify=false"), vec![]).await?;
                        } else {
                            let c = Cluster::parse_from_bytes(&request(Method::PUT, device_url.clone(), r.write_to_bytes()?).await?)?;
                            if c.changed_timestamp_ms > revision {
                                revision = c.changed_timestamp_ms;
                                if r.is_active && !claimed && !c.active_device_id.is_empty() && c.active_device_id != id {
                                    if dispatch(commands, Control::Yield).await { blocked = true; dirty = true; sent = current; continue; }
                                }
                            }
                        }
                        claimed = false; dirty = false; sent = current; last_sent = Instant::now();
                    }
                }
                frame = socket.next() => {
                    let Some(frame) = frame else { bail!("Dealer disconnected"); };
                    let text = match frame? { Message::Text(text) => text, Message::Ping(_) => { timeout(IO_TIMEOUT, socket.flush()).await??; continue; }, Message::Close(_) => bail!("Dealer closed"), _ => continue };
                    if text.len() > LIMIT * 2 { continue; }
                    let Ok(v) = serde_json::from_str::<Value>(&text) else { continue; };
                    match v["type"].as_str() {
                        Some("pong") => ping = None,
                        Some("ping") => timeout(IO_TIMEOUT, socket.send(Message::text(r#"{"type":"pong"}"#))).await??,
                        Some("message") => match v["uri"].as_str() {
                            Some("hm://connect-state/v1/cluster") => {
                                if let Some(update) = payload(&v["payloads"][0]).and_then(|b| ClusterUpdate::parse_from_bytes(&b).ok()) {
                                    let c = &update.cluster;
                                    if c.changed_timestamp_ms > revision {
                                        revision = c.changed_timestamp_ms;
                                        if r.is_active && !blocked && !claimed && !c.active_device_id.is_empty() && c.active_device_id != id && dispatch(commands, Control::Yield).await { blocked = true; }
                                    }
                                }
                            }
                            Some("hm://connect-state/v1/connect/volume") => {
                                if let Some(vol) = payload(&v["payloads"][0]).and_then(|b| SetVolumeCommand::parse_from_bytes(&b).ok()) {
                                    if dispatch(commands, Control::Volume(vol.volume.clamp(0, 65535) as u16)).await {
                                        r.last_command_sent_by_device_id = vol.sent_by_device_id;
                                        r.last_command_message_id = vol.command_options.message_id.max(0) as u32;
                                        dirty = true;
                                    }
                                }
                            }
                            _ => {}
                        },
                        Some("request") => {
                            let Some(key) = v["key"].as_str().filter(|s| !s.is_empty()) else { continue; };
                            let mut success = last_key == key || v["message_ident"] == "hm://connect-state/v1/ping";
                            if !success && v["message_ident"] == "hm://connect-state/v1/player/command" {
                                let body = if let Some(b) = v["payload"].get("compressed") { payload(b).and_then(|b| serde_json::from_slice(&b).ok()) } else { Some(v["payload"].clone()) };
                                if let Some(body) = body {
                                    if let Some(cmd) = control(&body["command"], clock()) {
                                        let start = matches!(cmd, Control::Select { .. });
                                        if (start || (r.is_active && !blocked)) && dispatch(commands, cmd).await {
                                            success = true; dirty = true; last_key = key.into();
                                            if start { claimed = true; blocked = false; }
                                            r.last_command_sent_by_device_id = body["sent_by_device_id"].as_str().unwrap_or_default().into();
                                            r.last_command_message_id = body["message_id"].as_u64().and_then(|n| n.try_into().ok()).unwrap_or_default();
                                        }
                                    }
                                }
                            }
                            timeout(IO_TIMEOUT, socket.send(Message::text(json!({"type":"reply","key":key,"payload":{"success":success}}).to_string()))).await??;
                        }
                        _ => {}
                    }
                }
            }
        }
    };
    let result = tokio::select! { _ = &mut *shutdown => Ok(()), r = run => r };
    let _ = timeout(
        Duration::from_secs(3),
        request(Method::DELETE, device_url.clone(), vec![]),
    )
    .await;
    result
}

async fn dispatch(commands: &mpsc::Sender<Incoming>, command: Control) -> bool {
    let (ack, done) = oneshot::channel();
    commands.try_send((command, ack)).is_ok()
        && timeout(IO_TIMEOUT, done)
            .await
            .is_ok_and(|r| r.unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    const URI: &str = "spotify:track:0123456789abcdefghijkl";

    #[test]
    fn state_is_serializable_and_local_tracks_are_not_published() {
        let mut r = initial("test-device");
        assert!(r.device.device_info.capabilities.can_be_player);
        let mut s = Snapshot {
            uri: URI.into(),
            playing: true,
            position: 4300,
            occurrence: 1,
            ..Default::default()
        };
        publish(&mut r, &s, true);
        let wire = PutStateRequest::parse_from_bytes(&r.write_to_bytes().unwrap()).unwrap();
        assert_eq!(wire.device.player_state.track.uri, URI);
        let transfer = TransferState::parse_from_bytes(&wire.device.transfer_data).unwrap();
        assert_eq!(transfer.playback.position_as_of_timestamp, 4300);
        s.uri = "local:private-file".into();
        publish(&mut r, &s, true);
        assert!(
            !r.is_active
                && r.device.transfer_data.is_empty()
                && !r.device.player_state.track.is_some()
        );
    }

    #[test]
    fn parses_controls_and_rejects_invalid_sources() {
        assert_eq!(
            control(&json!({"endpoint":"seek_to","value":123}), 0),
            Some(Control::Seek(123))
        );
        assert!(
            control(
                &json!({"endpoint":"play","context":{"uri":"local:private-file"}}),
                0
            )
            .is_none()
        );
        let playlist = "spotify:playlist:0123456789abcdefghijkl";
        let selected = "spotify:track:abcdefghijkl0123456789";
        assert_eq!(
            control(
                &json!({"endpoint":"play", "context":{"uri":playlist}, "options":{"skip_to":{"track_uri":selected}, "seek_to":2400}}),
                0
            ),
            Some(Control::Select {
                uri: selected.into(),
                position: 2400,
                paused: false,
                context: Some(playlist.into()),
            })
        );
        assert_eq!(
            control(
                &json!({"endpoint":"play", "context":{"uri":playlist}, "options":{}}),
                0
            ),
            None
        );
        let mut r = initial("test-device");
        publish(
            &mut r,
            &Snapshot {
                uri: URI.into(),
                position: 100,
                playing: true,
                ..Default::default()
            },
            true,
        );
        let command = json!({"endpoint":"transfer", "data":STANDARD.encode(&r.device.transfer_data),"options":{"restore_paused":"pause"}});
        assert_eq!(
            control(&command, r.client_side_timestamp + 50),
            Some(Control::Select {
                uri: URI.into(),
                position: 150,
                paused: true,
                context: Some(URI.into()),
            })
        );
    }
}
