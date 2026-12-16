mod song_view;

use crate::{
    history::{History, Options, Ranking, Song, read_history},
    output::Csv,
};
use anyhow::{Context, Result};
use chrono::{Datelike, Days, NaiveDate};
use clap::Args;
use indexmap::IndexSet;
use serde::Serialize;
use std::{
    cmp::Reverse,
    collections::BTreeMap,
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

#[derive(Args)]
pub(crate) struct SongTiming {
    /// Seconds per week for songs. Artists retain the original timing.
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=30))]
    step: u8,
}

impl SongTiming {
    pub(crate) fn seconds_per_day(&self) -> f64 {
        f64::from(self.step) / 7.0
    }

    fn preview_days(&self) -> usize {
        60 * 7 / usize::from(self.step)
    }
}

#[derive(Args)]
pub struct Songs {
    zip: PathBuf,
    #[command(flatten)]
    options: Options,
    #[arg(long, default_value = "race-build")]
    out: PathBuf,
    /// Local media directory (unused in data mode).
    #[arg(long)]
    media: Option<PathBuf>,
    #[arg(long,default_value="preview",value_parser=["data","full","preview","years","all"])]
    mode: String,
    #[command(flatten)]
    timing: SongTiming,
    /// Trailing calendar days, including the current day.
    #[arg(long,default_value_t=30,value_parser=parse_window)]
    window: u64,
}

fn parse_window(value: &str) -> Result<u64, &'static str> {
    match value {
        "7" => Ok(7),
        "30" => Ok(30),
        _ => Err("Choose 7 or 30 days"),
    }
}

#[derive(Serialize, Default)]
struct Row<'a> {
    k: &'a str,
    n: u64,
    ms: u64,
}
#[derive(Serialize)]
struct Day<'a> {
    date: NaiveDate,
    year: i32,
    week: u32,
    rows: Vec<Row<'a>>,
}
#[derive(Serialize)]
struct Charts<'a> {
    ranking: Ranking,
    cap_minutes: Option<u32>,
    window_days: u64,
    days_per_sample: u8,
    weeks: Vec<Day<'a>>,
    tracks: BTreeMap<&'a str, &'a Song>,
}

impl Songs {
    fn charts<'a>(&self, history: &'a History) -> Result<Charts<'a>> {
        let mut weeks = Vec::new();
        let mut tracks = BTreeMap::new();
        let first = *history.days.keys().next().unwrap();
        let last = *history.days.keys().next_back().unwrap();
        for date in first.iter_days().take_while(|day| *day <= last) {
            let start = date - Days::new(self.window - 1);
            let mut totals = BTreeMap::new();
            for (_, day) in history.days.range(start..=date) {
                for (k, score) in day {
                    let row = totals.entry(k).or_insert(Row {
                        k,
                        ..Default::default()
                    });
                    row.n += score.plays;
                    row.ms = row
                        .ms
                        .checked_add(score.ms)
                        .context("Listening time overflow")?;
                }
            }
            let mut rows: Vec<_> = totals.into_values().collect();
            rows.sort_unstable_by_key(|r| match self.options.ranking {
                Ranking::Minutes => (Reverse(r.ms), Reverse(r.n), r.k),
                Ranking::Plays => (Reverse(r.n), Reverse(r.ms), r.k),
            });
            rows.truncate(10);
            for row in &rows {
                tracks.insert(row.k, &history.tracks[row.k]);
            }
            weeks.push(Day {
                date,
                year: date.year(),
                week: date.iso_week().week(),
                rows,
            });
        }
        Ok(Charts {
            ranking: self.options.ranking,
            cap_minutes: self.options.cap_minutes,
            window_days: self.window,
            days_per_sample: 1,
            weeks,
            tracks,
        })
    }

    pub fn run(self) -> Result<()> {
        let history = read_history(&self.zip, &self.options)?;
        let charts = self.charts(&history)?;
        fs::create_dir_all(&self.out)?;
        let mut file = BufWriter::new(fs::File::create(self.out.join("charts.json"))?);
        serde_json::to_writer(&mut file, &charts)?;
        file.flush()?;
        let winners: IndexSet<_> = charts
            .weeks
            .iter()
            .filter_map(|day| day.rows.first().map(|r| r.k))
            .collect();
        let mut csv = Csv::create(&self.out.join("winners.csv"))?;
        csv.row([
            "key",
            "artist",
            "title",
            "album",
            "spotify_ids",
            "spotify_url",
        ])?;
        for &k in &winners {
            let song = charts.tracks[k];
            csv.row([
                k,
                &song.artist,
                &song.title,
                &song.album,
                &song.ids.join(","),
                &song.spotify_url,
            ])?;
        }
        let seconds_per_day = self.timing.seconds_per_day();
        song_view::write(&self.out, &charts, &winners, seconds_per_day)?;
        csv.finish()?;
        let empty = charts
            .weeks
            .iter()
            .filter(|day| day.rows.is_empty())
            .count();
        println!(
            "{} days, {} winners, {empty} empty days",
            charts.weeks.len(),
            winners.len()
        );
        if self.mode != "data" {
            let media = self.media.unwrap_or_else(|| PathBuf::from("media"));

            let mut data = serde_json::to_value(&charts)?;
            data["step"] = seconds_per_day.into();
            let project = SongProject::new(&history, &media, &data)?;
            let days = &project.days;
            let emit = |name: &str, first: usize, len: usize, prior: usize| {
                project.write(&self.out.join(name), first..first + len, prior)
            };
            if matches!(self.mode.as_str(), "preview" | "all") {
                emit("preview", 0, days.len().min(self.timing.preview_days()), 0)?;
            }
            if matches!(self.mode.as_str(), "full" | "all") {
                emit("full", 0, days.len(), 0)?;
            }
            if matches!(self.mode.as_str(), "years" | "all") {
                let mut first = 0;
                for year in days.chunk_by(|a, b| a.date.year() == b.date.year()) {
                    let prior = days[..first]
                        .iter()
                        .rev()
                        .take_while(|d| d.key == year[0].key)
                        .count();
                    emit(&year[0].date.year().to_string(), first, year.len(), prior)?;
                    first += year.len();
                }
            }
        }
        Ok(())
    }
}

pub(crate) struct SongProject<'a> {
    history: &'a History,
    media: &'a Path,
    data: &'a serde_json::Value,
    report: crate::media::Report<'a>,
    pub days: Vec<crate::audio::AudioDay<'a>>,
}

impl<'a> SongProject<'a> {
    pub fn new(history: &'a History, media: &'a Path, data: &'a serde_json::Value) -> Result<Self> {
        let report = crate::media::song_recordings(history, media)?;
        let mut days = Vec::new();
        let mut previous = None;
        for day in data["weeks"].as_array().context("Missing weeks")? {
            let key = day["rows"][0]["k"].as_str().unwrap_or_default();
            let source_s = if day["cue_start"] == true {
                Some(
                    day["source_s"]
                        .as_f64()
                        .unwrap_or_else(|| report.songs.get(key).map_or(0., |m| m.start_s)),
                )
            } else if previous != Some(key) {
                day["source_s"].as_f64()
            } else {
                None
            };
            days.push(crate::audio::AudioDay {
                date: serde_json::from_value(day["date"].clone())?,
                key,
                source_s,
            });
            previous = Some(key);
        }
        Ok(Self {
            history,
            media,
            data,
            report,
            days,
        })
    }

    pub fn write(&self, folder: &Path, range: std::ops::Range<usize>, prior: usize) -> Result<()> {
        let step = self.data["step"].as_f64().context("Missing step")?;
        let mix = crate::audio::Mix {
            history: self.history,
            media: self.media,
            report: &self.report,
            step,
            half_seconds: None,
        };
        let audio = mix.write(folder, &self.days[range.clone()], prior)?;
        let duration = crate::project::duration(step, range.len())?;
        crate::project::race(folder, self.media, self.data, range, duration, 0., audio)
    }
}
