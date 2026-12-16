mod view;

use crate::audio::{AudioDay, Mix};
use crate::history::{History, Options, Ranking, Score, read_history};
use crate::output::write_json;
use anyhow::{Context, Result, ensure};
use chrono_tz::Tz;
use clap::Args;
use serde_json::json;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const LIMIT: usize = 30;

#[derive(Args)]
pub struct Command {
    zip: PathBuf,
    /// Include cumulative time series for every artist.
    #[arg(long)]
    lines: bool,
    #[arg(long, default_value = "artist-build")]
    out: PathBuf,
    /// Local audio previews indexed by song key or Spotify ID.
    #[arg(long, default_value = "media")]
    media: PathBuf,
    #[arg(long, default_value = "Europe/Berlin")]
    zone: Tz,
    #[arg(long = "exclude-platform")]
    excluded_platforms: Vec<String>,
    #[arg(long)]
    seconds_per_day: Option<f64>,
    /// Rank the trailing 30 calendar days instead of the full history.
    #[arg(long,value_parser=["30"],conflicts_with="lines")]
    window: Option<String>,
    /// Portrait folder for the 30-day view (default: <out>/portraits).
    #[arg(long)]
    portraits: Option<PathBuf>,
    /// Write only profiles.json for the portrait search.
    #[arg(long, requires = "window")]
    prepare: bool,
}

impl Command {
    pub fn run(self) -> Result<()> {
        let step =
            self.seconds_per_day
                .unwrap_or(if self.window.is_some() { 3. / 7. } else { 0.06 });
        ensure!(
            (1. / 30. ..=1.).contains(&step),
            "Use between 1/30 and 1 second per day."
        );
        let history = read_history(
            &self.zip,
            &Options {
                zone: self.zone,
                excluded_platforms: self.excluded_platforms,
                ranking: Ranking::Minutes,
                cap_minutes: None,
            },
        )?;
        if self.window.is_some() {
            let portraits = self.portraits.unwrap_or_else(|| self.out.join("portraits"));
            return rolling(
                &history,
                &self.out,
                &self.media,
                step,
                self.prepare,
                &portraits,
            );
        }
        cumulative(&history, &self.out, &self.media, step, self.lines)
    }
}

#[derive(Default)]
struct Total<'a> {
    ms: u64,
    plays: u64,
    songs: BTreeMap<&'a str, SongTotal>,
    folded: String,
    series: Vec<(usize, u64)>,
}

impl Total<'_> {
    fn sort_key<'a>(&'a self, name: &'a str) -> (Reverse<u64>, Reverse<u64>, &'a str, &'a str) {
        (Reverse(self.ms), Reverse(self.plays), &self.folded, name)
    }
}

type Standing<'a> = (&'a str, u64, u64, usize);

fn cumulative(history: &History, out: &Path, media: &Path, step: f64, lines: bool) -> Result<()> {
    let start = *history.days.keys().next().unwrap();
    let end = *history.days.keys().next_back().unwrap();
    let mut totals = BTreeMap::<&str, Total>::new();
    let mut top = BTreeSet::new();
    let mut rows = Vec::new();
    for (index, date) in start.iter_days().take_while(|d| *d <= end).enumerate() {
        if let Some(day) = history.days.get(&date) {
            for (key, score) in day {
                let name = history.tracks[key].artist.as_str();
                let total = totals.entry(name).or_insert_with(|| Total {
                    folded: caseless::default_case_fold_str(name),
                    ..Default::default()
                });
                total.ms = total
                    .ms
                    .checked_add(score.ms)
                    .context("Listening time overflow")?;
                total.plays += score.plays;
                total
                    .songs
                    .entry(key)
                    .or_insert_with(|| SongTotal::new(index, score))
                    .ms += score.ms;
                top.insert(name);
                if lines {
                    if total.series.last().is_some_and(|p| p.0 == index) {
                        total.series.pop();
                    }
                    total.series.push((index, total.ms));
                }
            }
        }
        // Only artists heard today can displace yesterday's top 30.
        let mut ranked: Vec<_> = top.iter().copied().collect();
        ranked.sort_unstable_by_key(|name| totals[name].sort_key(name));
        ranked.truncate(LIMIT);
        top = ranked.iter().copied().collect();
        rows.push(
            ranked
                .into_iter()
                .map(|name| (name, totals[name].ms))
                .collect::<Vec<_>>(),
        );
    }
    let mut ranked: Vec<_> = totals.keys().copied().collect();
    ranked.sort_unstable_by_key(|name| totals[name].sort_key(name));
    let standings: Vec<_> = ranked
        .iter()
        .map(|&name| {
            let t = &totals[name];
            (name, t.ms, t.plays, t.songs.len())
        })
        .collect();
    let names: Vec<_> = if lines {
        ranked
    } else {
        rows.iter()
            .flatten()
            .map(|r| r.0)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    };
    let ids: BTreeMap<_, _> = names
        .iter()
        .copied()
        .enumerate()
        .map(|(i, name)| (name, i))
        .collect();
    let days: Vec<_> = rows
        .iter()
        .map(|day| {
            day.iter()
                .map(|(name, ms)| (ids[name], *ms))
                .collect::<Vec<_>>()
        })
        .collect();
    let report = crate::media::artist_recordings(history, media);
    let mix = Mix {
        history,
        report: &report,
        media,
        step,
        half_seconds: Some(0.26),
    };
    let clips = cumulative_music(&mix, &rows, &totals)?;
    let cues: Vec<_> = clips
        .iter()
        .enumerate()
        .filter(|(i, d)| *i == 0 || d.source_s.is_some() || clips[*i - 1].key != d.key)
        .map(|(i, d)| {
            (
                i,
                history.tracks.get(d.key).map_or("", |s| s.title.as_str()),
            )
        })
        .collect();
    let audio = mix.write(&out.join("film"), &clips, 0)?;
    let duration = clips.len() as f64 * step;
    let mut data = json!({"window":null,"names":names,"days":days,"date":start,"step":step,"cues":cues,"duration":format!("{duration:.6}").parse::<f64>()?});
    if lines {
        data["series"] = json!(
            names
                .iter()
                .map(|name| &totals[name].series)
                .collect::<Vec<_>>()
        );
    }
    fs::create_dir_all(out)?;
    write_json(out.join("standings.json"), &standings)?;
    write_json(out.join("artists.json"), &data)?;
    view::overall(out, &data, &standings, audio)?;
    write_csv(
        &out.join("Top-30.csv"),
        &standings[..LIMIT.min(standings.len())],
    )
}

fn cumulative_music<'a>(
    mix: &Mix,
    rows: &[Vec<(&str, u64)>],
    totals: &BTreeMap<&str, Total<'a>>,
) -> Result<Vec<AudioDay<'a>>> {
    let start = *mix.history.days.keys().next().unwrap();
    let step = mix.step;
    let report = mix.report;
    let media = mix.media;
    let hold = (4. / step).round_ties_even() as usize;
    let mut clips = Vec::new();
    let mut lengths = BTreeMap::new();
    for phase in rows.chunk_by(|a, b| a[0].0 == b[0].0) {
        let artist = phase[0][0].0;
        let mut until = clips.len() + phase.len();
        if until == rows.len() {
            until += hold;
        }
        let mut songs: Vec<_> = totals[artist].songs.iter().collect();
        songs.sort_by_key(|(_, s)| s.rank());
        let mut recordings = Vec::new();
        for (&key, song) in songs {
            let Some(file) = &report.songs[key].recording else {
                continue;
            };
            if let std::collections::btree_map::Entry::Vacant(slot) = lengths.entry(key) {
                slot.insert(recording_length(&media.join(file))?);
            }
            if lengths[key] >= 2. {
                recordings.push((key, song.first_day, lengths[key]));
                if recordings.len() == 18 {
                    break;
                }
            }
        }
        let mut recent = std::collections::VecDeque::new();
        while clips.len() < until {
            let index = clips.len();
            let remaining = until - index;
            let candidate = recordings
                .iter()
                .filter(|(k, _, _)| !recent.contains(k))
                .min_by_key(|(_, first, _)| *first > index);
            let (key, take, offset) = if let Some(&(key, _, length)) = candidate {
                recent.push_back(key);
                if recent.len() == recordings.len() {
                    recent.pop_front();
                }
                let limit = (((length - 1.5).min(12.) / step) as usize).max(1);
                let take = if recordings.len() == 1 && (remaining as f64) * step < length - 1. {
                    remaining
                } else {
                    remaining.div_ceil(remaining.div_ceil(limit))
                };
                (
                    key,
                    take,
                    Some(((length - take as f64 * step) / 2.).clamp(0.3, 4.)),
                )
            } else {
                ("", remaining, None)
            };
            for i in index..index + take {
                clips.push(AudioDay {
                    key,
                    date: start + chrono::Days::new(i.min(rows.len() - 1) as u64),
                    source_s: if i == index { offset } else { None },
                });
            }
        }
    }
    Ok(clips)
}

fn recording_length(path: &Path) -> Result<f64> {
    let output = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .context("Cannot start ffprobe")?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap_or_default())
}

fn write_csv(path: &Path, standings: &[Standing]) -> Result<()> {
    let mut csv = crate::output::Csv::create(path)?;
    csv.row(["Rang", "Artist", "Minuten", "Wiedergaben", "Titel"])?;
    for (i, &(name, ms, plays, titles)) in standings.iter().enumerate() {
        csv.row([
            &(i + 1).to_string(),
            name,
            &format!("{:.2}", ms as f64 / 60000.).replace('.', ","),
            &plays.to_string(),
            &titles.to_string(),
        ])?;
    }
    csv.finish()
}

struct SongTotal {
    ms: u64,
    first_day: usize,
    order: usize,
}

impl SongTotal {
    fn new(first_day: usize, score: &Score) -> Self {
        Self {
            ms: 0,
            first_day,
            order: score.first_seen.1,
        }
    }

    fn rank(&self) -> (Reverse<u64>, usize, usize) {
        (Reverse(self.ms), self.first_day, self.order)
    }
}

#[derive(Default)]
struct WindowTotal<'a> {
    ms: u64,
    plays: u64,
    songs: BTreeMap<&'a str, SongTotal>,
}

fn rolling(
    history: &History,
    out: &Path,
    media: &Path,
    step: f64,
    prepare: bool,
    portraits: &Path,
) -> Result<()> {
    use crate::media::{artist_key, artist_profiles};
    use chrono::{Datelike, Days};
    let profiles = artist_profiles(history);
    let mut names: Vec<_> = profiles.keys().copied().collect();
    names.sort_by_cached_key(|name| (caseless::default_case_fold_str(name), *name));
    let order: BTreeMap<_, _> = names
        .into_iter()
        .enumerate()
        .map(|(i, name)| (name, i))
        .collect();
    let mut active = BTreeMap::<&str, WindowTotal>::new();
    let mut visible = BTreeMap::new();
    let mut weeks = Vec::new();
    let mut changes = Vec::new();
    let mut standings = Vec::new();
    let start = *history.days.keys().next().unwrap();
    let end = *history.days.keys().next_back().unwrap();
    let report = if prepare {
        Default::default()
    } else {
        crate::media::artist_recordings(history, media)
    };
    let mut clips = Vec::new();
    let mut leader = None;
    let mut key = "";
    let mut next = 0;
    for (index, date) in start.iter_days().take_while(|d| *d <= end).enumerate() {
        let mut touched = BTreeSet::new();
        for day in [date - Days::new(30), date] {
            let Some(scores) = history.days.get(&day) else {
                continue;
            };
            for (key, score) in scores {
                let name = history.tracks[key].artist.as_str();
                touched.insert(name);
                let total = active.entry(name).or_default();
                let song = total
                    .songs
                    .entry(key)
                    .or_insert_with(|| SongTotal::new(index, score));
                if day == date {
                    total.ms = total
                        .ms
                        .checked_add(score.ms)
                        .context("Listening time overflow")?;
                    total.plays += score.plays;
                    song.ms += score.ms;
                } else {
                    total.ms -= score.ms;
                    total.plays -= score.plays;
                    song.ms -= score.ms;
                    if song.ms == 0 {
                        total.songs.remove(key.as_str());
                    }
                }
            }
        }
        let mut delta = Vec::new();
        for name in touched {
            let t = &active[name];
            delta.push((name, t.ms, t.plays, t.songs.len(), order[name]));
            if t.ms == 0 {
                active.remove(name);
            }
        }
        changes.push(delta);
        standings.clear();
        standings.extend(
            active
                .iter()
                .map(|(&name, t)| (name, t.ms, t.plays, t.songs.len())),
        );
        standings.sort_unstable_by_key(|&(name, ms, n, _)| (Reverse(ms), Reverse(n), order[name]));
        let today = standings.first().map(|s| s.0);
        let restart = today != leader || index == next;
        if restart {
            leader = today;
            next = index + (10.8 / step) as usize;
            key = leader
                .and_then(|name| {
                    active[name]
                        .songs
                        .iter()
                        .filter(|(k, _)| {
                            report.songs.get(**k).is_some_and(|s| s.recording.is_some())
                        })
                        .min_by_key(|(_, s)| s.rank())
                        .map(|(&k, _)| k)
                })
                .unwrap_or("");
        }
        clips.push(AudioDay {
            date,
            key,
            source_s: (restart && !key.is_empty()).then_some(1.25),
        });
        let mut rows = Vec::new();
        for &(name, ms, n, count) in standings.iter().take(10) {
            let k = visible.entry(name).or_insert_with(|| artist_key(name));
            let sub = match (rows.len(), count) {
                (0, _) if !key.is_empty() => history.tracks[key].title.clone(),
                (0, _) => "No audio preview".to_owned(),
                (_, 1) => "1 track".to_owned(),
                _ => format!("{count} tracks"),
            };
            rows.push(json!({ "k": k,"ms":ms,"n":n,"sub":sub }));
        }
        weeks.push(json!({"date":date,"year":date.year(),"rows":rows}));
    }
    let mut manifest = BTreeMap::new();
    let mut tracks = BTreeMap::new();
    let mut photos = BTreeMap::new();
    for (name, key) in visible {
        let ids: Vec<_> = profiles[name].iter().copied().collect();
        let mut extension = String::new();
        if !prepare
            && let Some(file) =
                crate::media::find(portraits, &key, ids.iter().copied(), crate::media::IMAGE)
        {
            use base64::{Engine, engine::general_purpose::STANDARD};
            let path = portraits.join(file);
            let bytes =
                fs::read(&path).with_context(|| format!("Cannot read {}", path.display()))?;
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .context("Missing portrait extension")?;
            extension = format!(".{ext}");
            let mime = if ext == "jpg" { "jpeg" } else { ext };
            photos.insert(
                key.clone(),
                format!("data:image/{mime};base64,{}", STANDARD.encode(bytes)),
            );
        }
        manifest.insert(key.clone(), json!({"name":name,"ids":ids}));
        tracks.insert(
            key,
            json!({"title":name,"artist":name,"isArtist":true,"ids":ids,"film_portrait_ext":extension}),
        );
    }
    fs::create_dir_all(out)?;
    write_json(out.join("profiles.json"), &manifest)?;
    if prepare {
        return Ok(());
    }
    let audio = Mix {
        history,
        report: &report,
        media,
        step,
        half_seconds: None,
    }
    .write(&out.join("film"), &clips, 0)?;
    let mut charts = json!({"window_days":30,"days_per_sample":1,"ranking":"minutes","weeks":weeks,"tracks":tracks,"step":step,"artist_mode":true});
    write_json(out.join("charts.json"), &charts)?;
    view::window(out, &charts, &changes, &photos)?;
    // Source portraits can still be named after a Spotify ID. Only re-exports
    // use the fixed artist-key filenames saved in film/assets.
    for track in charts["tracks"].as_object_mut().unwrap().values_mut() {
        track.as_object_mut().unwrap().remove("film_portrait_ext");
    }
    let duration = format!("{:.8}", step * clips.len() as f64).parse()?;
    crate::project::race(
        &out.join("film"),
        portraits,
        &charts,
        0..clips.len(),
        duration,
        0.,
        audio,
    )?;
    write_json(out.join("changes.json"), &changes)?;
    write_json(out.join("standings.json"), &standings)?;
    write_csv(
        &out.join("Top-10.csv"),
        &standings[..10.min(standings.len())],
    )
}
