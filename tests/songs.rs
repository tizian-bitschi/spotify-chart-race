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
