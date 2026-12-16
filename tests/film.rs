use serde::Deserialize;
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

mod common;

fn checked(cmd: &Command, output: Output) -> Vec<u8> {
    assert!(
        output.status.success(),
        "{cmd:?} returned {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn run(cmd: &mut Command) -> Vec<u8> {
    let output = cmd.output().unwrap_or_else(|err| panic!("{cmd:?}: {err}"));
    checked(cmd, output)
}

fn render(dir: &Path) {
    let fixture: Value = serde_json::from_str(include_str!("../reference/film.json")).unwrap();
    common::write_history(dir.join("history.zip"), &fixture["history"]);
    run(Command::new("ffmpeg").current_dir(dir).args([
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "aevalsrc=0.1*sin(2*PI*(220*t+20*t*t)):d=14",
        "AAAAAAAAAAAAAAAAAAAAAA.wav",
    ]));
    let cli = env!("CARGO_BIN_EXE_chart-race");
    run(Command::new(cli).current_dir(dir).args([
        "artists",
        "history.zip",
        "--out",
        ".",
        "--media",
        ".",
        "--window",
        "30",
        "--seconds-per-day",
        "1",
    ]));

    // Reproduce an older export that lacked explicit mode and ranking.
    let path = dir.join("charts.json");
    let mut charts: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for field in ["artist_mode", "ranking"] {
        charts.as_object_mut().unwrap().remove(field).unwrap();
    }
    fs::write(path, serde_json::to_vec(&charts).unwrap()).unwrap();
    run(Command::new(cli).current_dir(dir).args([
        "export",
        "charts.json",
        "--out",
        "export",
        "--media",
        ".",
    ]));
}

fn frame(path: &Path, time: f64) -> Vec<u8> {
    let bytes = run(Command::new("ffmpeg")
        .args(["-v", "error", "-ss", &time.to_string(), "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-pix_fmt", "gray", "-f", "rawvideo", "-"]));
    assert_eq!(bytes.len(), 1080 * 1920, "{path:?}: {time}s");
    bytes
}

fn pipe(cmd: &mut Command, input: &[u8]) -> Vec<u8> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|err| panic!("{cmd:?}: {err}"));
    let written = child.stdin.take().unwrap().write_all(input);
    let bytes = checked(cmd, child.wait_with_output().unwrap());
    written.unwrap();
    bytes
}

fn label(frame: &[u8], crop: &str, digits: bool) -> String {
    let png = pipe(
        Command::new("ffmpeg").args([
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-s",
            "1080x1920",
            "-pix_fmt",
            "gray",
            "-i",
            "-",
            "-vf",
            &format!("crop={crop},scale=iw*3:ih*3"),
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "-",
        ]),
        frame,
    );
    let mut ocr = Command::new("tesseract");
    ocr.args(["stdin", "stdout", "--psm", "7"]);
    if digits {
        ocr.args(["-c", "tessedit_char_whitelist=0123456789"]);
    }
    String::from_utf8(pipe(&mut ocr, &png))
        .unwrap()
        .trim()
        .to_uppercase()
}

fn samples(path: &Path) -> Vec<i16> {
    run(Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-ac", "1", "-ar", "24000", "-f", "s16le", "-"]))
    .chunks_exact(2)
    .map(|p| i16::from_le_bytes([p[0], p[1]]))
    .collect()
}

// Count positive zero crossings over 200 ms, including samples up to the cut.
fn frequency(audio: &[i16], seconds: f64) -> i32 {
    let center = (seconds * 24000.).round() as usize;
    5 * audio[center - 2400..center + 2400]
        .windows(2)
        .filter(|pair| pair[0] <= 0 && pair[1] > 0)
        .count() as i32
}

#[test]
#[ignore = "requires HyperFrames, Chrome, FFmpeg, FFprobe and Tesseract (eng)"]
fn jahreswechsel() {
    let dir = tempfile::tempdir().unwrap();
    render(dir.path());
    let out = dir.path().join("export");
    let full = out.join("Chart-Race-2023-2024.mp4");
    let december = out.join("2023.mp4");
    let january = out.join("2024.mp4");
    for (path, seconds) in [(&full, 12.), (&december, 6.), (&january, 6.)] {
        let probe: Value = serde_json::from_slice(&run(Command::new("ffprobe")
            .args(["-v", "error", "-show_streams", "-of", "json"])
            .arg(path)))
        .unwrap();
        let stream = |kind: &str| {
            probe["streams"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["codec_type"] == kind)
                .unwrap_or_else(|| panic!("{path:?}: missing {kind}"))
        };
        let video = stream("video");
        assert_eq!(video["width"], 1080);
        assert_eq!(video["height"], 1920);
        assert_eq!(video["avg_frame_rate"], "30/1");
        for (kind, tolerance) in [("video", 0.12), ("audio", 0.15)] {
            let duration = stream(kind)["duration"]
                .as_str()
                .unwrap()
                .parse::<f64>()
                .unwrap();
            assert!(
                (duration - seconds).abs() < tolerance,
                "{path:?}: {kind} {duration}s"
            );
        }
    }

    for (path, offset, cut, rest, day, month, crop, second, third) in [
        (
            &december,
            0.,
            179. / 30.,
            5.5,
            "31",
            "DEC 2023",
            "270:60:410:168",
            "BLUE",
            "GREEN",
        ),
        (
            &january,
            6.,
            0.,
            0.5,
            "01",
            "JAN 2024",
            "270:60:740:168",
            "GREEN",
            "BLUE",
        ),
    ] {
        let read = |time| {
            let pixels = frame(path, time);
            assert!(
                pixels == frame(&full, offset + time),
                "{path:?}: frame differs at {time}s"
            );
            assert_eq!(label(&pixels, "56:40:692:251", true), day);
            pixels
        };
        assert_eq!(label(&read(cut), crop, false), month);
        // The lower two ranks cross at midnight. Read them at rest.
        let pixels = read(rest);
        assert_eq!(label(&pixels, "390:100:495:478", false), "ARTIST");
        assert_eq!(label(&pixels, "300:40:262:795", false), second);
        assert_eq!(label(&pixels, "300:40:262:889", false), third);
    }

    #[derive(Deserialize)]
    struct Cue {
        start_s: f64,
        end_s: f64,
        source_s: f64,
    }
    let cues: Vec<_> = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(out.join("Musikeinsaetze.csv"))
        .unwrap()
        .deserialize::<Cue>()
        .map(|row| {
            let c = row.unwrap();
            (c.start_s, c.end_s, c.source_s)
        })
        .collect();
    assert_eq!(cues, [(0., 10., 1.25), (10., 12., 1.25)]);

    let full = samples(&full);
    let december = samples(&december);
    let january = samples(&january);
    // The source rises from 220 Hz by 40 Hz per second and restarts 1.25s in.
    for (time, expected, annual, local) in [
        (5.9, 506, &december, 5.9),
        (6.1, 514, &january, 0.1),
        (9.5, 650, &january, 3.5),
        (10.5, 290, &january, 4.5),
    ] {
        let hz = frequency(&full, time);
        let part = frequency(annual, local);
        assert!(
            (hz - expected).abs() <= 5,
            "{time}s: {hz} Hz, expected {expected} Hz"
        );
        assert!(
            (part - hz).abs() <= 5,
            "{time}s: annual {part} Hz, full {hz} Hz"
        );
    }
}
