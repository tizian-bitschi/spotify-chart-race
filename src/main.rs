use chart_race::history::Options;
use clap::Parser;
use std::path::PathBuf;

/// Evaluate Spotify Extended Streaming History locally.
#[derive(Parser)]
enum Cli {
    /// List accepted values for --zone, one per line.
    TimeZones,
    /// Check and render existing YYYY and full projects.
    Render(chart_race::export::Render),
    /// Export annual films and one continuous film from charts.json.
    Export(chart_race::export::Export),
    /// Import public previews and covers for selected chart weeks.
    SpotifyImport(chart_race::spotify::Import),
    /// Fetch artist portraits using profiles.json.
    #[command(visible_alias = "portraits")]
    ArtistPhotos(chart_race::spotify::Photos),
    /// Download a public track preview.
    Preview(chart_race::spotify::Single),
    /// Download a public album or track cover.
    Cover(chart_race::spotify::Single),
    /// Report local recordings, cover images, portraits and start positions as JSON.
    Media {
        zip: PathBuf,
        #[command(flatten)]
        options: Options,
        #[arg(long, default_value = "media")]
        media: PathBuf,
        #[arg(long, default_value = "portraits")]
        portraits: PathBuf,
    },
    /// Rank album artists by cumulative listening time.
    Artists(chart_race::artists::Command),
    /// Write daily song charts and winners.
    Songs(chart_race::songs::Songs),
    /// Show the date range and number of qualifying plays.
    History {
        zip: PathBuf,
        #[command(flatten)]
        options: Options,
        /// Include daily scores and song metadata as JSON.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> anyhow::Result<()> {
    match Cli::parse() {
        Cli::TimeZones => {
            for zone in chrono_tz::TZ_VARIANTS {
                println!("{zone}");
            }
            Ok(())
        }
        Cli::Render(args) => args.run(),
        Cli::Export(args) => args.run(),
        Cli::SpotifyImport(args) => args.run(),
        Cli::ArtistPhotos(args) => args.run(),
        Cli::Preview(args) => args.preview(),
        Cli::Cover(args) => args.run(),
        Cli::Media {
            zip,
            options,
            media,
            portraits,
        } => {
            let history = chart_race::history::read_history(&zip, &options)?;
            let report = chart_race::media::inspect(&history, &media, &portraits)?;
            serde_json::to_writer(std::io::stdout().lock(), &report)?;
            Ok(())
        }
        Cli::Artists(command) => command.run(),
        Cli::Songs(args) => args.run(),
        Cli::History { zip, options, json } => history(zip, options, json),
    }
}
fn history(zip: PathBuf, options: Options, json: bool) -> anyhow::Result<()> {
    let history = chart_race::history::read_history(&zip, &options)?;
    if json {
        serde_json::to_writer(std::io::stdout().lock(), &history)?;
    } else {
        let days = &history.days;
        let first = days.keys().next().unwrap();
        let last = days.keys().next_back().unwrap();
        let count: u64 = days
            .values()
            .flat_map(|day| day.values())
            .map(|score| score.plays)
            .sum();
        println!("{first} to {last}: {count} qualifying plays");
    }
    Ok(())
}
