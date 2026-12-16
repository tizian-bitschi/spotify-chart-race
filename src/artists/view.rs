use anyhow::Result;
use std::{fs, path::Path};

pub(super) use crate::output::script_data;

pub(super) fn write(out: &Path, title: &str, limit: usize, script: &str) -> Result<()> {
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
