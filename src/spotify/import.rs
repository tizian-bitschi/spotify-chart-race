use super::{Spotify, save, valid_id};
use crate::media::{self, AUDIO, IMAGE};
use anyhow::{Context, Result, ensure};
use indexmap::{IndexMap, IndexSet};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::PathBuf, time::Duration};

#[derive(clap::Args)]
pub struct Import {
    charts: PathBuf,
    #[arg(long, default_value = "media")]
    media: PathBuf,
    /// Skip this many weeks.
    #[arg(long, default_value_t = 0)]
    start: usize,
    /// Number of weeks to include (0 = all).
    #[arg(long, default_value_t = 20)]
    weeks: usize,
    /// Seconds of playback per week.
    #[arg(long,default_value_t=3,value_parser=clap::value_parser!(u32).range(1..))]
    step: u32,
}

#[derive(Deserialize)]
struct Charts {
    tracks: BTreeMap<String, Track>,
    weeks: Vec<Sample>,
    days_per_sample: Option<u8>,
}
#[derive(Deserialize)]
struct Track {
    artist: String,
    album: Option<String>,
    ids: Vec<Value>,
}
impl Track {
    fn ids(&self) -> impl Iterator<Item = &String> {
        self.ids.iter().filter_map(|v| match v {
            Value::String(id) if valid_id(id) => Some(id),
            _ => None,
        })
    }
}
#[derive(Deserialize)]
struct Sample {
    rows: Vec<Row>,
    #[serde(default)]
    cue_start: bool,
}
impl Sample {
    fn leader(&self) -> Option<&str> {
        self.rows.first().map(|r| r.k.as_str())
    }
}
#[derive(Deserialize)]
struct Row {
    k: String,
}

impl Import {
    pub fn run(self) -> Result<()> {
        let data: Charts =
            serde_json::from_str(fs::read_to_string(&self.charts)?.trim_start_matches('\u{feff}'))?;
        let factor = if data.days_per_sample == Some(1) {
            7
        } else {
            1
        };
        let start = self.start.saturating_mul(factor).min(data.weeks.len());
        let end = if self.weeks == 0 {
            data.weeks.len()
        } else {
            start
                .saturating_add(self.weeks.saturating_mul(factor))
                .min(data.weeks.len())
        };
        let selected = &data.weeks[start..end];
        let leaders: IndexSet<_> = selected.iter().filter_map(Sample::leader).collect();
        let mut keys = leaders.clone();
        keys.extend(
            selected
                .iter()
                .flat_map(|day| day.rows.iter().map(|r| r.k.as_str())),
        );
        let mut albums = IndexMap::<_, Vec<&str>>::new();
        for &k in &keys {
            ensure!(
                k.len() == 16
                    && k.bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
                "Invalid key"
            );
            let track = data.tracks.get(k).context("Unknown song key")?;
            let album = match track.album.as_deref() {
                Some(name) if !name.is_empty() => (Some(&track.artist), name),
                _ => (None, k),
            };
            albums.entry(album).or_default().push(k);
        }
        fs::create_dir_all(&self.media)?;
        let spotify = Spotify::new()?;
        let mut recordings = IndexMap::new();
        for &k in &leaders {
            let track = &data.tracks[k];
            let file = match media::find(&self.media, k, track.ids(), AUDIO) {
                Some(name) => Some(self.media.join(name)),
                None => self.download(&spotify, track, true)?,
            };
            if let Some(file) = file {
                recordings.insert(k, file);
            } else {
                println!("Missing {k} audio");
            }
        }
        self.offsets(&data.weeks, factor, &recordings)?;
        println!("Audio {} / {}", recordings.len(), leaders.len());
        let mut count = 0;
        let mut covered = 0;
        for songs in albums.values() {
            let existing: Vec<_> = songs
                .iter()
                .map(|&k| {
                    let file = media::find(&self.media, k, data.tracks[k].ids(), IMAGE)
                        .map(|name| self.media.join(name));
                    (k, file)
                })
                .collect();
            let mut source = existing.iter().find_map(|(_, file)| file.clone());
            for &k in songs {
                if source.is_some() {
                    break;
                }
                source = self.download(&spotify, &data.tracks[k], false)?;
            }
            let Some(source) = source else {
                for k in songs {
                    println!("Missing {k} cover");
                }
                continue;
            };
            covered += 1;
            for (k, image) in existing {
                let file = image.as_ref().unwrap_or(&source);
                let target = self.media.join(k).with_extension(file.extension().unwrap());
                if file != &target {
                    save(&target, &fs::read(file)?)?;
                }
                count += 1;
            }
        }
        println!("Covers {count} / {} tracks, {covered} albums", keys.len());
        Ok(())
    }

    fn download(&self, spotify: &Spotify, track: &Track, audio: bool) -> Result<Option<PathBuf>> {
        for id in track.ids() {
            if spotify.test_port.is_none() {
                std::thread::sleep(Duration::from_millis(650));
            }
            let result = if audio {
                spotify.preview(id)
            } else {
                spotify.cover("track", id)
            };
            match result {
                Ok((bytes, ext)) => {
                    let file = self.media.join(format!("{id}.{ext}"));
                    save(&file, &bytes)?;
                    return Ok(Some(file));
                }
                Err(e) => {
                    spotify.check()?;
                    eprintln!("{id} {e}");
                }
            }
        }
        Ok(None)
    }

    fn offsets(
        &self,
        weeks: &[Sample],
        factor: usize,
        recordings: &IndexMap<&str, PathBuf>,
    ) -> Result<()> {
        let path = self.media.join("offsets.json");
        let mut starts: BTreeMap<String, Value> = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}'))
                .context("Invalid offsets.json")?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(e) => return Err(e.into()),
        };
        let original_count = starts.len();
        let mut lengths = BTreeMap::new();
        let mut run = 0usize;
        let mut previous = None;
        for day in weeks {
            let leader = day.leader();
            run = if day.cue_start || leader != previous {
                1
            } else {
                run + 1
            };
            if let Some(key) = leader {
                let length = lengths.entry(key).or_insert(0);
                *length = run.max(*length);
            }
            previous = leader;
        }
        for (&k, file) in recordings {
            if starts.contains_key(k) {
                continue;
            }
            let seconds = lengths[k] as f64 * f64::from(self.step) / factor as f64;
            if let Some(start) = steady_start(file, seconds)? {
                starts.insert(k.into(), start.into());
            }
        }
        if original_count != starts.len() || !path.exists() {
            fs::write(path, serde_json::to_vec_pretty(&starts)?)?;
        }
        Ok(())
    }
}

fn steady_start(file: &std::path::Path, seconds: f64) -> Result<Option<f64>> {
    let output = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-nostdin",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(file)
        .args(["-t", "60", "-ac", "1", "-ar", "8000", "-f", "s16le", "-"])
        .output()
        .context("Cannot start ffmpeg")?;
    ensure!(
        output.status.success(),
        "ffmpeg failed for {}: {}",
        file.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let energy: Vec<f64> = output
        .stdout
        .chunks_exact(4000)
        .map(|quarter| {
            quarter
                .chunks_exact(2)
                .map(|pair| f64::from(i16::from_le_bytes([pair[0], pair[1]])).powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .collect();
    let size = (seconds * 4.).round_ties_even().max(4.) as usize;
    if energy.len() < size.saturating_add(4) {
        return Ok(None);
    }
    let mut best = f64::NEG_INFINITY;
    let mut start = 0;
    for j in 2..=energy.len() - size - 2 {
        let window = &energy[j..j + size];
        let quality = 0.6 * window.iter().sum::<f64>() / size as f64
            + 0.4 * window.iter().copied().fold(f64::INFINITY, f64::min);
        if quality > best {
            best = quality;
            start = j
        }
    }
    Ok(Some(start as f64 / 4.))
}
