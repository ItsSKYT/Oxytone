//! Lyrics from LRCLIB (lrclib.net), used when Spotify has none. Only the title, artist, album and
//! length of the song are sent; it can be turned off in Settings.

use crate::model::*;

pub async fn fetch(t: &Track) -> Option<LyricsData> {
    let http = reqwest::Client::builder()
        .user_agent(concat!("Oxytone/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .ok()?;
    let artist = t.artists.split(", ").next().unwrap_or("");
    let secs = (t.duration_ms / 1000).to_string();
    let v: serde_json::Value = http
        .get("https://lrclib.net/api/get")
        .query(&[("track_name", &*t.name), ("artist_name", artist), ("album_name", &*t.album), ("duration", &secs)])
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let text = |k: &str| v.get(k).and_then(|s| s.as_str()).filter(|s| !s.trim().is_empty());
    parse(&t.id, text("syncedLyrics").or_else(|| text("plainLyrics"))?, "LRCLIB")
}

/// LRC (`[mm:ss.xx] text`) or plain text.
pub fn parse(id: &Str, text: &str, provider: &str) -> Option<LyricsData> {
    let mut lines: Vec<(u32, Str)> = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim();
        let mut times = Vec::new();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(ms) = time_ms(tag) else { break };
            times.push(ms);
            rest = after;
        }
        lines.extend(times.into_iter().map(|ms| (ms, Str::from(rest.trim()))));
    }
    let synced = !lines.is_empty();
    if synced {
        lines.sort_by_key(|l| l.0);
    } else {
        lines = text.lines().map(|l| (0, Str::from(l.trim()))).collect();
    }
    (!lines.is_empty()).then(|| LyricsData { track_id: id.clone(), lines, synced, provider: provider.into() })
}

fn time_ms(tag: &str) -> Option<u32> {
    let (m, s) = tag.split_once(':')?;
    let (m, s): (u32, f64) = (m.parse().ok()?, s.parse().ok()?);
    (s >= 0. && m < 1000).then(|| m * 60_000 + (s * 1000.).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lrc_and_plain_text() {
        let id: Str = "x".into();
        let l = parse(&id, "[ar:Someone]\n[00:12.50][01:02.00] chorus\n[00:05.00] first", "t").unwrap();
        assert!(l.synced);
        assert_eq!(l.lines.iter().map(|l| l.0).collect::<Vec<_>>(), [5000, 12500, 62000]);
        assert_eq!(&*l.lines[2].1, "chorus");
        assert!(!parse(&id, "one\ntwo", "t").unwrap().synced);
        assert!(parse(&id, "", "t").is_none());
    }
}
