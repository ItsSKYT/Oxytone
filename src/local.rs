//! Audio files from a folder the user picked.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::i18n::{tr, trf};
use crate::model::*;

const EXTENSIONS: [&str; 7] = ["mp3", "flac", "ogg", "wav", "m4a", "aac", "mp4"];
const MAX_FILES: usize = 10_000;

/// Path of a `local:` track.
pub fn path_of(uri: &str) -> Option<PathBuf> {
    uri.strip_prefix(LOCAL).map(PathBuf::from)
}

fn walk(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        // `file_type` does not follow links, so a link loop cannot trap the walk.
        let Ok(kind) = e.file_type() else { continue };
        let p = e.path();
        if kind.is_dir() && depth > 0 {
            walk(&p, depth - 1, out);
        } else if kind.is_file()
            && p.extension().and_then(|x| x.to_str()).is_some_and(|x| EXTENSIONS.contains(&x.to_ascii_lowercase().as_str()))
        {
            out.push(p);
        }
    }
}

/// Scans the folder (blocking) into a track list page.
pub fn page(dir: Option<&str>) -> TrackListPage {
    let mut files = Vec::new();
    if let Some(d) = dir {
        walk(Path::new(d), 8, &mut files);
    }
    let mut tracks: Vec<Track> = files.iter().filter_map(|p| track(p)).collect();
    tracks.sort_by_cached_key(|t| (t.artists.to_lowercase(), t.album.to_lowercase(), t.uri.clone()));
    TrackListPage {
        title: tr("Pliki lokalne").into(),
        subtitle: trf("{} utworów", &[&tracks.len()]).into(),
        kind_label: dir.unwrap_or(tr("Nie wybrano folderu")).into(),
        image: None,
        tracks: Arc::new(tracks),
        loading_more: false,
    }
}

fn track(p: &Path) -> Option<Track> {
    let text = p.to_str()?;
    let tags = oxytone_audio::local::probe_tags(p)?;
    let uri: Str = format!("{LOCAL}{text}").into();
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(text);
    Some(Track {
        id: uri.clone(),
        name: tags.title.as_deref().unwrap_or(stem).into(),
        artists: tags.artist.unwrap_or_default().into(),
        artist_id: None,
        album: tags.album.unwrap_or_default().into(),
        album_id: None,
        duration_ms: tags.duration_ms.min(u32::MAX as u64) as u32,
        image: Some(uri.clone()),
        explicit: false,
        uri,
    })
}

/// Lyrics from an `.lrc` / `.txt` file next to the song.
pub fn lyrics(t: &Track) -> Option<LyricsData> {
    let (_, bytes) = oxytone_audio::local::read_lyric_sidecar(&path_of(&t.uri)?)?;
    crate::lrclib::parse(&t.id, &String::from_utf8_lossy(&bytes), "LRC")
}
