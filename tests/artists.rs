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
fn overall_year_cuts_use_frame_starts_from_the_beginning_of_the_film() {
    let mut first = wiedergabe(1, "A", "hit", 60000);
    first["ts"] = json!("2023-12-31T12:00:00Z");
    let mut last = first.clone();
    last["ts"] = json!("2025-01-01T12:00:00Z");
    let dir = run(json!([first, last]), &["--seconds-per-day", "0.07"]);
    // 2.1 frames per day, with 366 days in 2024.
    assert_eq!(read(&dir, "artists.json")["year_cuts"], json!([3, 771]));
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

#[test]
fn window_matches_film_data_without_audio() {
    let spec: Value = serde_json::from_str(include_str!("../reference/film.json")).unwrap();
    let dir = run(
        spec["history"].clone(),
        &["--window", "30", "--seconds-per-day", "1"],
    );
    let files = &spec["files"];
    for file in ["profiles.json", "changes.json"] {
        assert_eq!(read(&dir, file), files[file]);
    }
    let mut expected = files["charts.json"].clone();
    for day in expected["weeks"].as_array_mut().unwrap() {
        day["rows"][0]["sub"] = json!("No audio preview");
    }
    assert_eq!(read(&dir, "charts.json"), expected);
    assert_eq!(
        fs::read_to_string(dir.path().join("Top-10.csv")).unwrap(),
        files["Top-10.csv"]
    );
}

#[test]
fn prepare_writes_only_profiles() {
    let spec: Value = serde_json::from_str(include_str!("../reference/film.json")).unwrap();
    let dir = run(spec["history"].clone(), &["--window", "30", "--prepare"]);
    assert_eq!(read(&dir, "profiles.json"), spec["files"]["profiles.json"]);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn expiry_resets_changes_and_leaves_empty_days() {
    let mut last = wiedergabe(1, "A", "x", 90000);
    last["ts"] = json!("2024-03-02T12:00:00Z");
    let dir = run(
        json!([
            wiedergabe(1, "A", "x", 60000),
            wiedergabe(1, "A", "y", 60000),
            wiedergabe(30, "B", "z", 65000),
            last
        ]),
        &["--window", "30"],
    );
    let charts = read(&dir, "charts.json");
    let weeks = &charts["weeks"];
    assert_eq!(weeks[29]["rows"][0]["ms"], 120000);
    assert_eq!(weeks[29]["rows"][1]["ms"], 65000);
    assert_eq!(weeks[30]["rows"].as_array().unwrap().len(), 1);
    assert_eq!(read(&dir, "changes.json")[30], json!([["A", 0, 0, 0, 0]]));
    assert_eq!(weeks[59]["rows"], json!([]));
    assert_eq!(weeks[60]["rows"], json!([]));
    assert_eq!(read(&dir, "standings.json"), json!([["A", 90000, 1, 1]]));
}

#[test]
fn promotes_lower_ranks_with_all_songs_intact() {
    let mut records: Vec<_> = (0..30)
        .map(|i| wiedergabe(1, &format!("A{i:02}"), "hit", 200000))
        .collect();
    records.extend([
        wiedergabe(2, "B", "one", 60000),
        wiedergabe(2, "B", "two", 70000),
        wiedergabe(31, "B", "one", 40000),
    ]);
    let dir = run(json!(records), &["--window", "30"]);
    let charts = read(&dir, "charts.json");
    let weeks = &charts["weeks"];
    assert_eq!(weeks[29]["rows"].as_array().unwrap().len(), 10);
    assert_eq!(weeks[29]["rows"][9]["ms"], 200000);
    assert_eq!(weeks[30]["rows"][0]["ms"], 170000);
    assert_eq!(
        read(&dir, "changes.json")[1],
        json!([["B", 130000, 2, 2, 30]])
    );
    assert_eq!(read(&dir, "standings.json"), json!([["B", 170000, 3, 2]]));
    assert_eq!(read(&dir, "profiles.json").as_object().unwrap().len(), 11);
}

#[test]
fn full_window_standings_follow_duration_count_casefold_and_spelling() {
    let mut records: Vec<_> = ["Beta", "alpha", "Alpha"]
        .iter()
        .map(|name| wiedergabe(1, name, "hit", 120000))
        .collect();
    records.extend([
        wiedergabe(1, "Zulu", "hit", 135000),
        wiedergabe(1, "Delta", "hit", 60000),
        wiedergabe(1, "Delta", "hit", 60000),
    ]);
    records.extend((0..6).map(|i| wiedergabe(1, &format!("Z{i}"), "hit", 60000)));
    let dir = run(json!(records), &["--window", "30"]);
    let standings = read(&dir, "standings.json");
    assert_eq!(standings[10], json!(["Z5", 60000, 1, 1]));
    let csv = fs::read_to_string(dir.path().join("Top-10.csv")).unwrap();
    assert_eq!(csv.lines().count(), 11);
    assert!(csv.contains("1;Zulu;2,25;1;1\r\n2;Delta;2,00;2;1\r\n3;Alpha;2,00;1;1\r\n4;alpha;2,00;1;1\r\n5;Beta;2,00;1;1"));
}

#[test]
fn json_escapes_script_tags_and_preserves_artist_names() {
    for args in [&[][..], &["--window", "30"][..]] {
        let dir = run(json!([wiedergabe(1, "</script>", "hit", 60000)]), args);
        for entry in fs::read_dir(dir.path()).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|ext| ext == "json") {
                let text = fs::read_to_string(path).unwrap();
                assert!(!text.contains('<'));
                assert!(text.contains("\\u003c/script>"));
            }
        }
        assert_eq!(read(&dir, "standings.json")[0][0], "</script>");
    }
}

#[test]
fn only_overall_csv_keeps_the_leader_before_a_pause() {
    let mut late = wiedergabe(2, "Late", "Song", 300000);
    late["ts"] = json!("2024-02-02T12:00:00Z");
    let history = json!([
        wiedergabe(1, "Early", "Song", 420000),
        wiedergabe(1, "Early", "Song", 420000),
        wiedergabe(1, "Early", "Other", 360000),
        late
    ]);
    let header = "\u{feff}Rang;Artist;Minuten;Wiedergaben;Titel\r\n";
    let window = run(history.clone(), &["--window", "30"]);
    assert_eq!(
        fs::read_to_string(window.path().join("Top-10.csv")).unwrap(),
        format!("{header}1;Late;5,00;1;1\r\n")
    );
    let overall = run(history, &[]);
    assert_eq!(
        fs::read_to_string(overall.path().join("Top-30.csv")).unwrap(),
        format!("{header}1;Early;20,00;3;2\r\n2;Late;5,00;1;1\r\n")
    );
}

#[test]
fn second_song_takes_overall_lead_after_a_month() {
    let december = |artist, title, ms| {
        let mut row = wiedergabe(1, artist, title, ms);
        row["ts"] = json!("2023-12-01T12:00:00Z");
        row
    };
    let dir = run(
        json!([
            december("A", "x", 60000),
            december("B", "z", 55000),
            december("B", "z", 55000),
            wiedergabe(1, "A", "y", 60000)
        ]),
        &[],
    );
    let data = read(&dir, "artists.json");
    assert_eq!(data["names"], json!(["A", "B"]));
    assert_eq!(data["days"].as_array().unwrap().len(), 32);
    assert_eq!(data["days"][30][0], json!([1, 110000]));
    assert_eq!(data["days"][31][0], json!([0, 120000]));
    assert_eq!(read(&dir, "standings.json")[0], json!(["A", 120000, 2, 2]));
}
