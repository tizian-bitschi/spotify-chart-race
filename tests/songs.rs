use serde_json::{Value, json};
use std::{
    fs,
    process::{Command, Output},
};
use tempfile::{TempDir, tempdir};
mod common;

fn songs(history: &Value, args: &[&str]) -> (TempDir, Output) {
    let dir = tempdir().unwrap();
    common::write_history(dir.path().join("input.zip"), history);
    let result = Command::new(env!("CARGO_BIN_EXE_chart-race"))
        .current_dir(dir.path())
        .args(["songs", "input.zip", "--media", "."])
        .args(args)
        .output()
        .unwrap();
    (dir, result)
}

#[test]
fn matches_reference_files() {
    for data in [
        include_str!("../reference/songs7.json"),
        include_str!("../reference/songs30.json"),
    ] {
        let case: Value = serde_json::from_str(data).unwrap();
        let mut args = vec!["--out", "result"];
        args.extend(
            case["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap()),
        );
        let (dir, output) = songs(&case["history"], &args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let path = dir.path().join("result");
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(path.join("charts.json")).unwrap()).unwrap(),
            case["files"]["charts.json"]
        );
        assert_eq!(
            fs::read(path.join("winners.csv")).unwrap(),
            case["files"]["winners.csv"].as_str().unwrap().as_bytes()
        );
    }
}

#[test]
fn invalid_options_and_empty_history_fail_without_output() {
    let case: Value = serde_json::from_str(include_str!("../reference/empty.json")).unwrap();
    let (dir, result) = songs(&case["history"], &["--mode", "data"]);
    assert_eq!(
        result.status.code(),
        Some(case["status"].as_i64().unwrap() as i32)
    );
    assert!(String::from_utf8_lossy(&result.stderr).contains(case["error"].as_str().unwrap()));
    assert!(!dir.path().join("race-build").exists());
    for (args, message) in [
        (&["--window", "8"][..], "Choose 7 or 30 days"),
        (
            &["--ranking", "plays", "--cap-minutes", "1"],
            "--cap-minutes requires a positive integer and minute ranking",
        ),
        (&["--step", "31"], "1..=30"),
    ] {
        let (dir, result) = songs(&case["history"], args);
        assert!(!result.status.success());
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains(message), "{error}");
        assert!(!dir.path().join("race-build").exists());
    }
}

fn wiedergabe(date: &str, title: &str, ms: u64) -> Value {
    json!({"ts":format!("{date}T12:00:00Z"),"master_metadata_album_artist_name":"Band","master_metadata_track_name":title,"ms_played":ms})
}

fn charts(history: Vec<Value>, args: &[&str]) -> Value {
    let (dir, result) = songs(&Value::Array(history), args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&fs::read(dir.path().join("race-build/charts.json")).unwrap()).unwrap()
}

fn titles(chart: &Value, index: usize) -> Vec<&str> {
    chart["weeks"][index]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            chart["tracks"][row["k"].as_str().unwrap()]["title"]
                .as_str()
                .unwrap()
        })
        .collect()
}

#[test]
fn grenze_pro_wiedergabe_aendert_spitzenreiter_bei_gleicher_hoerdauer() {
    let song = |name, ms| wiedergabe("2023-01-01", name, ms);
    let history = vec![song("A", 1500000), song("B", 300000), song("B", 300000)];
    let default = charts(history.clone(), &[]);
    assert_eq!(default["ranking"], "minutes");
    assert_eq!(default["window_days"], 30);
    assert_eq!(titles(&default, 0), ["A", "B"]);
    let capped = charts(history, &["--cap-minutes", "10"]);
    assert_eq!(capped["cap_minutes"], 10);
    assert_eq!(titles(&capped, 0), ["B", "A"]);
    assert_eq!(capped["weeks"][0]["rows"][1]["ms"], 600000);
    assert_eq!(capped["weeks"][0]["week"], 52);
    assert_eq!(capped["weeks"][0]["year"], 2023);
    assert_eq!(
        titles(
            &charts(
                vec![song("A", 40000), song("A", 50000), song("B", 90000)],
                &[]
            ),
            0
        ),
        ["A", "B"]
    );
}

#[test]
fn compare_ms_before_rounding_then_key_regardless_of_input_order() {
    let song = |name, ms| wiedergabe("2024-01-01", name, ms);
    for ranking in ["minutes", "plays"] {
        let args = ["--ranking", ranking];
        for (a, b) in [("A", "B"), ("B", "A")] {
            let chart = charts(vec![song(a, 60000), song(b, 60000)], &args);
            assert_eq!(titles(&chart, 0), ["B", "A"]);
            assert_eq!(chart["weeks"][0]["rows"][0]["k"], "42b5fa490b4e7e37");
        }
        assert_eq!(
            titles(&charts(vec![song("A", 61000), song("B", 60000)], &args), 0),
            ["A", "B"]
        );
    }
}

#[test]
fn eleventh_song_moves_up_during_break_after_leader_expires() {
    let mut history = vec![
        wiedergabe("2024-01-01", "A", 660000),
        wiedergabe("2024-02-01", "Later", 60000),
    ];
    for (i, title) in "BCDEFGHIJK".chars().enumerate() {
        history.push(wiedergabe(
            "2024-01-02",
            &title.to_string(),
            (10 - i as u64) * 60000,
        ));
    }
    for ranking in ["minutes", "plays"] {
        for window in [7, 30] {
            let result = charts(
                history.clone(),
                &["--window", &window.to_string(), "--ranking", ranking],
            );
            assert_eq!(
                titles(&result, window - 1),
                ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J"]
            );
            assert_eq!(
                titles(&result, window),
                ["B", "C", "D", "E", "F", "G", "H", "I", "J", "K"]
            );
            assert_eq!(titles(&result, 31), ["Later"]);
        }
    }
}

#[test]
fn continuous_leader_over_leap_day() {
    let chart = charts(
        vec![
            wiedergabe("2024-02-28", "A", 31000),
            wiedergabe("2024-03-01", "A", 31000),
        ],
        &[],
    );
    let days = chart["weeks"].as_array().unwrap();
    assert_eq!(days.len(), 3);
    for (index, date) in ["2024-02-28", "2024-02-29", "2024-03-01"]
        .iter()
        .enumerate()
    {
        assert_eq!(days[index]["date"], *date);
        assert_eq!(titles(&chart, index), ["A"]);
    }
    assert_eq!(days[2]["rows"][0]["n"], 2);
}

#[test]
fn jedes_sprungmerkmal_schliesst_die_wiedergabe_einzeln_aus() {
    let song = |title| wiedergabe("2024-01-03", title, 31000);
    let mut skipped = song("A");
    skipped["skipped"] = json!(true);
    skipped["reason_end"] = json!("trackdone");
    let mut explicit = song("B");
    explicit["skipped"] = json!(false);
    explicit["reason_end"] = json!("fwdbtn");
    let mut forward = song("C");
    forward["reason_end"] = json!("fwdbtn");
    let mut stopped = song("D");
    stopped["reason_end"] = json!("endplay");
    let chart = charts(
        vec![
            skipped,
            explicit,
            forward,
            stopped,
            song("E"),
            wiedergabe("2024-01-03", "F", 30000),
        ],
        &["--ranking", "plays"],
    );
    let mut names = titles(&chart, 0);
    names.sort();
    assert_eq!(names, ["D", "E", "F"]);
    assert_eq!(chart["tracks"].as_object().unwrap().len(), 3);
}

#[test]
fn minutes_count_skips_above_thirty_seconds_in_full() {
    let song = |title, ms| wiedergabe("2024-01-03", title, ms);
    let mut skipped = song("B", 30001);
    skipped["skipped"] = json!(true);
    let mut forward = song("C", 90000);
    forward["reason_end"] = json!("fwdbtn");
    let chart = charts(
        vec![song("A", 30000), skipped, forward, song("B", 31000)],
        &[],
    );
    assert_eq!(titles(&chart, 0), ["C", "B"]);
    let rows = &chart["weeks"][0]["rows"];
    assert_eq!(rows[0]["ms"], 90000);
    assert_eq!(rows[1]["ms"], 61001);
}

#[test]
fn january_includes_december_and_excludes_short_songs() {
    let chart = charts(
        vec![
            wiedergabe("2023-12-31", "A", 31000),
            wiedergabe("2024-01-01", "B", 35000),
            wiedergabe("2024-01-01", "C", 29999),
        ],
        &[],
    );
    assert_eq!(chart["tracks"].as_object().unwrap().len(), 2);
    assert_eq!(chart["weeks"][1]["date"], "2024-01-01");
    assert_eq!(titles(&chart, 1), ["B", "A"]);
}

fn seven_days(history: Vec<Value>) -> (Value, Vec<csv::StringRecord>) {
    let (dir, output) = songs(&Value::Array(history), &["--window", "7", "--mode", "data"]);
    assert!(output.status.success(), "{output:?}");
    let out = dir.path().join("race-build");
    let chart = serde_json::from_slice(&fs::read(out.join("charts.json")).unwrap()).unwrap();
    let winners = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(out.join("winners.csv"))
        .unwrap()
        .records()
        .map(Result::unwrap)
        .collect();
    (chart, winners)
}

fn recording(day: u8, artist: &str, title: &str, minutes: u64, id: &str) -> Value {
    let mut row = wiedergabe(&format!("2024-01-{day:02}"), title, minutes * 60000);
    row["master_metadata_album_artist_name"] = json!(artist);
    row["spotify_track_uri"] = json!(format!("spotify:track:{id}"));
    row
}

#[test]
fn song_identity_uses_artist_and_title_and_album_uses_full_history() {
    let mut history = Vec::new();
    for (day, id, album) in [
        (1, "A", "Single"),
        (2, "B", "Studio"),
        (3, "B", "Studio"),
        (10, "A", "Compilation"),
        (10, "B", "Studio"),
        (10, "A", "Compilation"),
    ] {
        let mut row = recording(day, "Nord", "Wind", 4, &id.repeat(22));
        row["master_metadata_album_album_name"] = json!(album);
        history.push(row);
    }
    history.extend([
        recording(10, "Süd", "Wind", 2, ""),
        recording(10, "Nord", "Wind Live", 1, ""),
    ]);
    let (chart, winners) = seven_days(history);
    let rows = &chart["weeks"][9]["rows"];
    assert_eq!(chart["tracks"].as_object().unwrap().len(), 3);
    assert_eq!(titles(&chart, 9), ["Wind", "Wind", "Wind Live"]);
    for (index, (artist, count)) in [("Nord", 3), ("Süd", 1), ("Nord", 1)]
        .into_iter()
        .enumerate()
    {
        let key = rows[index]["k"].as_str().unwrap();
        assert_eq!(chart["tracks"][key]["artist"], artist);
        assert_eq!(rows[index]["n"], count);
    }
    assert_eq!(
        chart["tracks"][rows[0]["k"].as_str().unwrap()]["album"],
        "Studio"
    );
    assert_eq!(winners.len(), 1);
    assert_eq!(&winners[0][3], "Studio");
}

#[test]
fn returning_leader_with_invalid_id_appears_once_without_url() {
    let (chart, winners) = seven_days(vec![
        recording(1, "West", "Welle", 1, "invalid"),
        recording(2, "Ost", "Flut", 2, &"B".repeat(22)),
        recording(3, "West", "Welle", 3, "invalid"),
    ]);
    assert_eq!(chart["weeks"].as_array().unwrap().len(), 3);
    for (index, (title, n)) in [("Welle", 1), ("Flut", 1), ("Welle", 2)]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            chart["weeks"][index]["date"],
            format!("2024-01-0{}", index + 1)
        );
        assert_eq!(titles(&chart, index)[0], title);
        assert_eq!(chart["weeks"][index]["rows"][0]["n"], n);
    }
    let links: Vec<_> = winners
        .iter()
        .map(|row| (&row[1], &row[2], &row[5]))
        .collect();
    assert_eq!(
        links,
        [
            ("West", "Welle", ""),
            (
                "Ost",
                "Flut",
                "https://open.spotify.com/track/BBBBBBBBBBBBBBBBBBBBBB"
            )
        ]
    );
}

#[test]
fn default_preview_is_portable_and_data_skips_the_project() {
    let history = json!([{"ts":"2023-12-31T12:00:00Z", "ms_played":120000, "master_metadata_album_artist_name":"A","master_metadata_track_name":"One"}]);
    let (dir, result) = songs(&history, &[]);
    assert!(result.status.success());
    let preview = dir.path().join("race-build/preview");
    let index = fs::read_to_string(preview.join("index.html")).unwrap();
    assert!(index.contains("data-duration=\"0.42857143\""));
    assert!(!index.contains("<audio"));
    assert!(preview.join("compositions/race.html").is_file());
    assert!(preview.join("hyperframes.json").is_file());
    assert!(
        fs::read_to_string(preview.join("assets/gsap.min.js"))
            .unwrap()
            .contains("@license Copyright 2026, GreenSock")
    );
    let (dir, result) = songs(&history, &["--mode", "data"]);
    assert!(result.status.success());
    assert!(!dir.path().join("race-build/preview").exists());
}
