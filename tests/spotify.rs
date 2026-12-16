use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    process::{Command, Output},
    thread,
};

const ID: &str = "aaaaaaaaaaaaaaaaaaaaaa";

fn jpeg() -> Vec<u8> {
    let mut data = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut data)
        .encode(&[10, 20, 30], 1, 1, image::ExtendedColorType::Rgb8)
        .unwrap();
    data
}
fn mp3(id: &str) -> Vec<u8> {
    let result = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.1",
            "-metadata",
            &format!("title={id}"),
            "-f",
            "mp3",
            "pipe:1",
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    result.stdout
}

fn embed(entity: Value) -> Vec<u8> {
    let data = json!({"props":{"pageProps":{"state":{"data":{"entity":entity}}}}});
    format!(r#"<script id="__NEXT_DATA__">{data}</script>"#).into_bytes()
}

fn run(
    dir: &Path,
    args: &[&str],
    respond: impl Fn(&str) -> (u16, Vec<u8>),
) -> (Output, Vec<String>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_chart-race"))
        .env(
            "CHART_RACE_SPOTIFY_TEST_PORT",
            server.local_addr().unwrap().port().to_string(),
        )
        .current_dir(dir)
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut paths = Vec::new();
    while child.try_wait().unwrap().is_none() {
        if let Ok((mut stream, _)) = server.accept() {
            stream.set_nonblocking(false).unwrap();
            let mut buf = [0; 4096];
            let size = stream.read(&mut buf).unwrap();
            let request = std::str::from_utf8(&buf[..size]).unwrap();
            let path = request.split_whitespace().nth(1).unwrap();
            paths.push(path.to_owned());
            let (status, body) = respond(path);
            write!(
                stream,
                "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(&body).unwrap();
        } else {
            thread::sleep(std::time::Duration::from_millis(5))
        }
    }
    (child.wait_with_output().unwrap(), paths)
}

#[test]
fn album_link_sends_only_id_and_selects_largest_cover() {
    let tmp = tempfile::tempdir().unwrap();
    let (out, paths) = run(
        tmp.path(),
        &[
            "cover",
            &format!("https://open.spotify.com/intl-de/album/{ID}?si=private"),
        ],
        |path| {
            if path.starts_with("/embed/") {
                (
                    200,
                    embed(
                        json!({"visualIdentity":{"image":[{"url":"https://i.scdn.co/small"},{"url":"https://i.scdn.co/large","maxWidth":600,"maxHeight":600}]}}),
                    ),
                )
            } else {
                (200, jpeg())
            }
        },
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(paths, [format!("/embed/album/{ID}"), "/large".into()]);
    assert_eq!(
        fs::read(tmp.path().join(format!("{ID}-cover.jpg"))).unwrap(),
        jpeg()
    );
}
fn success(path: &str) -> (u16, Vec<u8>) {
    let id = path.rsplit('/').next().unwrap();
    (
        200,
        if path.starts_with("/embed/") {
            embed(
                json!({"audioPreview":{"url":format!("https://p.scdn.co/mp3-preview/{id}")},"visualIdentity":{"image":[{"url":format!("https://i.scdn.co/{id}")}]}}),
            )
        } else if path.starts_with("/mp3-preview/") {
            mp3(id)
        } else {
            jpeg()
        },
    )
}

#[test]
fn preview_accepts_uri_and_protects_existing_file() {
    let tmp = tempfile::tempdir().unwrap();
    let args = ["preview", &format!("spotify:track:{ID}"), "-o", "test.mp3"];
    let (out, _) = run(tmp.path(), &args, success);
    assert!(out.status.success(), "{out:?}");
    let (out, paths) = run(tmp.path(), &args, success);
    assert!(!out.status.success());
    assert!(paths.is_empty());
    assert_eq!(fs::read(tmp.path().join("test.mp3")).unwrap(), mp3(ID));
}

#[test]
fn invalid_responses_do_not_create_files() {
    for cmd in ["preview", "cover"] {
        for data in [
            vec![],
            embed(json!({})),
            embed(
                json!({"visualIdentity":{"image":[{"url":"https://fake.invalid/img"}]},"audioPreview":{"url":"https://p.scdn.co/mp3-preview/../other"}}),
            ),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let (out, paths) = run(tmp.path(), &[cmd, ID], |_| (200, data.clone()));
            assert!(!out.status.success());
            assert_eq!(paths.len(), 1);
            assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
        }
        let tmp = tempfile::tempdir().unwrap();
        let (out, paths) = run(tmp.path(), &[cmd, ID], |path| {
            if path.starts_with("/embed/") {
                success(path)
            } else {
                (200, b"invalid".to_vec())
            }
        });
        assert!(!out.status.success());
        assert_eq!(paths.len(), 2);
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
    }
}
const A: &str = "aaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccc";
const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbb";
const IMPORT: &[&str] = &["spotify-import", "data.json", "--media", "."];

fn charts(dir: &Path, weeks: Value) {
    fs::write(
        dir.join("data.json"),
        json!({"weeks":weeks,"tracks":{
        (A):{"artist":"Private","album":"Private","ids":["../unsafe",ID]},
        (B):{"artist":"Private","album":"Private","ids":[OTHER]},
        (C):{"artist":"Private","album":"Private","ids":[]}
        }})
        .to_string(),
    )
    .unwrap();
    fs::write(dir.join("offsets.json"), json!({(A):2,(B):0}).to_string()).unwrap();
}

#[test]
fn import_uses_later_song_and_fills_gaps_on_repeat() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    charts(dir, json!([{"rows":[{"k":A},{"k":C},{"k":B}]}]));
    let (out, paths) = run(dir, IMPORT, |path| {
        if path == format!("/embed/track/{ID}") {
            (200, embed(json!({})))
        } else {
            success(path)
        }
    });
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("Missing aaaaaaaaaaaaaaaa audio"));
    assert!(!paths.iter().any(|p| p.contains("mp3-preview")));
    for k in [A, B, C] {
        assert_eq!(fs::read(dir.join(format!("{k}.jpg"))).unwrap(), jpeg());
    }
    fs::remove_file(dir.join(format!("{C}.jpg"))).unwrap();
    fs::write(dir.join(format!("{A}.mp3")), b"local").unwrap();
    let (out, paths) = run(dir, IMPORT, success);
    assert!(out.status.success(), "{out:?}");
    assert!(paths.is_empty());
    assert_eq!(fs::read(dir.join(format!("{C}.jpg"))).unwrap(), jpeg());
}

#[test]
fn block_stops_every_following_request() {
    for status in [403, 429] {
        let tmp = tempfile::tempdir().unwrap();
        charts(tmp.path(), json!([{"rows":[{"k":A}]},{"rows":[{"k":B}]}]));
        let (out, paths) = run(tmp.path(), IMPORT, |_| (status, vec![]));
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains(&format!("HTTP {status}")));
        assert_eq!(paths, [format!("/embed/track/{ID}")]);
    }
}

fn update(dir: &Path, change: impl FnOnce(&mut Value)) {
    let path = dir.join("data.json");
    let mut data: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    change(&mut data);
    fs::write(path, data.to_string()).unwrap();
}

#[test]
fn separate_albums_and_daily_window() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut days = vec![json!({"rows":[]}); 15];
    days[6] = json!({"rows":[{"k":C}]});
    days[14] = days[6].clone();
    days[7] = json!({"rows":[{"k":A}]});
    days[13] = json!({"rows":[{"k":B}]});
    charts(dir, json!(days));
    update(dir, |data| {
        data["days_per_sample"] = json!(1);
        data["tracks"][B]["artist"] = json!("Another");
    });
    let (out, paths) = run(
        dir,
        &[
            "spotify-import",
            "data.json",
            "--media",
            ".",
            "--start",
            "1",
            "--weeks",
            "1",
        ],
        success,
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(paths.len(), 8);
    for (k, id) in [(A, ID), (B, OTHER)] {
        assert_eq!(fs::read(dir.join(format!("{id}.mp3"))).unwrap(), mp3(id));
        assert_eq!(fs::read(dir.join(format!("{k}.jpg"))).unwrap(), jpeg());
    }
    assert!(!dir.join(format!("{C}.jpg")).exists());
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(dir.join("offsets.json")).unwrap()).unwrap(),
        json!({(A):2,(B):0})
    );
}

#[test]
fn cover_shared_in_both_orders_without_id() {
    for rows in [[A, C], [C, A]] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        charts(dir, json!([{"rows":[{"k":rows[0]},{"k":rows[1]}]}]));
        let (out, _) = run(dir, IMPORT, success);
        assert!(out.status.success(), "{out:?}");
        for k in rows {
            assert_eq!(fs::read(dir.join(format!("{k}.jpg"))).unwrap(), jpeg());
        }
    }
}

#[test]
fn local_formats_and_alternate_ids_survive() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    charts(dir, json!([{"rows":[{"k":A},{"k":B},{"k":C}]}]));
    update(dir, |data| data["tracks"][A]["ids"] = json!([ID, OTHER]));
    fs::write(dir.join(format!("{OTHER}.flac")), b"local").unwrap();
    fs::write(dir.join(format!("{A}.jpeg")), jpeg()).unwrap();
    fs::write(dir.join(format!("{B}.png")), b"png").unwrap();
    let (out, paths) = run(dir, IMPORT, success);
    assert!(out.status.success(), "{out:?}");
    assert!(paths.is_empty());
    assert!(!dir.join(format!("{B}.jpeg")).exists());
    assert_eq!(fs::read(dir.join(format!("{B}.png"))).unwrap(), b"png");
    assert_eq!(fs::read(dir.join(format!("{C}.jpeg"))).unwrap(), jpeg());
}

#[test]
fn no_cover_shared_across_artists_or_empty_albums() {
    for empty in [true, false] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        charts(dir, json!([{"rows":[{"k":A},{"k":C}]}]));
        update(dir, |data| {
            if empty {
                for k in [A, C] {
                    data["tracks"][k]["album"] = json!("");
                }
            } else {
                data["tracks"][C]["artist"] = json!("Another");
            }
        });
        let (out, _) = run(dir, IMPORT, success);
        assert!(out.status.success(), "{out:?}");
        assert!(dir.join(format!("{A}.jpg")).exists());
        assert!(!dir.join(format!("{C}.jpg")).exists());
    }
}

#[test]
fn ffmpeg_picks_first_steady_section_and_preserves_known_start() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    charts(dir, json!([{"rows":[{"k":C}]}]));
    let wav = dir.join(format!("{C}.wav"));
    assert!(
        Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=8000:cl=mono",
                "-t",
                "6"
            ])
            .arg(wav)
            .status()
            .unwrap()
            .success()
    );
    let (out, paths) = run(dir, IMPORT, success);
    assert!(out.status.success(), "{out:?}");
    assert!(paths.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(dir.join("offsets.json")).unwrap()).unwrap(),
        json!({(A):2,(B):0,(C):0.5})
    );
}

#[test]
fn truncated_media_are_discarded_before_trying_next_id() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    charts(dir, json!([{"rows":[{"k":A}]}]));
    update(dir, |data| data["tracks"][A]["ids"] = json!([ID, OTHER]));
    let (out, _) = run(dir, IMPORT, |path| {
        if path == format!("/mp3-preview/{ID}") {
            (200, b"ID3".to_vec())
        } else if path == format!("/{ID}") {
            (200, b"\x89PNG\r\n\x1a\n".to_vec())
        } else {
            success(path)
        }
    });
    assert!(out.status.success(), "{out:?}");
    for ext in ["mp3", "png"] {
        assert!(!dir.join(format!("{ID}.{ext}")).exists());
    }
    assert_eq!(
        fs::read(dir.join(format!("{OTHER}.mp3"))).unwrap(),
        success(&format!("/mp3-preview/{OTHER}")).1
    );
    assert_eq!(fs::read(dir.join(format!("{A}.jpg"))).unwrap(), jpeg());
}

#[test]
fn partial_http_response_retries_even_if_audio_decodes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    charts(dir, json!([{"rows":[{"k":A}]}]));
    update(dir, |data| data["tracks"][A]["ids"] = json!([ID, OTHER]));
    let (out, paths) = run(dir, IMPORT, |path| {
        if path == format!("/mp3-preview/{ID}") {
            (206, mp3(ID))
        } else {
            success(path)
        }
    });
    assert!(out.status.success(), "{out:?}");
    assert!(paths.contains(&format!("/mp3-preview/{ID}")));
    assert!(!dir.join(format!("{ID}.mp3")).exists());
    assert_eq!(
        fs::read(dir.join(format!("{OTHER}.mp3"))).unwrap(),
        mp3(OTHER)
    );
}
