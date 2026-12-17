use std::{
    fs::{self, File},
    io::{Read, Write},
    process::Command,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
const AUDIO: &str = "Spotify/Streaming_History_Audio_2024.json";

fn archive(names: &[&str]) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for name in names {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(b"[]").unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn only_audio_history_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("raw.zip"), archive(&["video.json", AUDIO])).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_chart-web"))
        .current_dir(dir.path())
        .args(["validate", "raw.zip", "history.zip"])
        .status()
        .unwrap();
    assert!(status.success());
    let mut zip = ZipArchive::new(File::open(dir.path().join("history.zip")).unwrap()).unwrap();
    assert_eq!(zip.len(), 1);
    let mut text = String::new();
    zip.by_name(AUDIO)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "[]");
}

fn rejected(data: &[u8], code: i32, reason: &str) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("raw.zip"), data).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_chart-web"))
        .current_dir(dir.path())
        .args(["validate", "raw.zip", "history.zip"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(code));
    assert!(String::from_utf8(result.stderr).unwrap().contains(reason));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn rejects_broken_archives_and_unsafe_entries() {
    rejected(b"kaputt", 2, "erweiterten Hörverlauf");
    rejected(&archive(&["video.json"]), 2, "Audio");
    for name in ["../bad", "/bad", "bad\\file", "D:bad", "bad\0file"] {
        rejected(&archive(&[AUDIO, name]), 2, "Eintrag");
    }
    let mut duplicate = archive(&[AUDIO, "file1", "file2"]);
    for offset in 0..duplicate.len() - 5 {
        if &duplicate[offset..offset + 5] == b"file2" {
            duplicate[offset + 4] = b'1';
        }
    }
    rejected(&duplicate, 2, "Eintrag");
}

#[test]
fn rejects_false_size_even_with_valid_prefix_crc() {
    let mut data = archive(&[AUDIO]);
    let central = data.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    data[central + 24..central + 28].copy_from_slice(&1u32.to_le_bytes());
    data[central + 16..central + 20].copy_from_slice(&0x2ebb67f1u32.to_le_bytes());
    rejected(&data, 2, "erweiterten Hörverlauf");
}

#[test]
fn packaging_includes_only_named_results_and_stores_video() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("input"), b"private").unwrap();
    fs::write(dir.path().join("film"), b"video").unwrap();
    fs::write(dir.path().join("report"), b"summary").unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_chart-web"))
        .current_dir(dir.path())
        .args([
            "pack",
            "result.zip",
            "chart.mp4",
            "film",
            "stats.csv",
            "report",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut zip = ZipArchive::new(File::open(dir.path().join("result.zip")).unwrap()).unwrap();
    assert_eq!(zip.len(), 2);
    assert_eq!(
        zip.by_name("chart.mp4").unwrap().compression(),
        zip::CompressionMethod::Stored
    );
    let mut text = String::new();
    zip.by_name("stats.csv")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "summary");
}

#[test]
fn expanded_limit_includes_discarded_entries() {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file(AUDIO, SimpleFileOptions::default()).unwrap();
    zip.write_all(b"[]").unwrap();
    zip.start_file("extra", SimpleFileOptions::default())
        .unwrap();
    std::io::copy(&mut std::io::repeat(0).take(499_999_998), &mut zip).unwrap();
    let data = zip.finish().unwrap().into_inner();
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("raw.zip"), &data).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_chart-web"))
        .current_dir(dir.path())
        .args(["validate", "raw.zip", "history.zip"])
        .status()
        .unwrap();
    assert!(status.success());
    let mut zip = ZipWriter::new_append(std::io::Cursor::new(data)).unwrap();
    zip.start_file("overflow", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"x").unwrap();
    rejected(&zip.finish().unwrap().into_inner(), 3, "500 MB");
}

#[cfg(target_os = "linux")]
#[test]
fn supervisor_reaps_detached_children_on_exit_and_cancellation() {
    use std::{io::BufRead, os::unix::fs::PermissionsExt, process::Stdio};
    let dir = tempfile::tempdir().unwrap();
    let node = dir.path().join("node");
    fs::write(
        &node,
        r#"#!/bin/sh
test "$1" = processing.mjs && test "$HOME" = "$2" && test "$TMPDIR" = "$2" || exit 1
setsid sleep 60 &
echo $!
if test "$3" = wait; then wait; fi
exit 22
"#,
    )
    .unwrap();
    fs::set_permissions(node, fs::Permissions::from_mode(0o755)).unwrap();
    for mode in ["wait", "exit"] {
        let mut worker = Command::new(env!("CARGO_BIN_EXE_chart-web"))
            .env("PATH", format!("{}:/usr/bin:/bin", dir.path().display()))
            .args(["supervise", "/work", mode])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let pid = std::io::BufReader::new(worker.stdout.take().unwrap())
            .lines()
            .next()
            .unwrap()
            .unwrap();
        let pipe = worker.stdin.take().unwrap();
        let code = if mode == "wait" {
            drop(pipe);
            1
        } else {
            22
        };
        assert_eq!(worker.wait().unwrap().code(), Some(code));
        assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    }
}

fn split_overall(root: &std::path::Path, timeline: &str, sound: &str) -> std::process::Output {
    fs::write(root.join("artists.json"), timeline).unwrap();
    assert!(
        Command::new("ffmpeg")
            .current_dir(root)
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=s=1080x1920:r=30:d=4.8",
                "-f",
                "lavfi",
                "-i",
                sound,
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "full.mp4",
            ])
            .status()
            .unwrap()
            .success()
    );
    Command::new(env!("CARGO_BIN_EXE_chart-web"))
        .arg("split")
        .arg(root)
        .output()
        .unwrap()
}

#[test]
fn overall_single_year_rejects_short_audio_before_publication() {
    let dir = tempfile::tempdir().unwrap();
    let result = split_overall(
        dir.path(),
        r#"{"date":"2024-01-01","duration":4.8}"#,
        "sine=d=1",
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Ton-Prüfung"));
    assert!(!dir.path().join("films/2024.mp4").exists());
}

#[test]
fn overall_last_year_keeps_the_final_standings() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let result = split_overall(
        root,
        r#"{"date":"2023-12-29","year_cuts":[6],"duration":4.8}"#,
        "sine=d=4.8",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    for (year, frames) in [(2023, "6"), (2024, "138")] {
        let probe = Command::new("ffprobe")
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
            .arg(root.join(format!("films/{year}.mp4")))
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&probe.stdout).trim(), frames);
    }
}
