use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::{TempDir, tempdir};
mod common;

fn archive(history: Value) -> TempDir {
    let dir = tempdir().unwrap();
    common::write_history(dir.path().join("history.zip"), &history);
    dir
}

fn run(history: Value, args: &[&str]) -> TempDir {
    let dir = archive(history);
    let result = Command::new(env!("CARGO_BIN_EXE_chart-race"))
        .current_dir(dir.path())
        .args(["artists", "history.zip", "--out", ".", "--media", "."])
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    dir
}

fn read(dir: &TempDir, file: &str) -> Value {
    serde_json::from_slice(&fs::read(dir.path().join(file)).unwrap()).unwrap()
}

#[test]
fn overall_matches_reference() {
    let spec: Value = serde_json::from_str(include_str!("../reference/overall.json")).unwrap();
    let dir = run(spec["history"].clone(), &[]);
    assert_eq!(read(&dir, "artists.json"), spec["files"]["artists.json"]);
    assert_eq!(
        fs::read_to_string(dir.path().join("Top-30.csv")).unwrap(),
        spec["files"]["Top-30.csv"]
    );
}
fn wiedergabe(day: u32, name: &str, title: &str, ms: u64) -> Value {
    json!({"ts":format!("2024-01-{day:02}T12:00:00Z"),"master_metadata_album_artist_name":name,"master_metadata_track_name":title,"ms_played":ms})
}

#[test]
fn lines_keep_every_artist_before_entry_and_through_reentry() {
    let mut records: Vec<_> = (0..30)
        .map(|i| wiedergabe(1, &format!("A{i:02}"), "hit", 120000))
        .collect();
    records.extend([
        wiedergabe(1, "C", "one", 60000),
        wiedergabe(3, "C", "two", 60000),
        wiedergabe(3, "C", "one", 31000),
        wiedergabe(5, "C", "one", 60000),
        wiedergabe(1, "D", "lost", 40000),
    ]);
    records.extend((0..30).map(|i| wiedergabe(4, &format!("A{i:02}"), "hit", 60000)));
    let dir = run(json!(records), &["--lines", "--seconds-per-day", "1"]);
    let data = read(&dir, "artists.json");
    assert_eq!(data["names"][0], "C");
    assert_eq!(data["names"][31], "D");
    assert_eq!(
        data["series"][0],
        json!([[0, 60000], [2, 151000], [4, 211000]])
    );
    assert_eq!(data["duration"], 9.0);
    let days = data["days"].as_array().unwrap();
    assert_eq!(days[0], days[1]);
    for (day, expected) in days.iter().zip([false, false, true, false, true]) {
        let rows = day.as_array().unwrap();
        assert_eq!(rows.len(), 30);
        assert_eq!(rows.iter().any(|r| r[0] == 0), expected);
    }
    let standings = read(&dir, "standings.json");
    assert_eq!(standings[0], json!(["C", 211000, 4, 2]));
    assert_eq!(standings[31], json!(["D", 40000, 1, 1]));
    assert_eq!(
        fs::read_to_string(dir.path().join("Top-30.csv"))
            .unwrap()
            .lines()
            .count(),
        31
    );
}

#[test]
fn milliseconds_before_wiedergaben_then_unicode_casefold_then_spelling() {
    let dir = run(
        json!([
            wiedergabe(1, "Straße", "a", 120000),
            wiedergabe(1, "STRASSE", "b", 120000),
            wiedergabe(1, "Strauß", "c", 120000),
            wiedergabe(1, "Z", "d", 120001),
            wiedergabe(1, "Ω", "e", 60000),
            wiedergabe(1, "Ω", "e", 60000),
            wiedergabe(1, "=x;y", "f", 59999)
        ]),
        &[],
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("Top-30.csv")).unwrap(),
        concat!(
            "\u{feff}Rang;Artist;Minuten;Wiedergaben;Titel\r\n",
            "1;Z;2,00;1;1\r\n2;Ω;2,00;2;1\r\n3;STRASSE;2,00;1;1\r\n",
            "4;Straße;2,00;1;1\r\n5;Strauß;2,00;1;1\r\n6;\"'=x;y\";1,00;1;1\r\n"
        )
    );
}

#[test]
fn invalid_speed_fails_before_reading_archive() {
    for step in ["0.033", "1.01", "NaN"] {
        let output = Command::new(env!("CARGO_BIN_EXE_chart-race"))
            .args(["artists", "unused.zip", "--seconds-per-day", step])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("1/30"));
    }
}

#[test]
fn rejects_overflow_across_songs_of_one_artist() {
    let dir = archive(json!([
        wiedergabe(1, "A", "One", u64::MAX),
        wiedergabe(2, "A", "Two", 60000)
    ]));
    let result = Command::new(env!("CARGO_BIN_EXE_chart-race"))
        .current_dir(dir.path())
        .args(["artists", "history.zip"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Listening time overflow"));
}
