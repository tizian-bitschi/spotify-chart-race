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
    path::PathBuf,
};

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
    /// Seconds per week for playback.
    #[arg(long,default_value_t=3,value_parser=clap::value_parser!(u8).range(1..=30))]
    step: u8,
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
        song_view::write(&self.out, &charts, &winners, self.step)?;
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
            let report = crate::media::inspect(&history, &media, &media)?;
            let mix = crate::audio::Mix {
                history: &history,
                media: &media,
                report: &report,
                step: f64::from(self.step) / 7.,
                half_seconds: None,
            };
            let days: Vec<_> = charts
                .weeks
                .iter()
                .map(|day| crate::audio::AudioDay {
                    date: day.date,
                    key: day.rows.first().map_or("", |r| r.k),
                    source_s: None,
                })
                .collect();
            let mut data = serde_json::to_value(&charts)?;
            data["step"] = mix.step.into();
            let emit = |name: &str, first: usize, len: usize, prior: usize| -> Result<()> {
                let range = first..first + len;
                let folder = self.out.join(name);
                let audio = mix.write(&folder, &days[range.clone()], prior)?;
                let duration = format!("{:.8}", mix.step * len as f64).parse()?;
                crate::project::race(&folder, &media, &data, range, duration, 0., audio)
            };
            if matches!(self.mode.as_str(), "preview" | "all") {
                emit(
                    "preview",
                    0,
                    days.len().min(420 / usize::from(self.step)),
                    0,
                )?;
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
