use crate::history::History;
use anyhow::{Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

pub(crate) const AUDIO: &[&str] = &["mp3", "m4a", "wav", "flac", "ogg", "opus", "aac", "mp4"];
pub(crate) const IMAGE: &[&str] = &["jpg", "jpeg", "png", "webp"];

pub(crate) fn find<'a>(
    folder: &Path,
    key: &'a str,
    ids: impl IntoIterator<Item = &'a String>,
    formats: &[&str],
) -> Option<String> {
    for name in std::iter::once(key).chain(ids.into_iter().map(String::as_str)) {
        for ext in formats {
            let file = format!("{name}.{ext}");
            if folder.join(&file).is_file() {
                return Some(file);
            }
        }
    }
    None
}

#[derive(Default, Serialize)]
pub struct Report<'a> {
    pub songs: BTreeMap<&'a str, SongMedia<'a>>,
    pub artists: BTreeMap<String, ArtistMedia<'a>>,
}
#[derive(Serialize)]
pub struct SongMedia<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub recording: Option<String>,
    pub cover: Option<String>,
    pub start_s: f64,
}
#[derive(Serialize)]
pub struct ArtistMedia<'a> {
    pub name: &'a str,
    pub portrait: Option<String>,
}

pub(crate) fn offsets(media: &Path) -> Result<BTreeMap<String, serde_json::Number>> {
    Ok(match std::fs::read_to_string(media.join("offsets.json")) {
        Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .context("Invalid offsets.json")?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
        Err(error) => return Err(error).context("Cannot read offsets.json"),
    })
}

pub fn inspect<'a>(history: &'a History, media: &Path, portraits: &Path) -> Result<Report<'a>> {
    let mut report = song_recordings(history, media)?;
    for (&key, song) in &mut report.songs {
        song.cover = find(media, key, &history.tracks[key].ids, IMAGE);
    }
    for (name, ids) in artist_profiles(history) {
        let artist_key = artist_key(name);
        let portrait = find(portraits, &artist_key, ids, IMAGE);
        report
            .artists
            .insert(artist_key, ArtistMedia { name, portrait });
    }
    Ok(report)
}

pub(crate) fn song_recordings<'a>(history: &'a History, media: &Path) -> Result<Report<'a>> {
    let offsets = offsets(media)?;
    let mut report = artist_recordings(history, media);
    for (&key, song) in &mut report.songs {
        song.start_s = offsets
            .get(key)
            .and_then(serde_json::Number::as_f64)
            .unwrap_or_default();
    }
    Ok(report)
}

pub(crate) fn artist_recordings<'a>(history: &'a History, media: &Path) -> Report<'a> {
    let mut report = Report::default();
    for (key, song) in &history.tracks {
        report.songs.insert(
            key,
            SongMedia {
                title: &song.title,
                artist: &song.artist,
                recording: find(media, key, &song.ids, AUDIO),
                cover: None,
                start_s: 0.,
            },
        );
    }
    report
}

pub(crate) fn artist_key(name: &str) -> String {
    format!("{:x}", Sha256::digest(name))[..16].to_owned()
}

pub(crate) fn artist_profiles(history: &History) -> BTreeMap<&str, indexmap::IndexSet<&String>> {
    let mut totals = BTreeMap::new();
    for day in history.days.values() {
        for (key, score) in day {
            let (total, first) = totals.entry(key).or_insert((0u128, score.first_seen));
            *total += u128::from(score.ms);
            *first = (*first).min(score.first_seen);
        }
    }
    let mut ranked: Vec<_> = totals.into_iter().collect();
    ranked.sort_by_key(|(_, (ms, first))| (std::cmp::Reverse(*ms), *first));
    let mut profiles: BTreeMap<&str, indexmap::IndexSet<&String>> = BTreeMap::new();
    for (key, _) in ranked {
        let song = &history.tracks[key];
        profiles.entry(&song.artist).or_default().extend(&song.ids);
    }
    profiles
}

pub(crate) fn valid_key(key: &str) -> bool {
    key.len() == 16
        && key
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
