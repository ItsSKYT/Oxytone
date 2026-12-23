//! Listening statistics. They live in `stats.json` in the data folder and are never sent anywhere.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::model::*;

/// A play counts after this much listening (or half of a shorter track).
const COUNT_AFTER_MS: u32 = 30_000;
const MAX_TRACKS: usize = 5000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    /// "2026-12-23" → milliseconds.
    pub days: BTreeMap<String, u64>,
    pub hours: [u64; 24],
    pub tracks: HashMap<String, TrackStat>,
    #[serde(skip)]
    session_ms: u32,
    #[serde(skip)]
    counted: bool,
    #[serde(skip)]
    pub dirty: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackStat {
    pub name: String,
    pub artists: String,
    pub artist_id: Option<String>,
    pub album: String,
    pub album_id: Option<String>,
    pub image: Option<String>,
    pub duration_ms: u32,
    pub plays: u32,
    pub ms: u64,
}

impl TrackStat {
    pub fn track(&self, uri: &str) -> Track {
        Track {
            id: if uri.starts_with(LOCAL) { uri } else { uri.rsplit(':').next().unwrap_or(uri) }.into(),
            uri: uri.into(),
            name: self.name.as_str().into(),
            artists: self.artists.as_str().into(),
            artist_id: self.artist_id.as_deref().map(Into::into),
            album: self.album.as_str().into(),
            album_id: self.album_id.as_deref().map(Into::into),
            duration_ms: self.duration_ms,
            image: self.image.as_deref().map(Into::into),
            explicit: false,
        }
    }
}

impl Stats {
    pub fn load(dir: &Path) -> Self {
        std::fs::read(dir.join("stats.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&mut self, dir: &Path) {
        if std::mem::take(&mut self.dirty) {
            if let Ok(b) = serde_json::to_vec(self) {
                // Write aside and rename, so a crash cannot leave half a file.
                let tmp = dir.join("stats.json.tmp");
                if std::fs::write(&tmp, b).is_ok() {
                    let _ = std::fs::rename(tmp, dir.join("stats.json"));
                }
            }
        }
    }

    /// A new play started.
    pub fn begin(&mut self) {
        self.session_ms = 0;
        self.counted = false;
    }

    pub fn listen(&mut self, t: &Track, ms: u32, now: (i32, u32, u32, u32)) {
        *self.days.entry(day_key(now.0, now.1, now.2)).or_default() += ms as u64;
        self.hours[now.3 as usize % 24] += ms as u64;
        self.session_ms = self.session_ms.saturating_add(ms);
        if self.tracks.len() >= MAX_TRACKS && !self.tracks.contains_key(&*t.uri) {
            if let Some(k) = self.tracks.iter().min_by_key(|(_, s)| s.ms).map(|(k, _)| k.clone()) {
                self.tracks.remove(&k);
            }
        }
        let s = self.tracks.entry(t.uri.to_string()).or_default();
        s.ms += ms as u64;
        s.name = t.name.to_string();
        s.artists = t.artists.to_string();
        s.artist_id = t.artist_id.as_deref().map(str::to_string);
        s.album = t.album.to_string();
        s.album_id = t.album_id.as_deref().map(str::to_string);
        s.image = t.image.as_deref().map(str::to_string);
        s.duration_ms = t.duration_ms;
        let need = if t.duration_ms > 0 { COUNT_AFTER_MS.min(t.duration_ms / 2) } else { COUNT_AFTER_MS };
        if !self.counted && self.session_ms >= need {
            self.counted = true;
            s.plays += 1;
        }
        self.dirty = true;
    }

    pub fn total_ms(&self) -> u64 {
        self.days.values().sum()
    }

    /// Most played tracks: (uri, stat).
    pub fn top_tracks(&self, n: usize) -> Vec<(&str, &TrackStat)> {
        let mut v: Vec<_> = self.tracks.iter().map(|(k, s)| (k.as_str(), s)).collect();
        v.sort_by(|a, b| (b.1.plays, b.1.ms, a.0).cmp(&(a.1.plays, a.1.ms, b.0)));
        v.truncate(n);
        v
    }

    /// Artists by listening time: (name, id, ms).
    pub fn top_artists(&self, n: usize) -> Vec<(String, Option<String>, u64)> {
        let mut m: HashMap<&str, (Option<&String>, u64)> = HashMap::new();
        for s in self.tracks.values() {
            let name = s.artists.split(", ").next().unwrap_or("");
            if !name.is_empty() {
                let e = m.entry(name).or_default();
                e.0 = e.0.or(s.artist_id.as_ref());
                e.1 += s.ms;
            }
        }
        let mut v: Vec<_> = m.into_iter().map(|(k, (id, ms))| (k.to_string(), id.cloned(), ms)).collect();
        v.sort_by(|a, b| (b.2, &a.0).cmp(&(a.2, &b.0)));
        v.truncate(n);
        v
    }

    /// The last `n` days up to `today`, oldest first.
    pub fn last_days(&self, today: (i32, u32, u32), n: i64) -> Vec<((i32, u32, u32), u64)> {
        let end = to_days(today);
        (end - n + 1..=end)
            .map(|d| {
                let (y, m, day) = from_days(d);
                ((y, m, day), self.days.get(&day_key(y, m, day)).copied().unwrap_or(0))
            })
            .collect()
    }

    /// Days in a row with at least a minute of music, ending today or yesterday.
    pub fn streak(&self, today: (i32, u32, u32)) -> u32 {
        let on = |d: i64| {
            let (y, m, day) = from_days(d);
            self.days.get(&day_key(y, m, day)).is_some_and(|&ms| ms >= 60_000)
        };
        let end = to_days(today);
        let mut d = if on(end) { end } else { end - 1 };
        let mut n = 0;
        while on(d) {
            n += 1;
            d -= 1;
        }
        n
    }
}

fn day_key(y: i32, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 (proleptic Gregorian) and back.
pub fn to_days((y, m, d): (i32, u32, u32)) -> i64 {
    let y = y as i64 - (m <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m as i64 + 9) % 12) + 2) / 5 + d as i64 - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

pub fn from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((yoe + era * 400 + (m <= 2) as i64) as i32, m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip() {
        assert_eq!(to_days((1970, 1, 1)), 0);
        assert_eq!(to_days((2024, 3, 1)) - to_days((2024, 2, 28)), 2);
        for d in (-1000..40_000).step_by(37) {
            assert_eq!(to_days(from_days(d)), d);
        }
    }

    #[test]
    fn counts_plays_time_and_streak() {
        let t = TrackStat { name: "a".into(), artists: "X, Y".into(), duration_ms: 200_000, ..Default::default() }.track("spotify:track:1");
        let mut s = Stats::default();
        for day in [30, 31] {
            s.begin();
            s.listen(&t, 20_000, (2026, 12, day, 21));
            s.listen(&t, 45_000, (2026, 12, day, 21));
        }
        s.begin();
        s.listen(&t, 5_000, (2027, 1, 1, 9)); // skipped early: not a play
        assert_eq!(s.top_tracks(5)[0].1.plays, 2);
        assert_eq!(s.total_ms(), 135_000);
        assert_eq!(s.streak((2027, 1, 1)), 2);
        assert_eq!(s.top_artists(5)[0].0, "X");
        assert_eq!(s.last_days((2027, 1, 1), 3).iter().map(|d| d.1).collect::<Vec<_>>(), [65_000, 65_000, 5_000]);
    }
}
