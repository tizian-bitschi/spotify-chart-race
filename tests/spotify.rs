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
mod common;

#[test]
fn artist_songs_with_different_titles_share_one_preview() {
    let cache = tempfile::tempdir().unwrap();
    for requests in [2, 0] {
        let dir = tempfile::tempdir().unwrap();
        let history = ["First", "Second"].map(|title| {
            json!({
                "ts":"2024-01-01T12:00:00Z", "ms_played":60000,
                "master_metadata_album_artist_name":"West", "master_metadata_track_name":title,
                "spotify_track_uri":format!("spotify:track:{ID}")
            })
        });
        common::write_history(dir.path().join("history.zip"), &json!(history));
        let (out, paths) = run_with_cache(
            dir.path(),
            &["artists", "history.zip", "--import-previews"],
            Some((cache.path(), 10000)),
            |path, stream| send(stream, success(path)),
        );
        assert!(out.status.success(), "{out:?}");
        assert_eq!(paths.len(), requests);
        assert_eq!(
            fs::read(dir.path().join(format!("media/{ID}.mp3"))).unwrap(),
            mp3(ID)
        );
    }
}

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
    run_server(dir, args, |path, stream| send(stream, respond(path)))
}

fn send(mut stream: std::net::TcpStream, (status, body): (u16, Vec<u8>)) {
    write!(
        stream,
        "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(&body).unwrap();
}

fn run_server(
    dir: &Path,
    args: &[&str],
    serve: impl FnMut(&str, std::net::TcpStream),
) -> (Output, Vec<String>) {
    run_with_cache(dir, args, None, serve)
}

fn run_with_cache(
    dir: &Path,
    args: &[&str],
    cache: Option<(&Path, usize)>,
    mut serve: impl FnMut(&str, std::net::TcpStream),
) -> (Output, Vec<String>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_chart-race"));
    command.env_remove("CHART_RACE_CACHE");
    if let Some((folder, bytes)) = cache {
        command
            .env("CHART_RACE_CACHE", folder)
            .env("CHART_RACE_CACHE_BYTES", bytes.to_string());
    }
    let mut child = command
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
            serve(path, stream);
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

fn cached_cover(cache: &Path, limit: usize, letter: &str) -> usize {
    let job = tempfile::tempdir().unwrap();
    let (out, requests) = run_with_cache(
        job.path(),
        &["cover", &letter.repeat(22), "-o", "cover.jpg"],
        Some((cache, limit)),
        |path, stream| send(stream, success(path)),
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(fs::read(job.path().join("cover.jpg")).unwrap(), jpeg());
    requests.len()
}

#[test]
fn least_recently_used_cover_is_evicted() {
    let cache = tempfile::tempdir().unwrap();
    let fetch = |letter| cached_cover(cache.path(), 2 * jpeg().len(), letter);
    assert_eq!(
        ["a", "b", "a", "c", "a", "b"].map(fetch),
        [2, 2, 0, 2, 0, 2]
    );
}

#[test]
fn zero_limit_evicts_all_covers_and_keeps_new_downloads_out_of_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path();
    let limit = 2 * jpeg().len();
    assert_eq!(cached_cover(cache, limit, "a"), 2);
    assert_eq!(cached_cover(cache, limit, "b"), 2);
    assert_eq!(cached_cover(cache, 0, "b"), 2);
    assert!(fs::read_dir(cache).unwrap().next().is_none());
}

#[test]
fn lower_limit_applies_even_on_a_hit_and_oversize_previews_stay_private() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path();
    let limit = jpeg().len();
    assert_eq!(cached_cover(cache, 2 * limit, "a"), 2);
    assert_eq!(cached_cover(cache, 2 * limit, "b"), 2);
    assert_eq!(cached_cover(cache, limit, "b"), 0);
    assert_eq!(cached_cover(cache, 2 * limit, "a"), 2);

    let job = tempfile::tempdir().unwrap();
    assert!(mp3(ID).len() > limit);
    let (out, _) = run_with_cache(
        job.path(),
        &["preview", ID, "-o", "song.mp3"],
        Some((cache, limit)),
        |path, stream| send(stream, success(path)),
    );
    assert!(out.status.success(), "{out:?}");
    assert_eq!(fs::read(job.path().join("song.mp3")).unwrap(), mp3(ID));
    assert_eq!(
        fs::read_dir(cache)
            .unwrap()
            .map(|file| file.unwrap().metadata().unwrap().len())
            .sum::<u64>(),
        limit as u64
    );
    assert_eq!(cached_cover(cache, limit, "a"), 0);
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

const PHOTOS: &[&str] = &["artist-photos", "profiles.json", "--out", "photos"];

#[test]
fn cached_portraits_distinguish_artists_with_the_same_name() {
    let cache = tempfile::tempdir().unwrap();
    let other = "bbbbbbbbbbbbbbbbbbbbbb";
    for (track, artist, hit) in [(ID, other, false), (other, ID, false), (ID, other, true)] {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(
            tmp.path().join("profiles.json"),
            json!({"1234567890abcdef":{"name":"West","ids":[track]}}).to_string(),
        )
        .unwrap();
        let (out, paths) = run_with_cache(
            tmp.path(),
            PHOTOS,
            Some((cache.path(), 10000)),
            |path, stream| {
                if path.starts_with("/embed/track/") {
                    send(
                        stream,
                        (
                            200,
                            embed(
                                json!({"artists":[{"name":"West","uri":format!("spotify:artist:{artist}")}]}),
                            ),
                        ),
                    );
                } else {
                    send(stream, success(path));
                }
            },
        );
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            fs::read(tmp.path().join("photos/1234567890abcdef.jpg")).unwrap(),
            jpeg()
        );
        if hit {
            assert!(paths.is_empty());
        } else {
            assert_eq!(
                paths,
                [
                    format!("/embed/track/{track}"),
                    format!("/embed/artist/{artist}"),
                    format!("/{artist}")
                ]
            );
        }
    }
}

#[test]
fn portrait_matches_artist_by_name_after_missing_song() {
    let tmp = tempfile::tempdir().unwrap();
    let next = "bbbbbbbbbbbbbbbbbbbbbb";
    fs::write(
        tmp.path().join("profiles.json"),
        format!(
            "\u{feff}{}",
            json!({"1234567890abcdef":{"name":"Straße","ids":[null,"bad",ID,next]}})
        ),
    )
    .unwrap();
    let (out, paths) = run(tmp.path(), PHOTOS, |path| {
        if path == format!("/embed/track/{ID}") {
            return (404, vec![]);
        }
        if path.starts_with("/embed/track/") {
            return (
                200,
                embed(
                    json!({"artists":[{"name":"Guest","uri":format!("spotify:artist:{next}")},{"name":"STRASSE","uri":format!("spotify:artist:{ID}")}]}),
                ),
            );
        }
        success(path)
    });
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        paths,
        [
            format!("/embed/track/{ID}"),
            format!("/embed/track/{next}"),
            format!("/embed/artist/{ID}"),
            format!("/{ID}")
        ]
    );
    assert_eq!(
        fs::read(tmp.path().join("photos/1234567890abcdef.jpg")).unwrap(),
        jpeg()
    );
}

fn profiles(folder: &Path, count: usize) {
    let mut list = json!({});
    for i in 0..count {
        list[format!("{i:016x}")] = json!({"name":i.to_string(),"ids":[format!("{i:022}")]});
    }
    fs::write(folder.join("profiles.json"), list.to_string()).unwrap();
}

fn artist_response(path: &str) -> (u16, Vec<u8>) {
    if let Some(id) = path.strip_prefix("/embed/track/") {
        (
            200,
            embed(
                json!({"artists":[{"name":id.parse::<usize>().unwrap().to_string(),"uri":format!("spotify:artist:{id}")}]}),
            ),
        )
    } else {
        success(path)
    }
}

#[test]
fn concurrent_portraits_share_cache_space_without_evicting_either_profile() {
    let cache = tempfile::tempdir().unwrap();
    let limit = jpeg().len() + 2 * ID.len();
    for cached in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        profiles(tmp.path(), 2);
        let mut first = None;
        let (out, paths) = run_with_cache(
            tmp.path(),
            PHOTOS,
            Some((cache.path(), limit)),
            |path, stream| {
                if let Some(track) = path.strip_prefix("/embed/track/") {
                    let name = track.parse::<usize>().unwrap().to_string();
                    let artist = json!({"name":name,"uri":format!("spotify:artist:{ID}")});
                    send(stream, (200, embed(json!({"artists":[artist]}))));
                } else if path.starts_with("/embed/artist/") {
                    // Both workers must miss before either can store the portrait.
                    if let Some(other) = first.take() {
                        send(other, success(path));
                        send(stream, success(path));
                    } else {
                        first = Some(stream);
                    }
                } else {
                    send(stream, success(path));
                }
            },
        );
        assert!(out.status.success(), "{out:?}");
        for i in 0..2 {
            assert_eq!(
                fs::read(tmp.path().join(format!("photos/{i:016x}.jpg"))).unwrap(),
                jpeg()
            );
        }
        if cached {
            assert!(paths.is_empty(), "{paths:?}");
        } else {
            assert_eq!(paths.iter().filter(|p| **p == format!("/{ID}")).count(), 2);
        }
    }
}

#[test]
fn portrait_block_stops_queued_jobs_and_delayed_responses() {
    for status in [403, 429] {
        for stage in ["/embed/track/", "/embed/artist/", "/000"] {
            let tmp = tempfile::tempdir().unwrap();
            profiles(tmp.path(), 10);
            let mut pending = Vec::new();
            let (out, paths) = run_server(tmp.path(), PHOTOS, |path, stream| {
                if !path.starts_with(stage) {
                    return send(stream, artist_response(path));
                }
                pending.push((stream, artist_response(path)));
                if pending.len() == 4 {
                    let (blocked, _) = pending.pop().unwrap();
                    send(blocked, (status, vec![]));
                    thread::sleep(std::time::Duration::from_millis(150));
                    for (stream, response) in pending.drain(..) {
                        send(stream, response)
                    }
                }
            });
            assert!(!out.status.success());
            assert!(
                String::from_utf8_lossy(&out.stderr).contains(&format!("HTTP {status}")),
                "{out:?}"
            );
            assert_eq!(
                paths
                    .iter()
                    .filter(|p| p.starts_with("/embed/track/"))
                    .count(),
                4,
                "{paths:?}"
            );
            assert_eq!(
                paths
                    .iter()
                    .filter(|p| p.starts_with("/embed/artist/"))
                    .count(),
                if stage == "/embed/track/" { 0 } else { 4 }
            );
            assert_eq!(
                paths.iter().filter(|p| p.starts_with("/000")).count(),
                if stage == "/000" { 4 } else { 0 }
            );
            assert_eq!(tmp.path().join("photos").read_dir().unwrap().count(), 0);
        }
    }
}

#[test]
fn portraits_complete_eleven_downloads() {
    let tmp = tempfile::tempdir().unwrap();
    profiles(tmp.path(), 11);
    let (out, _) = run(tmp.path(), PHOTOS, artist_response);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("11/11 · 11 images"));
    for i in 0..11 {
        assert_eq!(
            fs::read(tmp.path().join(format!("photos/{i:016x}.jpg"))).unwrap(),
            jpeg()
        );
    }
}

#[test]
fn portraits_reuse_existing_files_and_report_misses() {
    let tmp = tempfile::tempdir().unwrap();
    profiles(tmp.path(), 4);
    let folder = tmp.path().join("photos");
    fs::create_dir(&folder).unwrap();
    for file in ["0000000000000000.jpg", "0000000000000000000001.webp"] {
        fs::write(folder.join(file), b"original").unwrap();
    }
    let (out, paths) = run(tmp.path(), PHOTOS, |path| {
        if path.ends_with('2') {
            return (200, embed(json!({"artists":[]})));
        }
        if path.starts_with("/000") {
            return (200, b"\xff\xd8\xffbad\xff\xd9".to_vec());
        }
        artist_response(path)
    });
    assert!(out.status.success(), "{out:?}");
    assert_eq!(paths.len(), 4);
    let summary = String::from_utf8_lossy(&out.stdout);
    assert!(
        summary.contains("Missing 0000000000000002 2")
            && summary.contains("Missing 0000000000000003 3")
            && summary.contains("4/4 · 2 images")
    );
    assert_eq!(folder.read_dir().unwrap().count(), 2);
    for f in folder.read_dir().unwrap() {
        assert_eq!(fs::read(f.unwrap().path()).unwrap(), b"original")
    }
}

#[test]
fn existing_portraits_avoid_all_requests() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let folder = dir.join("photos");
    fs::create_dir(&folder).unwrap();
    let later = "X".repeat(22);
    let list = json!({
        (A):{"name":"A","ids":["A".repeat(22)]},
        (B):{"name":"A","ids":["A".repeat(22)]},
        (C):{"name":"C","ids":["invalid","A".repeat(22),"B".repeat(22),"C".repeat(22),later]}
    });
    fs::write(dir.join("profiles.json"), list.to_string()).unwrap();
    for file in [
        format!("{A}.jpg"),
        format!("{B}.jpeg"),
        format!("{later}.png"),
        "invalid.jpg".into(),
    ] {
        fs::write(folder.join(file), b"original").unwrap();
    }
    let (out, paths) = run(dir, PHOTOS, |_| (200, embed(json!({"artists":[]}))));
    assert!(out.status.success(), "{out:?}");
    assert!(paths.is_empty(), "{paths:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("3/3 · 3 images"));
    fs::remove_file(folder.join(format!("{later}.png"))).unwrap();
    let (out, paths) = run(dir, PHOTOS, |_| (200, embed(json!({"artists":[]}))));
    assert!(out.status.success(), "{out:?}");
    assert_eq!(paths[0], format!("/embed/track/{}", "A".repeat(22)));
}
