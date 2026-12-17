mod view;

use crate::audio::{AudioDay, Mix};
use crate::history::{History, Options, Ranking, Score, read_history};
use crate::output::write_json;
use anyhow::{Context, Result, ensure};
use chrono::Datelike;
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
    /// Portrait folder (default: <out>/portraits).
    #[arg(long)]
    portraits: Option<PathBuf>,
    /// Write only profiles.json for the portrait search.
    #[arg(long)]
    prepare: bool,
    /// Download missing Spotify previews for the leaders.
    #[arg(long, conflicts_with = "prepare")]
    import_previews: bool,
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
        let portraits = self.portraits.unwrap_or_else(|| self.out.join("portraits"));
        let mut recordings = Recordings {
            history: &history,
            media: &self.media,
            report: if self.prepare {
                Default::default()
            } else {
                crate::media::artist_recordings(&history, &self.media)
            },
            spotify: self
                .import_previews
                .then(crate::spotify::Spotify::new)
                .transpose()?,
            attempted: BTreeSet::new(),
            short: BTreeSet::new(),
        };
        if self.import_previews {
            fs::create_dir_all(&self.media)?;
        }
        if self.window.is_some() {
            return rolling(&mut recordings, &self.out, step, self.prepare, &portraits);
        }
        cumulative(
            &mut recordings,
            &self.out,
            step,
            self.lines,
            self.prepare,
            &portraits,
        )
    }
}

#[derive(serde::Serialize)]
struct Profile<'a> {
    name: &'a str,
    ids: Vec<&'a String>,
    #[serde(skip)]
    file: Option<String>,
}

fn portrait_manifest<'a>(
    out: &Path,
    portraits: &Path,
    prepare: bool,
    profiles: &BTreeMap<&str, indexmap::IndexSet<&'a String>>,
    visible: BTreeMap<&'a str, String>,
) -> Result<BTreeMap<String, Profile<'a>>> {
    let mut manifest = BTreeMap::new();
    for (name, key) in visible {
        let ids: Vec<_> = profiles[name].iter().copied().collect();
        let file = if prepare {
            None
        } else {
            crate::media::find(portraits, &key, ids.iter().copied(), crate::media::IMAGE)
        };
        manifest.insert(key, Profile { name, ids, file });
    }
    fs::create_dir_all(out)?;
    write_json(out.join("profiles.json"), &manifest)?;
    Ok(manifest)
}

struct Recordings<'a> {
    history: &'a History,
    media: &'a Path,
    report: crate::media::Report<'a>,
    spotify: Option<crate::spotify::Spotify>,
    attempted: BTreeSet<&'a str>,
    short: BTreeSet<String>,
}

impl<'a> Recordings<'a> {
    fn write_silent_artists(&self, out: &Path, data: &serde_json::Value) -> Result<()> {
        if self.spotify.is_none() {
            return Ok(());
        }
        let gaps = crate::export::gaps(&out.join("film/cues.csv"), Some(data))?;
        let mut reasons = BTreeMap::new();
        for artist in gaps.silent_artists {
            let status = if self.short.contains(&artist) {
                "short"
            } else {
                "missing"
            };
            reasons.insert(artist, status);
        }
        write_json(out.join("silent-artists.json"), &reasons)
    }

    fn find(&mut self, key: &'a str) -> Result<Option<PathBuf>> {
        let Some(song) = self.report.songs.get_mut(key) else {
            return Ok(None);
        };
        if song.recording.is_none()
            && let Some(client) = &self.spotify
            && self.attempted.insert(key)
        {
            let ids = &self.history.tracks[key].ids;
            client.download(self.media, ids.iter(), true)?;
            song.recording = crate::media::find(self.media, key, ids, crate::media::AUDIO);
        }
        Ok(song.recording.as_ref().map(|name| self.media.join(name)))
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

fn cumulative(
    recordings: &mut Recordings,
    out: &Path,
    step: f64,
    lines: bool,
    prepare: bool,
    portraits: &Path,
) -> Result<()> {
    let history = recordings.history;
    let start = *history.days.keys().next().unwrap();
    let end = *history.days.keys().next_back().unwrap();
    let mut totals = BTreeMap::<&str, Total>::new();
    let mut top = BTreeSet::new();
    let mut rows = Vec::new();
    let mut year_cuts = Vec::new();
    for (index, date) in start.iter_days().take_while(|d| *d <= end).enumerate() {
        if index > 0 && date.ordinal() == 1 {
            year_cuts.push(crate::export::year_cut_frame(index, step));
        }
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
    let leaders = rows.iter().map(|day| day[0].0).collect::<BTreeSet<_>>();
    let visible = leaders
        .into_iter()
        .map(|name| (name, crate::media::artist_key(name)))
        .collect();
    let manifest = portrait_manifest(
        out,
        portraits,
        prepare,
        &crate::media::artist_profiles(history),
        visible,
    )?;
    if prepare {
        return Ok(());
    }
    let mut pictures = BTreeMap::new();
    for profile in manifest.into_values() {
        if let Some(file) = profile.file {
            let assets = out.join("film/assets");
            fs::create_dir_all(&assets)?;
            fs::copy(portraits.join(&file), assets.join(&file))?;
            pictures.insert(ids[profile.name], format!("assets/{file}"));
        }
    }
    let clips = cumulative_music(recordings, step, &rows, &totals)?;
    let mix = Mix {
        history,
        report: &recordings.report,
        media: recordings.media,
        step,
        half_seconds: Some(0.26),
    };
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
    if !audio {
        println!("No local audio. Rendering without sound.");
    }
    let duration = clips.len() as f64 * step;
    let mut data = json!({"window":null,"names":names,"days":days,"date":start,"step":step,"cues":cues,"duration":format!("{duration:.6}").parse::<f64>()?});
    if !year_cuts.is_empty() {
        data["year_cuts"] = json!(year_cuts);
    }
    if lines {
        data["series"] = json!(
            names
                .iter()
                .map(|name| &totals[name].series)
                .collect::<Vec<_>>()
        );
    }
    write_json(out.join("standings.json"), &standings)?;
    write_json(out.join("artists.json"), &data)?;
    recordings.write_silent_artists(out, &data)?;
    view::overall(out, data, &standings, audio, &pictures)?;
    write_csv(
        &out.join("Top-30.csv"),
        &standings[..LIMIT.min(standings.len())],
    )
}

fn cumulative_music<'a>(
    sources: &mut Recordings<'a>,
    step: f64,
    rows: &[Vec<(&str, u64)>],
    totals: &BTreeMap<&str, Total<'a>>,
) -> Result<Vec<AudioDay<'a>>> {
    let start = *sources.history.days.keys().next().unwrap();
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
            let Some(file) = sources.find(key)? else {
                continue;
            };
            if let std::collections::btree_map::Entry::Vacant(slot) = lengths.entry(key) {
                slot.insert(recording_length(&file)?);
            }
            if lengths[key] >= 2. {
                recordings.push((key, song.first_day, lengths[key]));
                if recordings.len() == 18 {
                    break;
                }
            } else {
                sources.short.insert(artist.to_owned());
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
    recordings: &mut Recordings,
    out: &Path,
    step: f64,
    prepare: bool,
    portraits: &Path,
) -> Result<()> {
    use crate::media::{artist_key, artist_profiles};
    use chrono::Days;
    let history = recordings.history;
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
            key = "";
            if let Some(name) = leader {
                let mut songs: Vec<_> = active[name].songs.iter().collect();
                songs.sort_by_key(|(_, s)| s.rank());
                for (&candidate, _) in songs {
                    if recordings.find(candidate)?.is_some() {
                        key = candidate;
                        break;
                    }
                }
            }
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
    let manifest = portrait_manifest(out, portraits, prepare, &profiles, visible)?;
    if prepare {
        return Ok(());
    }
    let mut tracks = BTreeMap::new();
    let mut photos = BTreeMap::new();
    let assets = out.join("film/assets");
    fs::create_dir_all(&assets)?;
    for (key, Profile { name, ids, file }) in manifest {
        let mut extension = String::new();
        if let Some(file) = file {
            use base64::{Engine, engine::general_purpose::STANDARD};
            let path = portraits.join(file);
            let bytes =
                fs::read(&path).with_context(|| format!("Cannot read {}", path.display()))?;
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .context("Missing portrait extension")?;
            extension = format!(".{ext}");
            fs::write(assets.join(format!("{key}{extension}")), &bytes)?;
            let mime = if ext == "jpg" { "jpeg" } else { ext };
            photos.insert(
                key.clone(),
                format!("data:image/{mime};base64,{}", STANDARD.encode(bytes)),
            );
        }
        tracks.insert(
            key,
            json!({"title":name,"artist":name,"isArtist":true,"ids":ids,"film_portrait_ext":extension}),
        );
    }
    let audio = Mix {
        history,
        report: &recordings.report,
        media: recordings.media,
        step,
        half_seconds: None,
    }
    .write(&out.join("film"), &clips, 0)?;
    let charts = json!({"window_days":30,"days_per_sample":1,"ranking":"minutes","weeks":weeks,"tracks":tracks,"step":step,"artist_mode":true});
    write_json(out.join("charts.json"), &charts)?;
    recordings.write_silent_artists(out, &charts)?;
    view::window(out, &charts, &changes, &photos)?;
    let duration = crate::project::duration(step, clips.len())?;
    crate::project::race(
        &out.join("film"),
        &assets,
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
