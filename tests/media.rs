use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
mod common;

const SONG: &str = "a9d9fb9e0c6389a1";
const ARTIST: &str = "0bd9cec57e506e1c";
const A: &str = "AAAAAAAAAAAAAAAAAAAAAA";
const B: &str = "BBBBBBBBBBBBBBBBBBBBBB";

fn archive(dir: &Path, songs: &[(&str, &str, u64)]) {
    let rows = songs
        .iter()
        .map(|(title, id, ms)| {
            json!({
                "ts": "2024-01-31T23:15:00Z",
                "master_metadata_album_artist_name": "Band",
                "master_metadata_track_name": title,
                "ms_played": ms,
                "spotify_track_uri": format!("spotify:track:{id}")
            })
        })
        .collect();
    common::write_history(dir.join("history.zip"), &Value::Array(rows));
}

fn inspect(dir: &Path) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_chart-race"))
        .current_dir(dir)
        .args(["media", "history.zip"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn song_key_precedes_ids_and_missing_images_are_explicit() {
    let dir = tempfile::tempdir().unwrap();
    archive(dir.path(), &[("Echo", A, 60000)]);
    let media = dir.path().join("media");
    fs::create_dir(&media).unwrap();
    for file in [
        format!("{A}.mp3"),
        format!("{SONG}.m4a"),
        format!("{SONG}.wav"),
    ] {
        fs::write(media.join(file), b"audio").unwrap();
    }
    let report = inspect(dir.path());
    assert_eq!(
        report["songs"][SONG],
        json!({"artist":"Band","title":"Echo","recording":format!("{SONG}.m4a"),"cover":null,"start_s":0.0})
    );
    assert_eq!(
        report["artists"][ARTIST],
        json!({"name":"Band","portrait":null})
    );
}

#[test]
fn refreshes_ids_images_and_offsets_without_modifying_sources() {
    let dir = tempfile::tempdir().unwrap();
    archive(
        dir.path(),
        &[("Echo", B, 60000), ("Echo", A, 60000), ("Echo", A, 60000)],
    );
    let media = dir.path().join("media");
    let portraits = dir.path().join("portraits");
    fs::create_dir(&media).unwrap();
    fs::create_dir(&portraits).unwrap();
    let offsets = format!("\u{feff}{{\"{SONG}\":1.75}}");
    fs::write(media.join("offsets.json"), &offsets).unwrap();
    for file in [format!("{B}.mp3"), format!("{A}.mp4"), format!("{B}.jpeg")] {
        fs::write(media.join(file), b"source").unwrap();
    }
    for file in [
        format!("{ARTIST}.png"),
        format!("{ARTIST}.webp"),
        format!("{B}.jpg"),
    ] {
        fs::write(portraits.join(file), b"image").unwrap();
    }
    let report = inspect(dir.path());
    assert_eq!(report["songs"][SONG]["recording"], format!("{A}.mp4"));
    assert_eq!(report["songs"][SONG]["cover"], format!("{B}.jpeg"));
    assert_eq!(
        report["artists"][ARTIST]["portrait"],
        format!("{ARTIST}.png")
    );
    assert_eq!(report["songs"][SONG]["start_s"], 1.75);
    fs::remove_file(media.join(format!("{A}.mp4"))).unwrap();
    for ext in ["png", "webp"] {
        fs::remove_file(portraits.join(format!("{ARTIST}.{ext}"))).unwrap();
    }
    let report = inspect(dir.path());
    assert_eq!(report["songs"][SONG]["recording"], format!("{B}.mp3"));
    assert_eq!(report["artists"][ARTIST]["portrait"], format!("{B}.jpg"));
    assert_eq!(
        fs::read_to_string(media.join("offsets.json")).unwrap(),
        offsets
    );
    assert_eq!(fs::read(media.join(format!("{B}.mp3"))).unwrap(), b"source");
}

#[test]
fn portrait_uses_all_songs_by_duration_then_encounter_order() {
    let dir = tempfile::tempdir().unwrap();
    let portraits = dir.path().join("portraits");
    fs::create_dir(&portraits).unwrap();
    for id in [A, B] {
        fs::write(portraits.join(format!("{id}.jpg")), b"image").unwrap();
    }
    for (songs, expected) in [
        ([("Echo", A, 60000), ("Sky", B, 60000)], A),
        ([("Sky", B, 60000), ("Echo", A, 60000)], B),
        ([("Echo", A, 60000), ("Sky", B, 60001)], B),
    ] {
        archive(dir.path(), &songs);
        let report = inspect(dir.path());
        assert_eq!(
            report["artists"][ARTIST]["portrait"],
            format!("{expected}.jpg")
        );
    }
    assert!(!dir.path().join("media").exists());
}

#[test]
fn invalid_offsets_report_the_file_and_fail_without_partial_output() {
    let dir = tempfile::tempdir().unwrap();
    archive(dir.path(), &[("Echo", A, 60000)]);
    fs::write(dir.path().join("offsets.json"), b"{").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_chart-race"))
        .current_dir(dir.path())
        .args(["media", "history.zip", "--media", "."])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("offsets.json"));
}

#[test]
fn string_offsets_fail_consistently_in_media_and_spotify_import() {
    let dir = tempfile::tempdir().unwrap();
    archive(dir.path(), &[("Echo", A, 60000)]);
    fs::write(
        dir.path().join("charts.json"),
        r#"{"tracks":{},"weeks":[]}"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("offsets.json"),
        json!({(SONG):"1.2"}).to_string(),
    )
    .unwrap();
    let check = |command, input| {
        let out = Command::new(env!("CARGO_BIN_EXE_chart-race"))
            .current_dir(dir.path())
            .args([command, input, "--media", "."])
            .output()
            .unwrap();
        assert!(!out.status.success(), "{command}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("Invalid offsets.json"));
        out.stderr
    };
    assert_eq!(
        check("media", "history.zip"),
        check("spotify-import", "charts.json")
    );
}
