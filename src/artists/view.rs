use crate::output::script_data;
use anyhow::Result;
use std::{collections::BTreeMap, fs, path::Path};

fn write(out: &Path, title: &str, limit: usize, script: &str) -> Result<()> {
    let html = include_str!("../../artists.html")
        .replace("CHART_TITLE", title)
        .replace("RANK_LIMIT", &limit.to_string())
        .replace("/*DATA*/", script);
    fs::write(out.join(format!("{}.html", title.replace(' ', "-"))), html)?;
    Ok(())
}

pub(super) fn overall(
    out: &Path,
    data: &serde_json::Value,
    standings: &[super::Standing<'_>],
) -> Result<()> {
    let (title, renderer) = if data.get("series").is_some() {
        (
            "All-Time Artists Lines",
            include_str!("../../artist_lines.js"),
        )
    } else {
        ("All-Time Artists", include_str!("../../artists.js"))
    };
    let script = format!(
        "{}\n{}\nconst chartData={};\nconst standings={};\nconst changes=[];",
        include_str!("../../artist_time.js"),
        renderer,
        script_data(data)?,
        script_data(standings)?,
    );
    write(out, title, super::LIMIT, &script)
}

pub(super) fn window(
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
        include_str!("../../race.js"),
        script_data(photos)?,
        script_data(charts)?,
        script_data(changes)?,
    );
    write(out, "30-Day Artists", 10, &script)
}
