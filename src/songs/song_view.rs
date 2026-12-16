use super::Charts;
use anyhow::Result;
use indexmap::IndexSet;
use std::{fs, path::Path};

use crate::output::script_data;

pub(super) fn write(
    out: &Path,
    charts: &Charts<'_>,
    winners: &IndexSet<&str>,
    seconds_per_day: f64,
) -> Result<()> {
    let songs: Vec<_> = winners.iter().map(|k| charts.tracks[k]).collect();
    fs::write(
        out.join("links.html"),
        include_str!("links.html").replace("WINNERS_JSON", &script_data(songs)?),
    )?;
    let view = include_str!("songs.html")
        .replace("GSAP_SCRIPT", include_str!("../../gsap.min.js"))
        .replace("RACE_RENDERER", include_str!("../../race.js"))
        .replace("STEP_SECONDS", &seconds_per_day.to_string())
        .replace("CHARTS_JSON", &script_data(charts)?);
    fs::write(out.join("Songs.html"), view)?;
    Ok(())
}
