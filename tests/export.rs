use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
const KEY: &str = "aaaaaaaaaaaaaaaa";
fn charts(start: &str, len: usize) -> Value {
    let weeks: Vec<_> = start.parse::<chrono::NaiveDate>().unwrap().iter_days().take(len).map(|d| {
        json!({"date":d,"year":chrono::Datelike::year(&d),"rows":[{"k":KEY,"n":1,"ms":120000}]})
    }).collect();
    json!({"days_per_sample":1,"window_days":7,"tracks":{KEY:{"title":"Song","artist":"A","ids":[]}},"weeks":weeks})
}
fn export(root: &Path, data: &Value, out: &str, args: &[&str]) -> Output {
    fs::write(root.join("charts.json"), data.to_string()).unwrap();
    cli(root)
        .args(["export", "charts.json", "--media", ".", "--out", out])
        .args(args)
        .output()
        .unwrap()
}
fn cli(root: &Path) -> Command {
    let bin = root.join("bin");
    let script = bin.join("node_modules/hyperframes/bin/hyperframes.mjs");
    fs::create_dir_all(script.parent().unwrap()).unwrap();
    fs::write(&script, include_str!("blank.mjs")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(
            bin.join("hyperframes"),
            "#!/bin/sh\nexec node \"$(dirname \"$0\")/node_modules/hyperframes/bin/hyperframes.mjs\" \"$@\"\n",
        )
        .unwrap();
        fs::set_permissions(bin.join("hyperframes"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_chart-race"));
    cmd.current_dir(root).env("PATH", path);
    cmd
}
const SCENE_DATA: &str = "/*<chart-race-data>*/";

fn scene(path: &Path) -> Value {
    let html = fs::read_to_string(path.join("compositions/race.html")).unwrap();
    serde_json::Deserializer::from_str(html.split_once(SCENE_DATA).unwrap().1)
        .into_iter()
        .next()
        .unwrap()
        .unwrap()
}
fn error(result: Output, msg: &str) {
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(!result.status.success() && stderr.contains(msg), "{stderr}");
}
#[test]
fn silent_legacy_song() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    error(
        export(root, &charts("2024-01-01", 1), "out", &[]),
        "Tonspur fehlt",
    );
    error(
        export(root, &charts("2024-01-01", 1), "out", &[]),
        "Neuer Ausgabeordner",
    );
    let master = root.join("out/build/master");
    assert_eq!(scene(&master)["ranking"], "plays");
    assert!(
        !fs::read_to_string(master.join("index.html"))
            .unwrap()
            .contains("<audio")
    );
    assert!(!master.join("assets/mix.wav").exists());
    assert_no_movies(&root.join("out"));
}
fn assert_no_movies(dir: &Path) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            assert_no_movies(&path);
        } else {
            assert!(
                !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4")),
                "{path:?}"
            );
        }
    }
}
fn tone(root: &Path, key: &str, duration: f64) {
    assert!(
        Command::new("ffmpeg")
            .current_dir(root)
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("sine=duration={duration}"),
                &format!("{key}.wav")
            ])
            .status()
            .unwrap()
            .success()
    );
}
fn ok(result: Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
#[test]
fn january_starts_on_frame_52() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    tone(root, KEY, 4.);
    ok(export(root, &charts("2023-12-28", 8), "out", &[]));
    let report = fs::read_to_string(root.join("out/Fortschritt.txt")).unwrap();
    for year in ["2023", "2024"] {
        let prefix = format!("{year} · ");
        let percentages: Vec<_> = report
            .lines()
            .filter_map(|line| line.split_once(&prefix).map(|(_, pct)| pct))
            .collect();
        assert_eq!(percentages, ["0 %", "10 %", "24 %", "90 %", "100 %"]);
    }
    assert!(
        (scene(&root.join("out/build/2024"))["offset_seconds"]
            .as_f64()
            .unwrap()
            - 52. / 30.)
            .abs()
            < 1e-8
    );
}

#[test]
fn existing_projects_are_checked_before_rendering() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for name in ["2023", "full"] {
        let dir = root.join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("index.html"), r#"<div data-duration="1"></div>"#).unwrap();
        fs::write(dir.join("cues.csv"), "status\nready\n").unwrap();
    }
    fs::write(root.join("full/cues.csv"), "status\nshort\n").unwrap();
    let invoke = |args: &[&str]| cli(root).args(["render", "."]).args(args).output().unwrap();
    error(invoke(&[]), "cues.csv");
    assert!(!root.join("2023.mp4").exists());
    fs::write(root.join("full.mp4"), "existing").unwrap();
    error(invoke(&["--allow-missing"]), "existiert bereits");
    assert_eq!(
        fs::read_to_string(root.join("full.mp4")).unwrap(),
        "existing"
    );
    assert!(!root.join("2023.mp4").exists());
    fs::remove_file(root.join("full.mp4")).unwrap();
    ok(invoke(&["--allow-missing"]));
    assert!(root.join("2023.mp4").is_file() && root.join("full.mp4").is_file());
}
fn artist(root: &Path, start: &str, len: usize, step: f64) -> Value {
    let mut data = charts(start, len);
    data["window_days"] = json!(30);
    data["step"] = json!(step);
    data["artist_mode"] = json!(true);
    data["tracks"][KEY]["isArtist"] = json!(true);
    fs::create_dir_all(root.join("film/assets")).unwrap();
    fs::write(root.join("film/cues.csv"), "status\nready\n").unwrap();
    tone(&root.join("film/assets"), "mix", step * len as f64);
    data
}
fn audio(path: &Path, format: &str) -> Vec<u8> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-i"])
        .arg(path)
        .args(["-map", "0:a"]);
    if format == "adts" {
        cmd.args(["-c", "copy"]);
    }
    let result = cmd.args(["-f", format, "-"]).output().unwrap();
    assert!(result.status.success() && result.stdout.iter().any(|b| *b != 0));
    result.stdout
}

#[test]
fn short_january_has_one_frame_and_sound() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let data = artist(root, "2023-12-31", 2, 0.04);
    ok(export(root, &data, "out", &[]));
    let path = root.join("out/2024.mp4");
    let result = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v",
            "-show_entries",
            "stream=nb_frames",
            "-of",
            "csv=p=0",
        ])
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&result.stdout).trim(), "1");
    audio(&path, "s16le");
}

#[test]
fn empty_january_preserves_artist_mode() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut data = artist(root, "2023-11-28", 66, 1. / 30.);
    for day in &mut data["weeks"].as_array_mut().unwrap()[30..] {
        day["rows"] = json!([]);
    }
    ok(export(root, &data, "out", &[]));
    let january = scene(&root.join("out/build/2024"));
    assert_eq!(january["tracks"], json!({}));
    assert_eq!(january["artist_mode"], true);
    assert_eq!(january["ranking"], "minutes");
}

#[test]
fn artist_legacy_preserves_audio_and_portrait() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut data = artist(root, "2024-01-01", 1, 1.);
    data["ranking"] = json!("minutes");
    fs::write(root.join(format!("film/assets/{KEY}.png")), b"Portrait A").unwrap();
    let mut streams = Vec::new();
    for version in ["current", "legacy"] {
        ok(export(root, &data, version, &[]));
        let project = root.join(version).join("build/2024");
        let chart = scene(&project);
        assert_eq!(chart["artist_mode"], true);
        assert_eq!(chart["ranking"], "minutes");
        assert_eq!(chart["step"], 1.);
        assert_eq!(chart["weeks"][0]["rows"][0]["ms"], 120000);
        assert_eq!(
            fs::read(project.join(chart["tracks"][KEY]["cover"].as_str().unwrap())).unwrap(),
            b"Portrait A"
        );
        streams.push(audio(&root.join(version).join("2024.mp4"), "adts"));
        data.as_object_mut().unwrap().remove("artist_mode");
        data.as_object_mut().unwrap().remove("ranking");
    }
    assert!(streams[0] == streams[1]);
}

#[test]
fn empty_chart_ranking() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut data = artist(root, "2024-01-01", 1, 1.);
    data["tracks"] = json!({});
    data["weeks"][0]["rows"] = json!([]);
    ok(export(root, &data, "artist", &[]));
    assert_eq!(scene(&root.join("artist/build/2024"))["ranking"], "minutes");
    data.as_object_mut().unwrap().remove("artist_mode");
    for rank in ["plays", "minutes"] {
        if rank == "minutes" {
            data["ranking"] = json!(rank);
        }
        error(export(root, &data, rank, &[]), "Tonspur fehlt");
        assert_eq!(
            scene(&root.join(rank).join("build/master"))["ranking"],
            rank
        );
    }
}

#[test]
fn missing_and_short_recordings_require_permission() {
    for status in ["missing", "short", "no-audio"] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut data = charts("2024-01-01", 2);
        let second = "bbbbbbbbbbbbbbbb";
        data["ranking"] = json!("minutes");
        data["tracks"][KEY] = json!({"artist":"Artist","title":"First","ids":["A".repeat(22)]});
        data["tracks"][second] = json!({"artist":"Artist","title":"Second","ids":["B".repeat(22)]});
        data["weeks"][0]["rows"][0]["ms"] = json!(60000);
        data["weeks"][1]["rows"][0]["k"] = json!(second);
        let silent = status == "no-audio";
        if !silent {
            tone(root, &"A".repeat(22), 3.);
        }
        if status == "short" {
            tone(root, &"B".repeat(22), 0.5);
        }
        let check = |folder: &str| {
            let mut reader = csv::ReaderBuilder::new()
                .delimiter(b';')
                .from_path(root.join(folder).join("Musikeinsaetze.csv"))
                .unwrap();
            let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
            assert_eq!(rows.len(), 2);
            for (row, title, start, end, state) in [
                (
                    &rows[0],
                    "First",
                    "0.0",
                    "2.0",
                    if silent { "missing" } else { "ready" },
                ),
                (
                    &rows[1],
                    "Second",
                    "2.0",
                    "4.0",
                    if silent { "missing" } else { status },
                ),
            ] {
                assert_eq!(
                    (&row[5], &row[0], &row[1], &row[7]),
                    (title, start, end, state)
                );
            }
        };
        if !silent {
            error(
                export(root, &data, "blocked", &["--step", "14"]),
                "Fehlende oder kurze Aufnahmen. Siehe Musikeinsaetze.csv.",
            );
            check("blocked");
            assert!(!root.join("blocked/build/2024").exists());
        }
        let allowed = export(root, &data, "allowed", &["--step", "14", "--allow-missing"]);
        check("allowed");
        if silent {
            error(allowed, "Tonspur fehlt");
            assert!(!root.join("allowed/build/2024").exists());
            continue;
        }
        ok(allowed);
        let mut wav =
            hound::WavReader::open(root.join("allowed/build/master/assets/mix.wav")).unwrap();
        let rate = wav.spec().sample_rate as usize * wav.spec().channels as usize;
        let samples: Vec<_> = wav.samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(samples.len(), rate * 4);
        assert!(
            samples[rate / 2..3 * rate / 2]
                .iter()
                .any(|v| v.unsigned_abs() > 1000)
        );
        let gap = if status == "short" {
            5 * rate / 2
        } else {
            2 * rate
        };
        assert!(samples[gap..].iter().all(|v| *v == 0));
    }
}

#[test]
fn concurrent_output_survives_render_and_mux() {
    for target in [
        "full.mp4",
        "out/build/video2024.mp4",
        "out/2024.mp4",
        "out/Chart-Race-2024-2024.mp4",
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let destination = root.join(target);
        let mut cmd = cli(root);
        cmd.env("TEST_CONCURRENT_OUTPUT", &destination);
        if target == "full.mp4" {
            fs::create_dir(root.join("full")).unwrap();
            fs::write(
                root.join("full/index.html"),
                r#"<div data-duration="1"></div>"#,
            )
            .unwrap();
            fs::write(root.join("full/cues.csv"), "status\nready\n").unwrap();
            cmd.args(["render", "."]);
        } else {
            tone(root, KEY, 4.);
            fs::write(
                root.join("charts.json"),
                charts("2024-01-01", 1).to_string(),
            )
            .unwrap();
            cmd.args(["export", "charts.json", "--media", ".", "--out", "out"]);
        }
        let result = cmd.output().unwrap();
        assert!(fs::read(&destination).unwrap() == b"other job", "{target}");
        error(result, "existiert bereits");
    }
}

#[test]
fn concat_in_directory_with_spaces_and_hash() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let data = artist(root, "2023-12-31", 2, 1.);
    let folder = "Film #1";
    ok(export(root, &data, folder, &[]));
    for name in ["2023.mp4", "2024.mp4", "Chart-Race-2023-2024.mp4"] {
        audio(&root.join(folder).join(name), "adts");
    }
}

#[test]
fn legacy_song_restarts_at_explicit_position_or_offset() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut data = charts("2024-01-01", 3);
    data["weeks"][1]["cue_start"] = json!(true);
    data["weeks"][1]["source_s"] = json!(3.0);
    data["weeks"][2]["cue_start"] = json!(true);
    fs::write(root.join("offsets.json"), json!({(KEY):1.5}).to_string()).unwrap();
    error(
        export(root, &data, "out", &["--step", "7"]),
        "Tonspur fehlt",
    );
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(root.join("out/Musikeinsaetze.csv"))
        .unwrap();
    let starts: Vec<f64> = reader
        .records()
        .map(|r| r.unwrap()[8].parse().unwrap())
        .collect();
    assert_eq!(starts, [1.5, 3., 1.5]);
}

#[test]
fn silent_artist_cue_needs_permission_only_when_a_day_has_a_leader() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut data = artist(root, "2024-01-01", 3, 0.2);
    data["weeks"][0]["rows"] = json!([]);
    fs::write(
        root.join("film/cues.csv"),
        "start_s;end_s;date;status\n0;0.4;2024-01-01;silence\n0.4;0.6;2024-01-03;ready\n",
    )
    .unwrap();
    error(
        export(root, &data, "blocked", &[]),
        "Fehlende oder kurze Aufnahmen",
    );
    ok(export(root, &data, "allowed", &["--allow-missing"]));
    let full = root.join("full");
    fs::create_dir_all(full.join("compositions")).unwrap();
    fs::copy(root.join("film/cues.csv"), full.join("cues.csv")).unwrap();
    for file in ["index.html", "compositions/race.html"] {
        fs::copy(root.join("allowed/build/2024").join(file), full.join(file)).unwrap();
    }
    let check = || {
        error(
            cli(root).args(["render", "."]).output().unwrap(),
            "cues.csv",
        )
    };
    check();
    let scene_path = full.join("compositions/race.html");
    let json = scene(&full);
    for argument in [
        format!("document.querySelector('#board'), {SCENE_DATA} {json}"),
        format!("document.getElementById('board'),{json}"),
    ] {
        fs::write(
            &scene_path,
            format!("<script>raceChart({argument});</script>"),
        )
        .unwrap();
        check();
    }
    data["weeks"][1]["rows"] = json!([]);
    ok(export(root, &data, "empty", &[]));
}
