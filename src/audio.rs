use crate::{history::History, media::Report, output::Csv};
use anyhow::{Context, Result, ensure};
use chrono::NaiveDate;
use hound::{SampleFormat, WavSpec, WavWriter};
use std::{fs, path::Path, process::Command};

const RATE: usize = 48000;
type Frame = [i16; 2];

pub struct AudioDay<'a> {
    pub date: NaiveDate,
    pub key: &'a str,
    /// An explicit position starts a new cue even for the same recording.
    pub source_s: Option<f64>,
}

pub struct Mix<'a> {
    pub history: &'a History,
    pub report: &'a Report<'a>,
    pub media: &'a Path,
    pub step: f64,
    pub half_seconds: Option<f64>,
}

fn decode(file: &Path, start: f64, duration: f64) -> Result<Vec<Frame>> {
    let result = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-nostdin",
            "-ss",
            &format!("{start:.9}"),
            "-i",
        ])
        .arg(file)
        .args([
            "-t",
            &format!("{duration:.9}"),
            "-vn",
            "-af",
            &format!("atrim=duration={duration:.9},loudnorm=I=-16:TP=-3:LRA=9"),
            "-ac",
            "2",
            "-ar",
            "48000",
            "-f",
            "s16le",
            "-",
        ])
        .output()
        .context("Cannot start ffmpeg")?;
    ensure!(
        result.status.success(),
        "ffmpeg failed for {}: {}",
        file.display(),
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(result
        .stdout
        .chunks_exact(4)
        .map(|p| {
            [
                i16::from_le_bytes([p[0], p[1]]),
                i16::from_le_bytes([p[2], p[3]]),
            ]
        })
        .collect())
}

fn seconds(days: usize, step: f64) -> String {
    let value = days as f64 * step;
    let rounded = format!("{value:.6}").parse::<f64>().unwrap();
    format!("{rounded:?}")
}

fn blend(left: Frame, right: Frame, t: f64) -> Frame {
    let (b, a) = (std::f64::consts::FRAC_PI_2 * t).sin_cos();
    std::array::from_fn(|i| {
        (f64::from(left[i]) * a + f64::from(right[i]) * b).round_ties_even() as i16
    })
}
fn fade(body: &mut [Frame], opening: bool) {
    let n = (RATE * 65 / 100).min(body.len() * 2 / 5);
    for i in 0..n {
        let j = if opening { i } else { body.len() - 1 - i };
        body[j] = blend([0; 2], body[j], (i as f64 + 0.5) / n as f64);
    }
}

#[derive(Default)]
struct Clip {
    body: Vec<Frame>,
    tail: Vec<Frame>,
    size: usize,
}

impl Clip {
    fn transition(&mut self, head: &[Frame], next: &mut [Frame]) {
        let n = self
            .body
            .len()
            .min(self.tail.len())
            .min(head.len())
            .min(next.len());
        if n <= RATE / 20 {
            fade(&mut self.body, false);
            fade(next, true);
            return;
        }
        // Only replace existing frames on either side of the cut.
        let end = self.body.len();
        for i in 0..n {
            let t = (i as f64 + 0.5) / (2 * n) as f64;
            self.body[end - n + i] = blend(self.body[end - n + i], head[head.len() - n + i], t);
            next[i] = blend(self.tail[i], next[i], t + 0.5);
        }
    }
    fn write(self, wav: &mut WavWriter<impl std::io::Write + std::io::Seek>) -> Result<()> {
        for sample in self.body.iter().flatten() {
            wav.write_sample(*sample)?;
        }
        for _ in self.body.len()..self.size {
            wav.write_sample(0i16)?;
            wav.write_sample(0i16)?;
        }
        Ok(())
    }
}

impl Mix<'_> {
    pub fn write(&self, folder: &Path, days: &[AudioDay], prior: usize) -> Result<bool> {
        let assets = folder.join("assets");
        fs::create_dir_all(&assets)?;
        let path = assets.join("mix.wav");
        let mut csv = Csv::create(&folder.join("cues.csv"))?;
        csv.row([
            "start_s",
            "end_s",
            "date",
            "key",
            "artist",
            "title",
            "spotify_ids",
            "status",
            "source_s",
            "spotify_url",
        ])?;
        let frame = |seconds: f64| (seconds * RATE as f64).round_ties_even() as usize;
        let at = |i: usize| frame(i as f64 * self.step);
        let half = frame(self.half_seconds.unwrap_or((self.step * 0.41).min(0.27)));
        let mut missing = std::collections::BTreeMap::new();
        let mut clips = 0;
        let mut writer = None;
        let mut pending = Clip::default();
        let mute_short = std::env::var("CHART_RACE_MUTE_SHORT_PREVIEWS").as_deref() == Ok("1");
        let mut i = 0;
        while i < days.len() {
            let day = &days[i];
            let key = day.key;
            let mut j = i + 1;
            while j < days.len() && days[j].key == key && days[j].source_s.is_none() {
                j += 1;
            }
            let song = self.history.tracks.get(key);
            let media = self.report.songs.get(key);
            let file = media.and_then(|m| m.recording.as_ref());
            let mut start = day
                .source_s
                .unwrap_or_else(|| media.map_or(0., |m| m.start_s));
            if i == 0 {
                start += prior as f64 * self.step;
            }
            let size = at(j) - at(i);
            let before = half.min(frame(start));
            let mut samples = if let Some(file) = file {
                let duration = (j - i) as f64 * self.step + (before + half) as f64 / RATE as f64;
                decode(
                    &self.media.join(file),
                    (start - before as f64 / RATE as f64).max(0.),
                    duration,
                )?
            } else {
                Vec::new()
            };
            let status = if key.is_empty() {
                "silence"
            } else if file.is_none() {
                "missing"
            } else if samples.len().saturating_sub(before) + RATE / 20 < size {
                "short"
            } else {
                "ready"
            };
            if mute_short && status == "short" {
                samples.clear();
            }
            let tail = samples.split_off(samples.len().min(before + size));
            let mut body = samples.split_off(before.min(samples.len()));
            pending.transition(&samples, &mut body);
            if matches!(status, "short" | "missing") {
                let track = song.context("Missing song metadata for audio cue")?;
                missing.insert(
                    key,
                    serde_json::json!({
                        "status": status, "artist": track.artist, "title": track.title
                    }),
                );
            }
            if !body.is_empty() {
                clips += 1;
            }
            if writer.is_none() && !body.is_empty() {
                ensure!(
                    at(days.len()) <= (u32::MAX as usize - 44) / 4,
                    "Mix exceeds WAV size limit"
                );
                let mut wav = WavWriter::create(
                    &path,
                    WavSpec {
                        channels: 2,
                        sample_rate: RATE as u32,
                        bits_per_sample: 16,
                        sample_format: SampleFormat::Int,
                    },
                )?;
                for _ in 0..at(i) * 2 {
                    wav.write_sample(0i16)?;
                }
                writer = Some(wav);
            } else if let Some(wav) = &mut writer {
                pending.write(wav)?;
            }
            pending = Clip { body, tail, size };
            // The first cue includes the previous year's duration, even when zero.
            let source = if i == 0 {
                format!("{start:?}")
            } else {
                start.to_string()
            };
            csv.row([
                seconds(i, self.step).as_str(),
                &seconds(j, self.step),
                &day.date.to_string(),
                key,
                song.map_or("", |s| &s.artist),
                song.map_or("", |s| &s.title),
                &song.map_or(String::new(), |s| s.ids.join(",")),
                status,
                &source,
                song.map_or("", |s| &s.spotify_url),
            ])?;
            i = j;
        }
        csv.finish()?;
        // CSV cells carry spreadsheet protection that is ambiguous for literal apostrophes.
        crate::output::write_json(folder.join("preview-gaps.json"), &missing)?;
        if let Some(mut wav) = writer {
            fade(&mut pending.body, false);
            pending.write(&mut wav)?;
            wav.finalize()?;
        } else if path.is_file() {
            fs::remove_file(path)?;
        }
        println!(
            "{} {} s | {} missing/short tracks | {clips} audio clips",
            folder.display(),
            crate::project::duration(self.step, days.len())?,
            missing.len()
        );
        Ok(clips > 0)
    }
}
