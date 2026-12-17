mod common;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn wiedergabe(day: u8, title: &str) -> Value {
    json!({"ts":format!("2024-01-{day:02}T12:00:00Z"),"master_metadata_album_artist_name":"Artist","master_metadata_track_name":title,"ms_played":if title=="Song" {60000} else {120000}})
}

fn run(dir: &Path, history: Vec<Value>) -> String {
    run_mode(dir, history, "full");
    fs::read_to_string(dir.join("race-build/full/cues.csv")).unwrap()
}

fn run_mode(dir: &Path, history: Vec<Value>, mode: &str) -> String {
    common::write_history(dir.join("input.zip"), &Value::Array(history));
    let result = Command::new(env!("CARGO_BIN_EXE_chart-race"))
        .current_dir(dir)
        .args([
            "songs",
            "input.zip",
            "--mode",
            mode,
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
    String::from_utf8(result.stdout).unwrap()
}

const WAV: &str = "race-build/full/assets/mix.wav";
const KEY: &str = "1d3a891bbf5cf055";
const HEADER: &str =
    "\u{FEFF}start_s;end_s;date;key;artist;title;spotify_ids;status;source_s;spotify_url\r\n";

#[test]
fn preview_gaps_keep_original_names_while_csv_protects_cells() {
    let tmp = tempfile::tempdir().unwrap();
    let mut play = wiedergabe(1, "'=Song");
    play["master_metadata_album_artist_name"] = json!("+44");
    let csv = run(tmp.path(), vec![play]);
    assert!(csv.contains(";'+44;'=Song;;missing;"));
    let gaps: Value = serde_json::from_slice(
        &fs::read(tmp.path().join("race-build/full/preview-gaps.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        gaps.as_object().unwrap().values().collect::<Vec<_>>(),
        [&json!({"artist":"+44","title":"'=Song","status":"missing"})]
    );
}

#[test]
fn pause_restarts_at_selected_offset() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("offsets.json"), format!("{{\"{KEY}\":2}}")).unwrap();
    tone(&dir.join(format!("{KEY}.wav")), 220, 20);
    let csv = run(
        dir,
        vec![
            wiedergabe(1, "Song"),
            wiedergabe(11, "Song"),
            wiedergabe(13, "Song"),
        ],
    );
    assert_eq!(
        csv,
        format!(
            "{HEADER}0.0;7.0;2024-01-01;{KEY};Artist;Song;;ready;2.0;\r\n7.0;10.0;2024-01-08;;;;;silence;0;\r\n10.0;13.0;2024-01-11;{KEY};Artist;Song;;ready;2;\r\n"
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
    run(dir, vec![wiedergabe(1, "Song"), wiedergabe(2, "Second")]);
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
    let history = vec![wiedergabe(1, "Song"), wiedergabe(3, "Second")];
    let csv = run(dir, history.clone());
    assert!(csv.contains(";short;0.0;") && csv.contains(";missing;0;"));
    let audio = read_mix(&dir.join(WAV), 3);
    assert!(audio[..48000].iter().any(|v| *v != 0));
    assert!(audio[48000..].iter().all(|v| *v == 0));
    fs::remove_file(recording).unwrap();
    let csv = run(dir, history);
    assert_eq!(csv.matches(";missing;").count(), 2);
    assert!(!dir.join(WAV).exists());
}

#[test]
fn uninterrupted_lead_uses_one_cue() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    tone(&dir.join(format!("{KEY}.wav")), 220, 14);
    let csv = run(dir, (1..=12).map(|day| wiedergabe(day, "Song")).collect());
    assert_eq!(
        csv,
        format!("{HEADER}0.0;12.0;2024-01-01;{KEY};Artist;Song;;ready;0.0;\r\n")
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

fn january_mix(december_day: u8) -> (String, Vec<i16>) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("offsets.json"), format!("{{\"{KEY}\":2}}")).unwrap();
    tone(&dir.join(format!("{KEY}.wav")), 220, 20);
    let mut december = wiedergabe(1, "Song");
    december["ts"] = json!(format!("2023-12-{december_day}T12:00:00Z"));
    run_mode(
        dir,
        vec![december, wiedergabe(3, "Song"), wiedergabe(4, "Song")],
        "years",
    );
    let january = dir.join("race-build/2024");
    let index = fs::read_to_string(january.join("index.html")).unwrap();
    assert!(index.contains(r#"<audio id="music" class="clip" data-start="0" data-duration="4" data-track-index="1" src="assets/mix.wav""#));
    (
        fs::read_to_string(january.join("cues.csv")).unwrap(),
        read_mix(&january.join("assets/mix.wav"), 4),
    )
}

#[test]
fn jahreswechsel_setzt_fuehrungsphase_fort() {
    let (csv, audio) = january_mix(30);
    assert_eq!(
        csv,
        format!("{HEADER}0.0;4.0;2024-01-01;{KEY};Artist;Song;;ready;4.0;\r\n")
    );
    pitch(&audio, 1, 420);
}

#[test]
fn jahreswechsel_setzt_pause_fort_bis_zum_neuen_musikeinsatz() {
    let (csv, audio) = january_mix(23);
    assert_eq!(
        csv,
        format!(
            "{HEADER}0.0;2.0;2024-01-01;;;;;silence;2.0;\r\n2.0;4.0;2024-01-03;{KEY};Artist;Song;;ready;2;\r\n"
        )
    );
    assert!(audio[..96000].iter().all(|v| *v == 0));
    pitch(&audio, 3, 340);
}

fn artists(dir: &Path, history: Value, window: bool) -> String {
    common::write_history(dir.join("input.zip"), &history);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_chart-race"));
    cmd.current_dir(dir).args([
        "artists",
        "input.zip",
        "--seconds-per-day",
        "1",
        "--media",
        ".",
        "--out",
        ".",
    ]);
    if window {
        cmd.args(["--window", "30"]);
    }
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read_to_string(dir.join("film/cues.csv")).unwrap()
}

const ARTIST_MIX: &str = "film/assets/mix.wav";
const A: &str = "AAAAAAAAAAAAAAAAAAAAAA";

#[test]
fn film_reference_restarts_same_song() {
    let spec: Value = serde_json::from_str(include_str!("../reference/film.json")).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    tone(&dir.join(format!("{A}.wav")), 220, 14);
    let csv = artists(dir, spec["history"].clone(), true);
    assert_eq!(csv, spec["files"]["film/cues.csv"]);
    let charts: Value =
        serde_json::from_slice(&fs::read(dir.join("charts.json")).unwrap()).unwrap();
    assert_eq!(charts, spec["files"]["charts.json"]);
    let audio = read_mix(&dir.join(ARTIST_MIX), 12);
    pitch(&audio, 1, 310);
    pitch(&audio, 11, 310);
}

fn entry(day: u8, title: &str, id: char, minutes: u32) -> Value {
    let mut row = wiedergabe(day, title);
    row["ms_played"] = json!(minutes * 60000);
    row["spotify_track_uri"] = json!(format!("spotify:track:{}", id.to_string().repeat(22)));
    row
}

#[test]
fn same_song_restarts_through_final_hold() {
    for id in ['A', '!'] {
        for window in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let dir = tmp.path();
            tone(
                &dir.join(format!("{KEY}.wav")),
                220,
                if window { 14 } else { 8 },
            );
            let history = Value::Array((1..=12).map(|d| entry(d, "Song", id, 1)).collect());
            let csv = artists(dir, history, window);
            let audio = read_mix(&dir.join(ARTIST_MIX), if window { 12 } else { 16 });
            assert!(
                audio
                    .chunks_exact(4800)
                    .all(|block| block.iter().any(|v| *v != 0))
            );
            let cues: &[(usize, usize, f64)] = if window {
                &[(0, 10, 1.25), (10, 12, 1.25)]
            } else {
                let data: Value =
                    serde_json::from_slice(&fs::read(dir.join("artists.json")).unwrap()).unwrap();
                assert_eq!(
                    data["cues"],
                    json!([[0, "Song"], [6, "Song"], [11, "Song"]])
                );
                &[(0, 6, 1.), (6, 11, 1.5), (11, 16, 1.5)]
            };
            assert_eq!(csv.lines().count(), 1 + cues.len());
            for (row, &(start, end, source)) in csv.lines().skip(1).zip(cues) {
                let fields: Vec<_> = row.split(';').collect();
                assert_eq!(
                    &fields[3..8],
                    &[
                        KEY,
                        "Artist",
                        "Song",
                        if id == 'A' { A } else { "" },
                        "ready"
                    ]
                );
                assert_eq!(fields[0], format!("{start}.0"));
                assert_eq!(fields[1], format!("{end}.0"));
                assert_eq!(fields[8].parse::<f64>().unwrap(), source);
                pitch(&audio, start + 1, 260 + (40. * source) as usize);
            }
        }
    }
}

#[test]
fn window_reselects_by_listening_time_at_cue_start() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    tone(&dir.join(format!("{A}.wav")), 220, 20);
    tone(&dir.join(format!("{}.wav", "B".repeat(22))), 660, 20);
    let csv = artists(
        dir,
        json!([
            entry(1, "First", 'A', 3),
            entry(1, "Second", 'B', 1),
            entry(6, "Second", 'B', 4),
            entry(12, "First", 'A', 1)
        ]),
        true,
    );
    let rows: Vec<_> = csv.lines().skip(1).collect();
    assert_eq!(rows.len(), 2);
    assert!(
        rows[0].starts_with("0.0;10.0;")
            && rows[0].contains(";First;")
            && rows[0].contains(";ready;1.25;")
    );
    assert!(
        rows[1].starts_with("10.0;12.0;")
            && rows[1].contains(";Second;")
            && rows[1].contains(";ready;1.25;")
    );
    let audio = read_mix(&dir.join(ARTIST_MIX), 12);
    pitch(&audio, 9, 630);
    pitch(&audio, 11, 750);
}

#[test]
fn window_skips_missing_recordings_of_the_leader() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for (id, hz) in [("B", 440), ("C", 660), ("D", 880)] {
        tone(&dir.join(format!("{}.wav", id.repeat(22))), hz, 20);
    }
    let mut rival = entry(1, "Rival", 'D', 4);
    rival["master_metadata_album_artist_name"] = json!("Other");
    let csv = artists(
        dir,
        json!([
            entry(1, "Shortest", 'C', 1),
            entry(1, "Missing", 'A', 5),
            entry(1, "Fallback", 'B', 3),
            rival,
            entry(3, "Missing", 'A', 1)
        ]),
        true,
    );
    assert_eq!(csv.lines().count(), 2);
    assert!(csv.contains("0.0;3.0;") && csv.contains(";Fallback;") && csv.contains(";ready;1.25;"));
    pitch(&read_mix(&dir.join(ARTIST_MIX), 3), 1, 530);
}

#[test]
fn artist_offsets_are_independent_of_song_settings() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("offsets.json"), "invalid").unwrap();
    tone(&dir.join(format!("{A}.wav")), 220, 4);
    let mut last = entry(1, "Song", 'A', 1);
    last["ts"] = json!("2024-02-02T12:00:00Z");
    let csv = artists(dir, json!([entry(1, "Missing", 'B', 2), last]), true);
    assert!(csv.contains("0.0;32.0;2024-01-01;;;;;silence;0.0;"));
    let audio = read_mix(&dir.join(ARTIST_MIX), 33);
    assert!(audio[..32 * 48000].iter().all(|v| *v == 0));
    assert!(audio[32 * 48000..].iter().any(|v| *v != 0));
}

#[test]
fn overall_rotates_available_songs_starting_with_a_known_one() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for (id, hz, len) in [("A", 220, 8), ("B", 660, 8), ("C", 880, 1)] {
        tone(&dir.join(format!("{}.wav", id.repeat(22))), hz, len);
    }
    let csv = artists(
        dir,
        json!([
            entry(1, "First", 'A', 1),
            entry(1, "Tiny", 'C', 8),
            entry(12, "Later", 'B', 4)
        ]),
        false,
    );
    let titles: Vec<_> = csv
        .lines()
        .skip(1)
        .map(|row| row.split(';').nth(5).unwrap())
        .collect();
    assert_eq!(titles, ["First", "Later", "First"]);
    let audio = read_mix(&dir.join(ARTIST_MIX), 16);
    pitch(&audio, 1, 300);
    pitch(&audio, 7, 760);
    pitch(&audio, 12, 320);
}

#[test]
fn automatic_offset_and_mix_use_the_same_m4a_before_wav() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for (ext, hz, delay) in [("wav", 880, 0), ("m4a", 440, 2000)] {
        assert!(
            Command::new("ffmpeg")
                .current_dir(dir)
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("sine=frequency={hz}:duration=1"),
                    "-af",
                    &format!("adelay={delay},apad=whole_dur=4"),
                    &format!("{KEY}.{ext}")
                ])
                .status()
                .unwrap()
                .success()
        );
    }
    common::write_history(dir.join("input.zip"), &json!([wiedergabe(1, "Song")]));
    let cli = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_chart-race"))
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    let offsets = dir.join("offsets.json");
    let import = || {
        cli(&[
            "spotify-import",
            "race-build/charts.json",
            "--media",
            ".",
            "--step",
            "1",
        ]);
        serde_json::from_slice::<Value>(&fs::read(&offsets).unwrap()).unwrap()
    };
    cli(&["songs", "input.zip", "--mode", "data", "--step", "1"]);
    assert_eq!(import()[KEY], 2.0);
    // Seven seconds per week give one second of audio for this day.
    run(dir, vec![wiedergabe(1, "Song")]);
    let audio = read_mix(&dir.join(WAV), 1);
    let cycles = audio[12000..36000]
        .windows(2)
        .filter(|pair| pair[0] <= 0 && pair[1] > 0)
        .count();
    assert!(cycles.abs_diff(220) <= 2, "{cycles} cycles");
    fs::write(&offsets, json!({(KEY):1.75}).to_string()).unwrap();
    assert_eq!(import()[KEY], 1.75);
}

#[test]
fn report_each_project_and_warn_about_silent_overall() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    tone(&dir.join(format!("{KEY}.wav")), 220, 1);
    let summary = run_mode(
        dir,
        vec![wiedergabe(1, "Song"), wiedergabe(3, "Second")],
        "all",
    );
    for name in ["full", "preview", "2024"] {
        assert!(
            summary.lines().any(|line| line.contains(name)
                && line.contains("2 missing/short tracks | 1 audio clips")),
            "{summary}"
        );
    }
    let output = Command::new(env!("CARGO_BIN_EXE_chart-race"))
        .current_dir(dir)
        .args(["artists", "input.zip"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("No local audio. Rendering without sound.")
    );
}
