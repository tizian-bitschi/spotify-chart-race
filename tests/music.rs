mod common;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn play(day: u8, title: &str) -> Value {
    json!({"ts":format!("2024-01-{day:02}T12:00:00Z"),"master_metadata_album_artist_name":"Artist","master_metadata_track_name":title,"ms_played":if title=="Song" {60000} else {120000}})
}

fn run(dir: &Path, history: Vec<Value>) -> String {
    common::write_history(dir.join("input.zip"), &Value::Array(history));
    let result = Command::new(env!("CARGO_BIN_EXE_chart-race"))
        .current_dir(dir)
        .args([
            "songs",
            "input.zip",
            "--mode",
            "full",
            "--step",
            "7",
            "--window",
            "7",
            "--media",
            ".",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::read_to_string(dir.join("race-build/full/cues.csv")).unwrap()
}

const WAV: &str = "race-build/full/assets/mix.wav";
const KEY: &str = "1d3a891bbf5cf055";
const HEADER: &str =
    "\u{FEFF}start_s;end_s;date;key;artist;title;spotify_ids;status;source_s;spotify_url\r\n";

#[test]
fn pause_restarts_at_selected_offset() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("offsets.json"), format!("{{\"{KEY}\":2}}")).unwrap();
    tone(&dir.join(format!("{KEY}.wav")), 220, 20);
    let csv = run(
        dir,
        vec![play(1, "Song"), play(11, "Song"), play(13, "Song")],
    );
    assert_eq!(
        csv,
        format!(
            "{HEADER}0.0;7.0;2024-01-01;{KEY};Artist;Song;;ready;2;\r\n7.0;10.0;2024-01-08;;;;;silence;0;\r\n10.0;13.0;2024-01-11;{KEY};Artist;Song;;ready;2;\r\n"
        )
    );
    let charts: Value =
        serde_json::from_slice(&fs::read(dir.join("race-build/charts.json")).unwrap()).unwrap();
    let empty: Vec<_> = charts["weeks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|day| day["rows"] == json!([]))
        .map(|day| day["date"].as_str().unwrap())
        .collect();
    assert_eq!(empty, ["2024-01-08", "2024-01-09", "2024-01-10"]);
    let audio = read_mix(&dir.join(WAV), 13);
    assert!(audio[7 * 48000..10 * 48000].iter().all(|v| *v == 0));
    pitch(&audio, 1, 340);
    pitch(&audio, 11, 340);
}

fn tone(path: &Path, hz: u32, seconds: u32) {
    assert!(
        Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("aevalsrc=0.1*sin(2*PI*({hz}*t+20*t*t)):d={seconds}")
            ])
            .arg(path)
            .status()
            .unwrap()
            .success()
    );
}
fn read_mix(path: &Path, seconds: u32) -> Vec<i16> {
    let mut wav = hound::WavReader::open(path).unwrap();
    assert_eq!(wav.spec().sample_rate, 48000);
    assert_eq!(wav.spec().channels, 2);
    assert_eq!(wav.duration(), seconds * 48000);
    wav.samples().step_by(2).map(Result::unwrap).collect()
}
fn pitch(audio: &[i16], second: usize, hz: usize) {
    let start = second * 48000 - 24000;
    let count = audio[start..start + 48000]
        .windows(2)
        .filter(|pair| pair[0] <= 0 && pair[1] > 0)
        .count();
    assert!(count.abs_diff(hz) <= 2, "{second}s: {count} Hz");
}

#[test]
fn both_tones_overlap_on_each_side_of_change() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("offsets.json"), r#"{"1d086efa0e4a7476":1}"#).unwrap();
    tone(&dir.join(format!("{KEY}.wav")), 220, 4);
    tone(&dir.join("1d086efa0e4a7476.wav"), 660, 4);
    run(dir, vec![play(1, "Song"), play(2, "Second")]);
    let audio = read_mix(&dir.join(WAV), 2);
    // Both tones cross the boundary at source second one.
    for block in audio[43200..52800].chunks_exact(4800) {
        for hz in [260., 700.] {
            let (mut x, mut y) = (0., 0.);
            for (i, &sample) in block.iter().enumerate() {
                let (s, c) = (std::f64::consts::TAU * hz * i as f64 / 48000.).sin_cos();
                x += s * f64::from(sample);
                y += c * f64::from(sample);
            }
            assert!(x.hypot(y) / 4800. > 300., "{hz} Hz absent");
        }
    }
}

#[test]
fn short_and_missing_preserve_duration_and_remove_stale_mix() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let recording = dir.join(format!("{KEY}.wav"));
    tone(&recording, 220, 1);
    let history = vec![play(1, "Song"), play(3, "Second")];
    let csv = run(dir, history.clone());
    assert!(csv.contains(";short;0;") && csv.contains(";missing;0;"));
    let audio = read_mix(&dir.join(WAV), 3);
    assert!(audio[..48000].iter().any(|v| *v != 0));
    assert!(audio[48000..].iter().all(|v| *v == 0));
    fs::remove_file(recording).unwrap();
    let csv = run(dir, history);
    assert_eq!(csv.matches(";missing;0;").count(), 2);
    assert!(!dir.join(WAV).exists());
}

#[test]
fn uninterrupted_lead_uses_one_cue() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    tone(&dir.join(format!("{KEY}.wav")), 220, 14);
    let csv = run(dir, (1..=12).map(|day| play(day, "Song")).collect());
    assert_eq!(
        csv,
        format!("{HEADER}0.0;12.0;2024-01-01;{KEY};Artist;Song;;ready;0;\r\n")
    );
    let audio = read_mix(&dir.join(WAV), 12);
    assert!(
        audio
            .chunks_exact(4800)
            .all(|block| block.iter().any(|v| *v != 0))
    );
    pitch(&audio, 1, 260);
    pitch(&audio, 11, 660);
}
