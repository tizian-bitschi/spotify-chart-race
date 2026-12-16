use crate::history::{History, Options, Ranking, read_history};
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
    #[arg(long, default_value_t = 0.06)]
    seconds_per_day: f64,
}

impl Command {
    pub fn run(self) -> Result<()> {
        let step = self.seconds_per_day;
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
    fs::write(
        out.join("standings.json"),
        serde_json::to_string(&standings)?.replace('<', "\\u003c"),
    )?;
    fs::write(
        out.join("artists.json"),
        data.to_string().replace('<', "\\u003c"),
    )?;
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
