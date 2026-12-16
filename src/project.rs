use crate::{media, output::script_data};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{fs, ops::Range, path::Path};

// script_data escapes '<', so titles cannot be mistaken for this marker.
const SCENE_DATA: &str = "/*<chart-race-data>*/";

pub(crate) fn scene_data(folder: &Path) -> Result<Value> {
    let scene = fs::read_to_string(folder.join("compositions/race.html"))?;
    let (_, json) = scene
        .split_once(SCENE_DATA)
        .or_else(|| scene.split_once("getElementById('board'),"))
        .context("Tagesstände fehlen im Filmprojekt")?;
    Ok(serde_json::Deserializer::from_str(json.trim_start())
        .into_iter()
        .next()
        .context("Leere Projektdaten")??)
}

pub(crate) fn duration(step: f64, days: usize) -> Result<f64> {
    Ok(format!("{:.8}", step * days as f64).parse()?)
}

pub(crate) fn write(
    folder: &Path,
    title: &str,
    duration: f64,
    audio: bool,
    renderer: &str,
    data: &Value,
) -> Result<()> {
    ensure!(
        duration.is_finite() && duration > 0.,
        "Invalid project duration"
    );
    fs::create_dir_all(folder.join("compositions"))?;
    fs::create_dir_all(folder.join("assets"))?;
    fs::write(
        folder.join("assets/gsap.min.js"),
        include_bytes!("../gsap.min.js"),
    )?;
    let tag = if audio {
        format!(
            r#"<audio id="music" class="clip" data-start="0" data-duration="{duration}" data-track-index="1" src="assets/mix.wav"></audio>"#
        )
    } else {
        String::new()
    };
    let index = include_str!("../index.html")
        .replace("Weekly Top 10", title)
        .replace("DURATION", &duration.to_string())
        .replace("AUDIO_TAG", &tag);
    let scene = include_str!("../scene.html")
        .replace("DURATION", &duration.to_string())
        .replace("RACE_RENDERER", renderer)
        .replace("RACE_JSON", &format!("{SCENE_DATA}{}", script_data(data)?));
    fs::write(folder.join("index.html"), index)?;
    fs::write(folder.join("compositions/race.html"), scene)?;
    fs::write(
        folder.join("hyperframes.json"),
        r#"{"authoringSkill":"hyperframes"}"#,
    )?;
    Ok(())
}

pub fn race(
    folder: &Path,
    media: &Path,
    charts: &Value,
    range: Range<usize>,
    duration: f64,
    offset_seconds: f64,
    audio: bool,
) -> Result<()> {
    let weeks = charts["weeks"]
        .as_array()
        .and_then(|days| days.get(range))
        .context("Invalid project dates")?;
    let assets = folder.join("assets");
    fs::create_dir_all(&assets)?;
    let mut tracks = serde_json::Map::new();
    for day in weeks {
        for row in day["rows"].as_array().context("Missing rows")? {
            let key = row["k"].as_str().context("Missing track key")?;
            if !tracks.contains_key(key) {
                let mut track = charts["tracks"][key]
                    .as_object()
                    .context("Missing track")?
                    .clone();
                track.remove("cover");
                if let Some(name) = picture(media, key, &track)? {
                    let ext = Path::new(&name).extension().unwrap().to_str().unwrap();
                    let dst = format!("{key}.{ext}");
                    let source = media.join(name);
                    let destination = assets.join(&dst);
                    if source != destination {
                        fs::copy(source, destination)?;
                    }
                    track.insert("cover".into(), json!(format!("assets/{dst}")));
                }
                tracks.insert(key.to_owned(), Value::Object(track));
            }
        }
    }
    let data = json!({
        "weeks": weeks,
        "tracks": tracks,
        "window_days": charts["window_days"],
        "step": charts["step"],
        "days_per_sample": 1,
        "ranking": charts["ranking"],
        "artist_mode": charts["artist_mode"].as_bool().unwrap_or(false),
        "offset_seconds": offset_seconds
    });
    write(
        folder,
        "Weekly Top 10",
        duration,
        audio,
        include_str!("../race.js"),
        &data,
    )
}

fn picture(
    media: &Path,
    key: &str,
    track: &serde_json::Map<String, Value>,
) -> Result<Option<String>> {
    let valid = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    };
    ensure!(valid(key), "Invalid track key");
    if let Some(ext) = track.get("film_portrait_ext") {
        let ext = ext.as_str().context("Invalid film portrait")?;
        if ext.is_empty() {
            return Ok(None);
        }
        ensure!(
            media::valid_key(key)
                && ext
                    .strip_prefix('.')
                    .is_some_and(|x| media::IMAGE.contains(&x)),
            "Invalid film portrait"
        );
        return Ok(Some(format!("{key}{ext}")));
    }
    let ids: Vec<String> = track
        .get("ids")
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()?
        .unwrap_or_default();
    Ok(media::find(
        media,
        key,
        ids.iter().filter(|id| crate::spotify::valid_id(id)),
        media::IMAGE,
    ))
}
