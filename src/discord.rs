//! Discord Rich Presence over the local Discord app's IPC pipe. Off until the user enters the id of
//! their own Discord application in Settings.

use std::io::{Read, Write};
use std::sync::{Mutex, OnceLock, mpsc};

use serde_json::{Value, json};

use crate::model::Track;

struct Update {
    client_id: String,
    activity: Option<Value>,
}

/// Shows the track, or clears the activity when paused, stopped or switched off.
pub fn update(client_id: &str, t: Option<&Track>, playing: bool, pos_ms: u32) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let on = !client_id.is_empty() && client_id.bytes().all(|b| b.is_ascii_digit());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let start = now.saturating_sub(pos_ms as u64);
    let shown = t.filter(|_| on && playing);
    let key = shown.map_or_else(|| format!("{on}"), |t| format!("{client_id}{}{}", t.uri, start / 4000));
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if *last == key || (last.is_empty() && !on) {
            return;
        }
        *last = key;
    }
    let activity = shown.map(|t| {
        let clip = |s: &str| format!("{:<2}", s.chars().take(120).collect::<String>());
        let mut a = json!({
            "type": 2,
            "details": clip(&t.name),
            "state": clip(if t.artists.is_empty() { "Oxytone" } else { &t.artists }),
            "timestamps": { "start": start, "end": start + t.duration_ms as u64 },
        });
        if let Some(url) = t.image.as_deref().filter(|u| u.starts_with("https://")) {
            a["assets"] = json!({ "large_image": url, "large_text": clip(&t.album) });
        }
        a
    });
    static TX: OnceLock<mpsc::Sender<Update>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Update>();
        let _ = std::thread::Builder::new().name("oxytone-discord".into()).spawn(move || run(rx));
        tx
    });
    let _ = tx.send(Update { client_id: client_id.to_string(), activity });
}

fn run(rx: mpsc::Receiver<Update>) {
    let mut conn: Option<(String, Box<dyn Pipe>)> = None;
    while let Ok(mut u) = rx.recv() {
        while let Ok(newer) = rx.try_recv() {
            u = newer;
        }
        if conn.as_ref().is_some_and(|c| c.0 != u.client_id) {
            conn = None; // closing the pipe clears the activity
        }
        if u.client_id.is_empty() {
            continue;
        }
        // Discord may have been restarted: one fresh connection per update.
        for _ in 0..2 {
            if conn.is_none() {
                conn = open(&u.client_id).map(|p| (u.client_id.clone(), p));
            }
            let Some((_, pipe)) = &mut conn else { break };
            let msg = json!({
                "cmd": "SET_ACTIVITY",
                "nonce": rand::random::<u64>().to_string(),
                "args": { "pid": std::process::id(), "activity": u.activity },
            });
            match send(pipe, 1, &msg) {
                Ok(()) => break,
                Err(e) => {
                    log::debug!("discord: {e}");
                    conn = None;
                }
            }
        }
    }
}

trait Pipe: Read + Write {}
impl<T: Read + Write> Pipe for T {}

fn open(client_id: &str) -> Option<Box<dyn Pipe>> {
    (0..10).find_map(|i| {
        let mut p = connect(i)?;
        send(&mut p, 0, &json!({ "v": 1, "client_id": client_id })).ok()?;
        Some(p)
    })
}

#[cfg(windows)]
fn connect(i: u8) -> Option<Box<dyn Pipe>> {
    let f = std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok()?;
    Some(Box::new(f))
}

#[cfg(unix)]
fn connect(i: u8) -> Option<Box<dyn Pipe>> {
    let dir = ["XDG_RUNTIME_DIR", "TMPDIR"].iter().find_map(std::env::var_os).unwrap_or_else(|| "/tmp".into());
    let s = std::os::unix::net::UnixStream::connect(std::path::Path::new(&dir).join(format!("discord-ipc-{i}"))).ok()?;
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    Some(Box::new(s))
}

/// Writes one frame and reads the reply (Discord answers every frame).
fn send(p: &mut Box<dyn Pipe>, op: u32, v: &Value) -> std::io::Result<()> {
    let body = v.to_string();
    let mut frame = Vec::with_capacity(body.len() + 8);
    frame.extend(op.to_le_bytes());
    frame.extend((body.len() as u32).to_le_bytes());
    frame.extend(body.as_bytes());
    p.write_all(&frame)?;
    let mut head = [0u8; 8];
    p.read_exact(&mut head)?;
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    if len > 1 << 20 {
        return Err(std::io::Error::other("oversized reply"));
    }
    std::io::copy(&mut p.take(len as u64), &mut std::io::sink())?;
    if u32::from_le_bytes([head[0], head[1], head[2], head[3]]) == 2 {
        return Err(std::io::Error::other("Discord closed the connection"));
    }
    Ok(())
}
