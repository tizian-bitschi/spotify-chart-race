use serde_json::{Value, json};
use std::io::Write;
use std::process::Command;
use tempfile::NamedTempFile;
use zip::{ZipWriter, write::SimpleFileOptions};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_chart-race"))
}

#[test]
fn help_shows_defaults() {
    let output = cli().args(["history", "--help"]).output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("default: Europe/Berlin"));
    assert!(help.contains("default: minutes"));
}

fn archive(files: &[(&str, String)]) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    let mut zip = ZipWriter::new(&mut file);
    for (name, data) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    file
}

fn wiedergabe(ms: u64) -> Value {
    json!({"ts":"2024-01-31T23:15:00Z","master_metadata_album_artist_name":"Band",
        "master_metadata_track_name":"Echo","ms_played":ms})
}

const AUDIO: &str = "folder/Streaming_History_Audio_1.json";

#[test]
fn summary_counts_duplicates_across_files_in_local_time() {
    let mut earlier = wiedergabe(50000);
    earlier["ts"] = json!("2024-01-30T12:00:00Z");
    let file = archive(&[
        (AUDIO, json!([wiedergabe(50000), earlier]).to_string()),
        (
            "streaming_history_audio_0.JSON",
            format!("\u{feff}{}", json!([wiedergabe(50000)])),
        ),
        ("Streaming_History_Video.json", "ignored".into()),
    ]);
    let output = cli().arg("history").arg(file.path()).output().unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "2024-01-30 to 2024-02-01: 3 qualifying plays"
    );
}

const ECHO: &str = "a9d9fb9e0c6389a1";

fn details(records: Value, args: &[&str]) -> Value {
    let file = archive(&[(AUDIO, records.to_string())]);
    let output = cli()
        .arg("history")
        .arg(file.path())
        .arg("--json")
        .args(args)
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
fn rankings_apply_different_skip_and_duration_rules_before_capping() {
    let mut skipped = wiedergabe(120000);
    skipped["skipped"] = json!(true);
    let mut forward = wiedergabe(31000);
    forward["reason_end"] = json!("fwdbtn");
    let mut missing = wiedergabe(60000);
    missing["master_metadata_track_name"] = Value::Null;
    let mut empty = wiedergabe(60000);
    empty["master_metadata_album_artist_name"] = json!("");
    let mut phone = wiedergabe(60000);
    phone["platform"] = json!("phone");
    let mut web = wiedergabe(60000);
    web["platform"] = json!("web");
    let records = json!([
        wiedergabe(29999),
        wiedergabe(30000),
        wiedergabe(30001),
        skipped,
        forward,
        missing,
        empty,
        phone,
        web
    ]);
    let mut args = vec![
        "--zone",
        "UTC",
        "--exclude-platform",
        "phone",
        "--exclude-platform",
        "web",
    ];
    let mut capped = args.clone();
    capped.extend(["--cap-minutes", "1"]);
    assert_eq!(
        details(records.clone(), &capped)["days"],
        json!({"2024-01-31":{(ECHO):{"plays":3,"ms":121001}}})
    );
    args.extend(["--ranking", "plays"]);
    assert_eq!(
        details(records, &args)["days"],
        json!({"2024-01-31":{(ECHO):{"plays":2,"ms":60001}}})
    );
}

#[test]
fn offline_time_applies_only_within_thirty_days_before_sync() {
    let records: Vec<_> = [
        1704110400_i64,
        1704110400000,
        1704110399,
        1704110399000,
        1706788800,
    ]
    .into_iter()
    .map(|stamp| {
        let mut record = wiedergabe(60000);
        record["ts"] = json!("2024-01-31T12:00:00Z");
        record["offline"] = json!(true);
        record["offline_timestamp"] = json!(stamp);
        record
    })
    .collect();
    assert_eq!(
        details(json!(records), &["--zone", "UTC"])["days"],
        json!({
            "2024-01-01":{(ECHO):{"plays":2,"ms":120000}},
            "2024-01-31":{(ECHO):{"plays":3,"ms":180000}}
        })
    );
}

#[test]
fn same_song_keeps_one_key_and_all_valid_ids_in_frequency_order() {
    let mut first = wiedergabe(120000);
    first["master_metadata_album_album_name"] = json!("Original");
    first["spotify_track_uri"] = json!("spotify:track:aaaaaaaaaaaaaaaaaaaaaa");
    let mut second = wiedergabe(120000);
    second["master_metadata_album_album_name"] = json!("Neu");
    second["spotify_track_uri"] = json!("spotify:track:bbbbbbbbbbbbbbbbbbbbbb");
    let mut invalid = second.clone();
    invalid["spotify_track_uri"] = json!("spotify:track:invalid");
    let history = details(json!([first, second, second, invalid]), &[]);
    assert_eq!(
        history["days"]["2024-02-01"][ECHO],
        json!({"plays":4,"ms":480000})
    );
    assert_eq!(
        history["tracks"],
        json!({(ECHO):{
            "artist":"Band","title":"Echo","album":"Neu",
            "ids":["bbbbbbbbbbbbbbbbbbbbbb","aaaaaaaaaaaaaaaaaaaaaa"],
            "spotify_url":"https://open.spotify.com/track/bbbbbbbbbbbbbbbbbbbbbb"
        }})
    );
}

#[test]
fn invalid_inputs_explain_failure_without_printing_history() {
    fn fails(file: &NamedTempFile, args: &[&str], message: &str) {
        let output = cli()
            .arg("history")
            .arg(file.path())
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(message), "{error}");
        assert!(!error.contains("Echo"));
    }
    fails(&NamedTempFile::new().unwrap(), &[], "Invalid ZIP");
    fails(&archive(&[]), &[], "No qualifying tracks");
    fails(
        &archive(&[(AUDIO, "[".into())]),
        &[],
        "Invalid audio history JSON",
    );
    fails(
        &archive(&[(AUDIO, json!([wiedergabe(30000)]).to_string())]),
        &[],
        "No qualifying tracks",
    );
    let mut invalid_duration = wiedergabe(60000);
    invalid_duration["ms_played"] = json!("60000");
    for invalid in [Value::Null, invalid_duration] {
        let mixed = archive(&[(AUDIO, json!([wiedergabe(60000), invalid]).to_string())]);
        fails(&mixed, &["--json"], "Invalid audio history record");
    }
    for (field, value) in [
        ("master_metadata_track_name", json!(42)),
        ("master_metadata_album_artist_name", json!(42)),
        ("master_metadata_album_album_name", json!(["album"])),
        ("spotify_track_uri", json!(42)),
    ] {
        let mut invalid = wiedergabe(60000);
        invalid[field] = value;
        let mixed = archive(&[(AUDIO, json!([wiedergabe(60000), invalid]).to_string())]);
        fails(&mixed, &["--json"], field);
    }
    let mut bad = wiedergabe(60000);
    bad["ts"] = json!("bad");
    fails(
        &archive(&[(AUDIO, json!([bad]).to_string())]),
        &[],
        "Invalid timestamp",
    );
    let file = archive(&[(AUDIO, json!([wiedergabe(60000)]).to_string())]);
    fails(&file, &["--zone", "unknown"], "--zone");
    fails(&file, &["--ranking", "count"], "--ranking");
    fails(&file, &["--cap-minutes", "0"], "--cap-minutes");
    fails(
        &file,
        &["--ranking", "plays", "--cap-minutes", "1"],
        "--cap-minutes",
    );
}

#[test]
fn copied_binary_runs_alone_with_an_archive() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir
        .path()
        .join(format!("chart-race{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_chart-race"), &exe).unwrap();
    let file = archive(&[(
        AUDIO,
        json!([wiedergabe(60000), wiedergabe(60000)]).to_string(),
    )]);
    std::fs::copy(file.path(), dir.path().join("history.zip")).unwrap();
    let output = Command::new(exe)
        .current_dir(dir.path())
        .env("PATH", "")
        .args(["history", "history.zip"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "2024-02-01 to 2024-02-01: 2 qualifying plays"
    );
}

fn synced(offline: bool, stamp: Value) -> Value {
    let mut record = wiedergabe(31000);
    record["ts"] = json!("2024-01-03T12:00:00Z");
    record["offline"] = json!(offline);
    record["offline_timestamp"] = stamp;
    record
}

#[test]
fn offline_seconds_and_milliseconds_use_local_new_year() {
    let rows = json!([
        synced(true, json!(1704066300)),
        synced(true, json!(1704066300500_i64))
    ]);
    assert_eq!(
        details(rows, &[])["days"],
        json!({"2024-01-01":{(ECHO):{"plays":2,"ms":62000}}})
    );
}

#[test]
fn invalid_or_online_offline_timestamp_uses_sync_day() {
    let mut rows: Vec<_> = [
        Value::Null,
        json!(0),
        json!("invalid"),
        json!(1704412800),
        json!(946684800),
    ]
    .into_iter()
    .map(|stamp| synced(true, stamp))
    .collect();
    rows.push(synced(false, json!(1704067200)));
    assert_eq!(
        details(json!(rows), &[])["days"],
        json!({"2024-01-03":{(ECHO):{"plays":6,"ms":186000}}})
    );
}

#[test]
fn exact_platform_filter_is_optional() {
    let rows = ["phone", "phone 2", "desktop"].map(|platform| {
        let mut row = wiedergabe(if platform == "phone 2" { 61000 } else { 60000 });
        row["platform"] = json!(platform);
        row
    });
    assert_eq!(
        details(json!(rows), &[])["days"]["2024-02-01"][ECHO]["plays"],
        3
    );
    assert_eq!(
        details(
            json!(rows),
            &[
                "--exclude-platform",
                "phone",
                "--exclude-platform",
                "desktop"
            ]
        )["days"]["2024-02-01"][ECHO],
        json!({"plays":1,"ms":61000})
    );
}
