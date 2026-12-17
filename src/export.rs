use crate::{history::History, media, project};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(clap::Args)]
pub struct Export {
    charts: PathBuf,
    #[arg(long)]
    media: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[command(flatten)]
    timing: crate::songs::SongTiming,
    /// Allow silence where recordings are missing or short.
    #[arg(long)]
    allow_missing: bool,
}

#[derive(Default)]
pub(crate) struct Gaps {
    count: usize,
    pub silent_artists: std::collections::BTreeSet<String>,
}

pub(crate) fn gaps(path: &Path, data: Option<&Value>) -> Result<Gaps> {
    let mut cues = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(path)
        .with_context(|| format!("Fehler beim Lesen von {}", path.display()))?;
    let headers = cues.headers()?.clone();
    let column = |name| {
        headers
            .iter()
            .position(|v| v == name)
            .with_context(|| format!("{name} fehlt in cues.csv"))
    };
    let status = column("status")?;
    let mut gaps = Gaps::default();
    let mut silent = Vec::new();
    for cue in cues.records() {
        let cue = cue?;
        match &cue[status] {
            "missing" | "short" => gaps.count += 1,
            "silence" => silent.push((
                cue[column("start_s")?].parse::<f64>()?,
                cue[column("end_s")?].parse::<f64>()?,
            )),
            _ => {}
        }
    }
    // A single silent cue may span both empty days and leaders without recordings.
    if !silent.is_empty() {
        let scene;
        let data = match data {
            Some(data) => data,
            None => {
                scene = project::scene_data(path.parent().unwrap())?;
                &scene
            }
        };
        let step = data["step"]
            .as_f64()
            .filter(|s| *s > 0.)
            .context("Ungültige Tagesdauer")?;
        let days = data["weeks"]
            .as_array()
            .or_else(|| data["days"].as_array())
            .context("Tagesstände fehlen")?;
        let index = |s: f64| (s / step).round() as usize;
        for (start, end) in silent {
            // Overall charts hold the last day until the end of the film.
            let end = if data["days"].is_array() && data["duration"].as_f64() == Some(end) {
                days.len()
            } else {
                index(end)
            };
            let span = days
                .get(index(start)..end)
                .context("Ungültiger Zeitraum in cues.csv")?;
            let mut leaders = span
                .iter()
                .filter_map(|d| {
                    d.as_array()
                        .or_else(|| d["rows"].as_array())
                        .and_then(|rows| rows.first())
                })
                .peekable();
            if leaders.peek().is_some() {
                gaps.count += 1;
            }
            for leader in leaders {
                let name = if let Some(id) = leader[0].as_u64() {
                    &data["names"][id as usize]
                } else if let Some(key) = leader["k"].as_str() {
                    &data["tracks"][key]["artist"]
                } else {
                    continue;
                };
                if let Some(name) = name.as_str() {
                    gaps.silent_artists.insert(name.to_owned());
                }
            }
        }
    }
    Ok(gaps)
}

fn master(folder: &Path, media: &Path, data: &Value) -> Result<()> {
    let history = History {
        tracks: serde_json::from_value(data["tracks"].clone())?,
        ..Default::default()
    };
    let project = crate::songs::SongProject::new(&history, media, data)?;
    project.write(folder, 0..project.days.len(), 0)
}

// Assign frames to calendar years by their start time.
pub(crate) fn year_cut_frame(days: usize, step: f64) -> u64 {
    (days as f64 * 30. * step - 1e-8).ceil() as u64
}

impl Export {
    fn load(&self) -> Result<(Value, bool, f64)> {
        let text = fs::read_to_string(&self.charts)?;
        let mut data: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
        ensure!(
            data["weeks"].as_array().is_some_and(|d| !d.is_empty())
                && data["days_per_sample"] == 1
                && matches!(data["window_days"].as_u64(), Some(7 | 30)),
            "Tagesstände aus charts.json erforderlich"
        );
        let tracks = data["tracks"].as_object().context("Tracks fehlen")?;
        for (key, t) in tracks {
            ensure!(
                media::valid_key(key)
                    && t["ids"].as_array().is_some_and(|ids| ids
                        .iter()
                        .all(|id| id.as_str().is_some_and(crate::spotify::valid_id))),
                "Invalid track key or ID"
            );
        }
        let artist = data["artist_mode"]
            .as_bool()
            .unwrap_or_else(|| tracks.values().any(|t| t["isArtist"] == true));
        data["artist_mode"] = json!(artist);
        if artist {
            data["ranking"] = json!("minutes");
        } else {
            if data["ranking"].is_null() {
                data["ranking"] = json!("plays");
            }
            data["step"] = self.timing.seconds_per_day().into();
        }
        let step = data["step"]
            .as_f64()
            .filter(|s| *s >= 1. / 30. && *s <= 30.)
            .context("Ungültige Tagesdauer")?;
        Ok((data, artist, step))
    }

    pub fn run(self) -> Result<()> {
        let (data, artist, step) = self.load()?;
        let out = std::path::absolute(self.out)?;
        fs::create_dir_all(out.parent().context("Ungültiger Ausgabeordner")?)?;
        fs::create_dir(&out)
            .with_context(|| format!("Neuer Ausgabeordner erforderlich: {}", out.display()))?;
        let base = out.join("build");
        fs::create_dir(&base)?;
        let mut report = fs::File::create(out.join("Fortschritt.txt"))?;
        let started = std::time::Instant::now();
        let mut update = |msg: &str| -> Result<()> {
            println!("{msg}");
            writeln!(report, "{:>6} s  {msg}", started.elapsed().as_secs())?;
            Ok(())
        };
        let (film, media) = if artist {
            let film = self.charts.parent().unwrap().join("film");
            ensure!(
                film.join("cues.csv").is_file(),
                "Artist-Film zuerst mit artists --window 30 erstellen."
            );
            update("Artist-Profilbilder und Tonspur werden aus dem Filmprojekt übernommen.")?;
            (film.clone(), film.join("assets"))
        } else {
            update("Tonspur wird gemischt.")?;
            let film = base.join("master");
            master(&film, &self.media, &data)?;
            (film, self.media)
        };
        let cues = out.join("Musikeinsaetze.csv");
        fs::copy(film.join("cues.csv"), &cues)?;
        let bad = gaps(&cues, Some(&data))?.count;
        update(&format!(
            "Tonspur fertig. {bad} fehlende oder zu kurze Ausschnitte. Details in Musikeinsaetze.csv."
        ))?;
        let wav = film.join("assets/mix.wav");
        ensure!(wav.is_file(), "Tonspur fehlt");
        ensure!(
            bad == 0 || self.allow_missing,
            "Fehlende oder kurze Aufnahmen. Siehe Musikeinsaetze.csv."
        );
        let days = data["weeks"].as_array().unwrap();
        let mut list = String::new();
        let mut first = 0;
        let mut frame = 0u64;
        let mut previous = 0;
        for group in days.chunk_by(|a, b| a["year"] == b["year"]) {
            let year = group[0]["year"].as_u64().context("Jahr fehlt")?;
            ensure!(
                (1000..=9999).contains(&year) && year > previous,
                "Ungültige Jahresfolge"
            );
            previous = year;
            let end = first + group.len();
            let next = if end == days.len() {
                let boundary = end as f64 * 30. * step;
                (boundary.round_ties_even() as u64).max(frame + 1)
            } else {
                year_cut_frame(end, step)
            };
            let duration = (next - frame) as f64 / 30.;
            let offset = frame as f64 / 30.;
            let job = base.join(year.to_string());
            let start = first.saturating_sub(4);
            project::race(
                &job,
                &media,
                &data,
                start..(end + 4).min(days.len()),
                duration,
                offset - start as f64 * step,
                false,
            )?;
            update(&format!("{year} wird gerendert."))?;
            let video = base.join(format!("video{year}.mp4"));
            render(&job, &video, duration, false, |pct| {
                update(&format!("{year} · {pct} %"))
            })?;
            // Container durations round to milliseconds. Use frame boundaries
            // so concat preserves exactly 30 fps across year changes.
            list.push_str(&format!("file 'video{year}.mp4'\nduration {duration:.6}\n"));
            mux(
                &video,
                &wav,
                Some(offset),
                duration,
                &out.join(format!("{year}.mp4")),
            )?;
            update(&format!("{year}.mp4 ist fertig und geprüft."))?;
            first = end;
            frame = next;
        }
        update("Jahresabschnitte werden mit der durchgehenden Tonspur verbunden.")?;
        let concat = base.join("list.txt");
        fs::write(&concat, list)?;
        let final_path = out.join(format!("Chart-Race-{}-{previous}.mp4", days[0]["year"]));
        mux(&concat, &wav, None, days.len() as f64 * step, &final_path)?;
        update(&format!(
            "Fertig. Gesamtfilm und Jahresvideos geprüft. Fehlende oder zu kurze Musikeinsätze: {bad}."
        ))
    }
}

fn run(command: &mut Command) -> Result<()> {
    let name = command.get_program().to_string_lossy().into_owned();
    ensure!(
        command
            .status()
            .with_context(|| format!("{name} nicht gestartet"))?
            .success(),
        "{name} fehlgeschlagen"
    );
    Ok(())
}

fn hyperframes(project: &Path) -> Result<Command> {
    let mut cmd = if cfg!(windows) {
        let script = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join("node_modules/hyperframes/bin/hyperframes.mjs"))
            .find(|file| file.is_file())
            .context("HyperFrames CLI fehlt. npm install -g hyperframes")?;
        let mut node = Command::new("node");
        node.arg(script);
        let chrome = Path::new(r"C:\Program Files\Google\Chrome\Application\chrome.exe");
        if chrome.is_file() && std::env::var_os("HYPERFRAMES_BROWSER_PATH").is_none() {
            node.env("HYPERFRAMES_BROWSER_PATH", chrome);
        }
        node
    } else {
        Command::new("hyperframes")
    };
    cmd.current_dir(project)
        .env("HYPERFRAMES_NO_TELEMETRY", "1")
        .env("DO_NOT_TRACK", "1")
        .env("HYPERFRAMES_NO_UPDATE_CHECK", "1");
    Ok(cmd)
}

fn verify(path: &Path, duration: f64, audio: bool) -> Result<()> {
    let output = Command::new("ffprobe")
        .args(["-v", "error", "-show_streams", "-of", "json"])
        .arg(path)
        .output()
        .context("ffprobe nicht gestartet")?;
    ensure!(
        output.status.success(),
        "ffprobe: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let info: Value = serde_json::from_slice(&output.stdout)?;
    let streams = info["streams"].as_array().context("Streams fehlen")?;
    let matches = |s: &Value, delta: f64| {
        s["duration"]
            .as_str()
            .and_then(|d| d.parse::<f64>().ok())
            .is_some_and(|d| (d - duration).abs() < delta)
    };
    ensure!(
        streams.iter().any(|s| s["codec_type"] == "video"
            && s["width"] == 1080
            && s["height"] == 1920
            && s["avg_frame_rate"] == "30/1"
            && matches(s, 0.12)),
        "Video-Prüfung fehlgeschlagen: {}",
        path.display()
    );
    ensure!(
        !audio
            || streams
                .iter()
                .any(|s| s["codec_type"] == "audio" && matches(s, 0.15)),
        "Ton-Prüfung fehlgeschlagen: {}",
        path.display()
    );
    Ok(())
}

pub fn split_overall(root: &Path) -> Result<()> {
    use chrono::{Datelike, NaiveDate};
    #[derive(serde::Deserialize)]
    struct Timeline {
        date: NaiveDate,
        #[serde(default)]
        year_cuts: Vec<u64>,
        duration: f64,
    }

    let timeline: Timeline = serde_json::from_reader(fs::File::open(root.join("artists.json"))?)?;
    let full = root.join("full.mp4");
    let films = root.join("films");
    fs::create_dir(&films)?;
    let first_year = timeline.date.year();
    if timeline.year_cuts.is_empty() {
        verify(&full, timeline.duration, true)?;
        fs::hard_link(full, films.join(format!("{first_year}.mp4")))?;
        return Ok(());
    }

    let staging = tempfile::tempdir_in(root)?;
    let mut start = 0.;
    // The full duration includes the final standings in the last year.
    let ends = timeline
        .year_cuts
        .into_iter()
        .map(|frame| frame as f64 / 30.)
        .chain([timeline.duration]);
    for (year, end) in (first_year..).zip(ends) {
        let duration = end - start;
        ensure!(duration > 0., "Ungültige Jahresgrenze für {year}");
        let file = format!("{year}.mp4");
        let temp = staging.path().join(&file);
        run(Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-ss"])
            .arg(start.to_string())
            .arg("-i")
            .arg(&full)
            .arg("-t")
            .arg(duration.to_string())
            .args(["-c:v", "libx264", "-c:a", "aac"])
            .arg(&temp))?;
        verify(&temp, duration, true)?;
        publish(temp, &films.join(file))?;
        start = end;
    }
    Ok(())
}

fn publish(temp: PathBuf, destination: &Path) -> Result<()> {
    // All staged files live on the same volume as their destination.
    tempfile::TempPath::try_from_path(temp)?
        .persist_noclobber(destination)
        .map_err(|e| e.error)
        .with_context(|| {
            if destination.exists() {
                format!("Ausgabe existiert bereits: {}", destination.display())
            } else {
                format!("Ausgabe fehlgeschlagen: {}", destination.display())
            }
        })
}

fn capture(cmd: &mut Command, progress: &mut impl FnMut(u64) -> Result<()>) -> Result<()> {
    let mut child = cmd
        .stdout(Stdio::piped())
        .spawn()
        .context("HyperFrames nicht gestartet")?;
    let stdout = child.stdout.take().unwrap();
    let mut last = None;
    let read = (|| -> Result<()> {
        for line in BufReader::new(stdout).split(b'\n') {
            let bytes = line?;
            let line = String::from_utf8_lossy(&bytes);
            println!("{line}");
            let Some(json) = line.strip_prefix("@hf-progress ") else {
                continue;
            };
            let Ok(event) = serde_json::from_str::<Value>(json) else {
                continue;
            };
            if let Some(pct) = event["pct"].as_u64().filter(|n| *n <= 100)
                && last.is_none_or(|bucket| pct / 10 > bucket)
            {
                progress(pct)?;
                last = Some(pct / 10);
            }
        }
        Ok(())
    })();
    if read.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    read?;
    ensure!(status.success(), "HyperFrames render fehlgeschlagen");
    Ok(())
}
fn render(
    project: &Path,
    destination: &Path,
    duration: f64,
    audio: bool,
    mut progress: impl FnMut(u64) -> Result<()>,
) -> Result<()> {
    let mut cmd = hyperframes(project)?;
    let dir = destination.parent().unwrap();
    let staging = tempfile::Builder::new().prefix("capture").tempdir_in(dir)?;
    let temp = staging.path().join("capture.mp4");
    cmd.args([
        "render",
        "--fps",
        "30",
        "--quality",
        "standard",
        "--workers",
        "1",
        "--output",
    ])
    .arg(&temp);
    for attempt in 0..2 {
        if attempt > 0 && temp.exists() {
            fs::remove_file(&temp)?;
        }
        match capture(&mut cmd, &mut progress).and_then(|_| verify(&temp, duration, audio)) {
            Ok(()) => {
                return publish(temp, destination);
            }
            Err(err) if attempt == 0 => eprintln!("{err}. Neuer Versuch."),
            Err(err) => return Err(err),
        }
    }
    unreachable!()
}

fn mux(
    video: &Path,
    wav: &Path,
    start: Option<f64>,
    duration: f64,
    destination: &Path,
) -> Result<()> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-v", "error"]);
    if let Some(offset) = start {
        cmd.arg("-i").arg(video).arg("-ss").arg(offset.to_string());
    } else {
        // FFmpeg resolves concat entries as URLs. A # in the list path
        // truncates the base directory when resolving the relative clips.
        cmd.current_dir(video.parent().context("Ordner der Videoliste fehlt")?)
            .args(["-f", "concat", "-safe", "1", "-i"])
            .arg(video.file_name().context("Name der Videoliste fehlt")?);
    }
    cmd.arg("-i").arg(std::path::absolute(wav)?);
    if start.is_some() {
        cmd.arg("-t").arg(duration.to_string());
    }
    let temp = video.with_extension("mux.mp4");
    run(cmd
        .args([
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "224k",
            "-movflags",
            "+faststart",
        ])
        .arg(&temp))?;
    verify(&temp, duration, true)?;
    publish(temp, destination)
}

#[derive(clap::Args)]
pub struct Render {
    folder: PathBuf,
    /// Allow silence where recordings are missing or short.
    #[arg(long)]
    allow_missing: bool,
}

impl Render {
    pub fn run(self) -> Result<()> {
        let root = std::path::absolute(self.folder)?;
        let mut jobs = Vec::new();
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !entry.file_type()?.is_dir()
                || !(name == "full" || name.len() == 4 && name.bytes().all(|b| b.is_ascii_digit()))
            {
                continue;
            }
            let job = entry.path();
            let target = root.join(format!("{name}.mp4"));
            ensure!(
                gaps(&job.join("cues.csv"), None)?.count == 0 || self.allow_missing,
                "Fehlende oder zu kurze Audiodateien in {name}. Siehe cues.csv."
            );
            ensure!(
                !target.try_exists()?,
                "Ausgabe existiert bereits: {name}.mp4"
            );
            let index = fs::read_to_string(job.join("index.html"))?;
            let duration = index
                .split_once("data-duration=\"")
                .and_then(|(_, v)| v.split_once('"'))
                .context("Projektdauer fehlt")?
                .0
                .parse::<f64>()?;
            jobs.push((job, target, duration, index.contains("<audio")));
        }
        ensure!(
            !jobs.is_empty(),
            "Keine Jahres- oder Gesamtprojekte gefunden."
        );
        jobs.sort_by(|a, b| a.0.cmp(&b.0));
        for (job, target, duration, audio) in jobs {
            println!("Prüfe {}", job.display());
            run(hyperframes(&job)?.arg("check")).context("HyperFrames check fehlgeschlagen")?;
            render(&job, &target, duration, audio, |_| Ok(()))?;
            println!("{} ist fertig und geprüft.", target.display());
        }
        Ok(())
    }
}
