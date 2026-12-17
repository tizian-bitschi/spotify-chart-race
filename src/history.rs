use anyhow::{Context, Result, ensure};
use chrono::{DateTime, NaiveDate};
use chrono_tz::Tz;
use clap::{Args, ValueEnum};
use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};
use zip::ZipArchive;

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ranking {
    Minutes,
    Plays,
}

#[derive(Args)]
pub struct Options {
    /// Time zone for calendar days.
    #[arg(long, default_value = "Europe/Berlin")]
    pub zone: Tz,
    /// Exclude an exact platform name. Repeat for multiple platforms.
    #[arg(long = "exclude-platform")]
    pub excluded_platforms: Vec<String>,
    #[arg(long, value_enum, default_value = "minutes")]
    pub ranking: Ranking,
    /// Maximum minutes per play in minute ranking (default: unlimited).
    #[arg(long)]
    pub cap_minutes: Option<u32>,
}

#[derive(Default, Serialize)]
pub struct Score {
    // Original day and song insertion order breaks ties for artist portraits.
    #[serde(skip)]
    pub(crate) first_seen: (usize, usize),
    pub plays: u64,
    pub ms: u64,
}

#[derive(Default, Serialize)]
pub struct History {
    pub tracks: BTreeMap<String, Song>,
    pub days: BTreeMap<NaiveDate, BTreeMap<String, Score>>,
}

pub fn is_audio_history(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains("streaming_history_audio") && lower.ends_with(".json")
}

pub fn read_history(path: &Path, options: &Options) -> Result<History> {
    if let Some(cap) = options.cap_minutes {
        ensure!(
            cap > 0 && options.ranking == Ranking::Minutes,
            "--cap-minutes requires a positive integer and minute ranking"
        );
    }
    let mut zip = ZipArchive::new(File::open(path).context("Cannot open ZIP archive")?)
        .context("Invalid ZIP archive")?;
    let mut paths: Vec<_> = zip
        .file_names()
        .filter(|path| is_audio_history(path))
        .map(str::to_owned)
        .collect();
    paths.sort();
    let mut history = History::default();
    let mut day_order = indexmap::IndexSet::new();
    let mut metadata = BTreeMap::new();
    for path in paths {
        let mut data = String::new();
        zip.by_name(&path)?.read_to_string(&mut data)?;
        let records: Vec<Value> = serde_json::from_str(data.trim_start_matches('\u{feff}'))
            .context("Invalid audio history JSON")?;
        for record in records {
            ensure!(
                record.is_object(),
                "Invalid audio history record: expected an object"
            );
            let artist = metadata_text(&record, "master_metadata_album_artist_name")?;
            let title = metadata_text(&record, "master_metadata_track_name")?;
            if artist.is_empty() || title.is_empty() {
                continue;
            }
            let Some(duration) = qualifying_duration(&record, options)? else {
                continue;
            };
            let day = play_date(&record, options.zone)?;
            let hash = Sha256::digest(format!("{artist}\0{title}"));
            let key = format!("{hash:x}")[..16].to_owned();
            metadata
                .entry(key.clone())
                .or_insert_with(|| SongCounts {
                    artist: artist.to_owned(),
                    title: title.to_owned(),
                    ..Default::default()
                })
                .add(
                    metadata_text(&record, "master_metadata_album_album_name")?,
                    metadata_text(&record, "spotify_track_uri")?,
                );
            let (day_position, _) = day_order.insert_full(day);
            let scores = history.days.entry(day).or_default();
            let first_seen = (day_position, scores.len());
            let score = scores.entry(key).or_insert_with(|| Score {
                first_seen,
                ..Default::default()
            });
            score.plays += 1;
            score.ms = score
                .ms
                .checked_add(duration)
                .context("Listening time overflow")?;
        }
    }
    ensure!(
        !history.days.is_empty(),
        "No qualifying tracks. Use the Extended Streaming History ZIP."
    );
    history.tracks = metadata
        .into_iter()
        .map(|(key, counts)| (key, counts.finish()))
        .collect();
    Ok(history)
}

fn metadata_text<'a>(record: &'a Value, field: &str) -> Result<&'a str> {
    match &record[field] {
        Value::Null => Ok(""),
        Value::String(value) => Ok(value),
        _ => anyhow::bail!("Invalid audio history record: expected text in {field}"),
    }
}

fn qualifying_duration(record: &Value, options: &Options) -> Result<Option<u64>> {
    let ms = match &record["ms_played"] {
        Value::Null => return Ok(None),
        value if value.as_i64().is_some_and(|n| n < 0) => return Ok(None),
        value => value
            .as_u64()
            .context("Invalid audio history record: expected integer ms_played")?,
    };
    let qualifies = match options.ranking {
        Ranking::Minutes => ms > 30000,
        Ranking::Plays => {
            ms >= 30000 && record["skipped"] != true && record["reason_end"] != "fwdbtn"
        }
    };
    if !qualifies
        || options
            .excluded_platforms
            .iter()
            .any(|name| record["platform"] == name.as_str())
    {
        return Ok(None);
    }
    Ok(Some(
        options
            .cap_minutes
            .map_or(ms, |cap| ms.min(u64::from(cap) * 60000)),
    ))
}

fn play_date(record: &Value, zone: Tz) -> Result<NaiveDate> {
    let synced = DateTime::parse_from_rfc3339(record["ts"].as_str().context("Missing timestamp")?)
        .context("Invalid timestamp")?
        .to_utc();
    if record["offline"] == true
        && let Some(stamp) = record["offline_timestamp"].as_f64()
        && stamp > 0.0
    {
        let seconds = if stamp >= 1e12 { stamp / 1000.0 } else { stamp };
        let age = synced.timestamp_micros() as f64 / 1e6 - seconds;
        if (0.0..=30.0 * 86400.0).contains(&age)
            && let Some(played) = DateTime::from_timestamp_micros((seconds * 1e6).round() as i64)
        {
            return Ok(played.with_timezone(&zone).date_naive());
        }
    }
    Ok(synced.with_timezone(&zone).date_naive())
}

#[derive(Serialize, serde::Deserialize)]
pub struct Song {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    pub ids: Vec<String>,
    #[serde(default)]
    pub spotify_url: String,
}

#[derive(Default)]
struct SongCounts {
    title: String,
    artist: String,
    albums: IndexMap<String, u64>,
    ids: IndexMap<String, u64>,
}

impl SongCounts {
    fn add(&mut self, album: &str, uri: &str) {
        *self.albums.entry(album.to_owned()).or_default() += 1;
        if let Some(id) = uri.strip_prefix("spotify:track:")
            && crate::spotify::valid_id(id)
        {
            *self.ids.entry(id.to_owned()).or_default() += 1;
        }
    }

    fn finish(mut self) -> Song {
        // Stable ordering retains the first occurrence when counts are equal.
        self.ids
            .sort_by_cached_key(|_, count| std::cmp::Reverse(*count));
        let ids: Vec<_> = self.ids.into_keys().collect();
        let spotify_url = ids
            .first()
            .map(|id| format!("https://open.spotify.com/track/{id}"))
            .unwrap_or_default();
        let album = self
            .albums
            .into_iter()
            .min_by_key(|(_, count)| std::cmp::Reverse(*count))
            .unwrap()
            .0;
        Song {
            title: self.title,
            artist: self.artist,
            album,
            ids,
            spotify_url,
        }
    }
}
