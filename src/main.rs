use chart_race::history::Options;
use clap::Parser;
use std::path::PathBuf;

/// Evaluate Spotify Extended Streaming History locally.
#[derive(Parser)]
enum Cli {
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
    let Cli::History { zip, options, json } = Cli::parse();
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
