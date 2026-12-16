mod view;

use crate::history::{History, Options, Ranking, read_history};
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
    /// Reserved for local audio previews. Data export does not read media.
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
            return rolling(&history, &self.out, step, self.prepare, &portraits);
        }
        cumulative(&history, &self.out, step, self.lines)
    }
}

#[derive(Default)]
struct Total<'a> {
    ms: u64,
    plays: u64,
    songs: BTreeSet<&'a str>,
    folded: String,
    series: Vec<(usize, u64)>,
}

impl Total<'_> {
    fn sort_key<'a>(&'a self, name: &'a str) -> (Reverse<u64>, Reverse<u64>, &'a str, &'a str) {
        (Reverse(self.ms), Reverse(self.plays), &self.folded, name)
    }
}

type Standing<'a> = (&'a str, u64, u64, usize);

fn cumulative(history: &History, out: &Path, step: f64, lines: bool) -> Result<()> {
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
                total.songs.insert(key);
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
    let duration = (days.len() as f64 + (4. / step).round_ties_even()) * step;
    let mut data = json!({"window":null,"names":names,"days":days,"date":start,"step":step,"cues":[[0,""]],"duration":format!("{duration:.6}").parse::<f64>()?});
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
    view::overall(out, &data, &standings)?;
    write_csv(
        &out.join("Top-30.csv"),
        &standings[..LIMIT.min(standings.len())],
    )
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

#[derive(Default)]
struct WindowTotal<'a> {
    ms: u64,
    plays: u64,
    songs: BTreeMap<&'a str, u64>,
}

fn rolling(
    history: &History,
    out: &Path,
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
    for date in start.iter_days().take_while(|d| *d <= end) {
        let mut touched = BTreeSet::new();
        for day in [date - Days::new(30), date] {
            let Some(scores) = history.days.get(&day) else {
                continue;
            };
            for (key, score) in scores {
                let name = history.tracks[key].artist.as_str();
                touched.insert(name);
                let total = active.entry(name).or_default();
                let song = total.songs.entry(key).or_default();
                if day == date {
                    total.ms = total
                        .ms
                        .checked_add(score.ms)
                        .context("Listening time overflow")?;
                    total.plays += score.plays;
                    *song += score.ms;
                } else {
                    total.ms -= score.ms;
                    total.plays -= score.plays;
                    *song -= score.ms;
                    if *song == 0 {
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
        let mut rows = Vec::new();
        for &(name, ms, n, count) in standings.iter().take(10) {
            let k = visible.entry(name).or_insert_with(|| artist_key(name));
            let sub = match (rows.len(), count) {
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
    let charts = json!({"window_days":30,"days_per_sample":1,"ranking":"minutes","weeks":weeks,"tracks":tracks,"step":step,"artist_mode":true});
    write_json(out.join("charts.json"), &charts)?;
    write_window_view(out, &charts, &changes, &photos)?;
    write_json(out.join("changes.json"), &changes)?;
    write_json(out.join("standings.json"), &standings)?;
    write_csv(
        &out.join("Top-10.csv"),
        &standings[..10.min(standings.len())],
    )
}

fn write_window_view(
    out: &Path,
    charts: &serde_json::Value,
    changes: impl serde::Serialize,
    photos: &BTreeMap<String, String>,
) -> Result<()> {
    let script = format!(
        r#"{}
function artistChart(canvas,data){{return raceChart(canvas,data,photos)}}
const photos={};
const chartData={};
chartData.days=chartData.weeks;
chartData.date=chartData.days[0].date;
chartData.duration=chartData.days.length*chartData.step;
chartData.window=chartData.window_days;
const changes={};
const standings=[];"#,
        include_str!("../race.js"),
        view::script_data(photos)?,
        view::script_data(charts)?,
        view::script_data(changes)?,
    );
    view::write(out, "30-Day Artists", 10, &script)
}
