use super::Charts;
use anyhow::Result;
use indexmap::IndexSet;
use std::{fs, path::Path};

fn script_data(value: impl serde::Serialize) -> Result<String> {
    Ok(serde_json::to_string(&value)?.replace('<', "\\u003c"))
}

pub(super) fn write(
    out: &Path,
    charts: &Charts<'_>,
    winners: &IndexSet<&str>,
    step: u8,
) -> Result<()> {
    let songs: Vec<_> = winners.iter().map(|k| charts.tracks[k]).collect();
    fs::write(
        out.join("links.html"),
        include_str!("links.html").replace("WINNERS_JSON", &script_data(songs)?),
    )?;
    let view = include_str!("songs.html")
        .replace("GSAP_SCRIPT", include_str!("../../gsap.min.js"))
        .replace("RACE_RENDERER", include_str!("../../race.js"))
        .replace("STEP_SECONDS", &(f64::from(step) / 7.0).to_string())
        .replace("CHARTS_JSON", &script_data(charts)?);
    fs::write(out.join("Songs.html"), view)?;
    Ok(())
}
