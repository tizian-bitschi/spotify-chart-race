use std::{fs, process::Command};

#[test]
fn checks_only_selected_sources_without_creating_media() {
    let dir = tempfile::tempdir().unwrap();
    let run = |row: &str| {
        fs::write(
            dir.path().join("list.csv"),
            format!("\u{feff}key;url;spotify_url\nignored;;https://spotify.invalid\n{row};\n"),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_chart-race"))
            .current_dir(dir.path())
            .args(["sources", "list.csv"])
            .output()
            .unwrap()
    };
    let out = run(" 0123456789abcdef ;\" https://localhost:1/test?a=b;c=d \"");
    assert!(out.status.success(), "{:?}", out);
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "0123456789abcdef localhost"
    );
    assert!(!dir.path().join("media").exists());
    for row in [
        "0123456789abcdeF;https://localhost",
        "0123456789abcdef;http://localhost",
        "0123456789abcdef;https:///path",
        "0123456789abcdef;https://name:secret@localhost",
    ] {
        let out = run(row);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("Invalid key or HTTPS URL"));
    }
}
use rustls::{ServerConfig, ServerConnection, StreamOwned, pki_types::PrivatePkcs8KeyDer};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::mpsc,
    thread,
    time::Duration,
};

struct Fixture {
    dir: tempfile::TempDir,
    base: String,
    requests: mpsc::Receiver<String>,
}
impl Fixture {
    fn new(routes: Vec<(&'static str, &'static str, Vec<u8>)>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cert = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
        fs::write(dir.path().join("ca.pem"), cert.cert.pem()).unwrap();
        #[allow(
            deprecated,
            reason = "Loopback test server uses the same ring backend as reqwest"
        )]
        let config = std::sync::Arc::new(
            ServerConfig::builder_with_provider(rustls::crypto::ring::default_provider().into())
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(
                    vec![cert.cert.der().clone()],
                    PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der()).into(),
                )
                .unwrap(),
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("https://{}", listener.local_addr().unwrap());
        let (tx, requests) = mpsc::channel();
        listener.set_nonblocking(true).unwrap();
        let stop = dir.path().join("ca.pem");
        thread::spawn(move || {
            while stop.exists() {
                let Ok((socket, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut stream =
                    StreamOwned::new(ServerConnection::new(config.clone()).unwrap(), socket);
                let mut reader = BufReader::new(&mut stream);
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let path = first.split_whitespace().nth(1).unwrap();
                tx.send(path.to_owned()).unwrap();
                for line in reader.lines() {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                let (_, mime, body) = routes.iter().find(|r| r.0 == path).unwrap();
                let length = body.len() + usize::from(path == "/cut");
                write!(stream,"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {length}\r\n\r\n").unwrap();
                stream.write_all(body).unwrap();
                stream.conn.send_close_notify();
                stream.flush().unwrap();
            }
        });
        Self {
            dir,
            base,
            requests,
        }
    }
    fn import(&self, path: &str) -> std::process::Output {
        fs::write(
            self.dir.path().join("list.csv"),
            format!("key;url\n0123456789abcdef;{}{path}\n", self.base),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_chart-race"))
            .current_dir(self.dir.path())
            .args([
                "sources",
                "list.csv",
                "--download",
                "--ca-cert",
                "ca.pem",
                "--media",
                "songs",
            ])
            .output()
            .unwrap()
    }
    fn verify(&self, path: &str) {
        let output = self.import(path);
        assert!(output.status.success(), "{output:?}");
        let probe = Command::new("ffprobe")
            .current_dir(self.dir.path())
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name,sample_rate",
                "-of",
                "csv=p=0",
                "songs/0123456789abcdef.flac",
            ])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&probe.stdout).trim(), "flac,32000");
    }
}
fn tone(format: &str) -> Vec<u8> {
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args([
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "sine=sample_rate=32000:duration=0.25",
    ]);
    if format == "matroska" {
        ffmpeg.args([
            "-f",
            "lavfi",
            "-i",
            "sine=sample_rate=44100:duration=0.25",
            "-f",
            "lavfi",
            "-i",
            "color=size=32x32:duration=0.25",
            "-map",
            "2:v",
            "-map",
            "0:a",
            "-map",
            "1:a",
            "-c:v",
            "ffv1",
        ]);
    }
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("input");
    let out = ffmpeg
        .args(["-c:a", "pcm_s16le", "-f", format])
        .arg(&file)
        .output()
        .unwrap();
    assert!(out.status.success());
    fs::read(file).unwrap()
}

#[test]
fn imports_first_audio_stream_once() {
    for format in ["wav", "matroska"] {
        let f = Fixture::new(vec![("/file", "application/octet-stream", tone(format))]);
        f.verify("/file");
        let target = f.dir.path().join("songs/0123456789abcdef.flac");
        fs::write(&target, b"keep").unwrap();
        assert!(f.import("/file").status.success());
        assert_eq!(fs::read(target).unwrap(), b"keep");
        assert_eq!(f.requests.try_iter().collect::<Vec<_>>(), ["/file"]);
    }
}

#[test]
fn selects_one_recording_from_media_pages_and_players() {
    for markup in [
        "<audio src='../file'></audio><audio src='/other'></audio>",
        "<video><source src='../file'></video>",
        "<iframe src='/player'></iframe>",
        "<meta property='og:audio' content='/file'>",
    ] {
        let f = Fixture::new(vec![
            (
                "/pages/song",
                "text/html; charset=utf-8",
                markup.as_bytes().to_vec(),
            ),
            (
                "/player",
                "text/html",
                b"<audio src='/file'></audio>".to_vec(),
            ),
            ("/file", "audio/wav", tone("wav")),
        ]);
        f.verify("/pages/song");
        assert_eq!(f.requests.try_iter().filter(|s| s == "/file").count(), 1);
    }
}
#[test]
fn rejects_broken_downloads_and_insecure_links_without_leaving_files() {
    for (path, mime, body) in [
        ("/cut", "audio/wav", tone("wav")),
        ("/broken", "audio/wav", b"bad".to_vec()),
        (
            "/page",
            "text/html",
            b"<audio src='http://127.0.0.1:1/file'>".to_vec(),
        ),
    ] {
        let f = Fixture::new(vec![(path, mime, body)]);
        assert!(!f.import(path).status.success());
        assert_eq!(f.requests.try_iter().collect::<Vec<_>>(), [path]);
        assert_eq!(fs::read_dir(f.dir.path().join("songs")).unwrap().count(), 0);
    }
}

#[test]
fn imports_a_finite_hls_recording() {
    let out = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=sample_rate=32000:duration=1",
            "-c:a",
            "aac",
            "-f",
            "adts",
            "pipe:1",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let f=Fixture::new(vec![
        ("/master","application/vnd.apple.mpegurl",b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=128000\nmedia.m3u8\n".to_vec()),
        ("/media.m3u8","application/octet-stream",b"#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXTINF:1,\n1.aac\n#EXTINF:1,\n2.aac\n#EXT-X-ENDLIST\n".to_vec()),
        ("/1.aac","audio/aac",out.stdout.clone()),("/2.aac","audio/aac",out.stdout)
    ]);
    f.verify("/master");
    assert_eq!(
        f.requests.try_iter().collect::<Vec<_>>(),
        ["/master", "/media.m3u8", "/1.aac", "/2.aac"]
    );
    let duration = Command::new("ffprobe")
        .current_dir(f.dir.path())
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
            "songs/0123456789abcdef.flac",
        ])
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&duration.stdout)
            .trim()
            .parse::<f64>()
            .unwrap()
            >= 2.0
    );
}

#[test]
fn selects_highest_bandwidth_audio_in_static_dash() {
    let manifest = br#"<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static">
        <BaseURL>assets/</BaseURL>
        <Period>
          <AdaptationSet contentType="video">
            <Representation bandwidth="1000000"><BaseURL>video.mp4</BaseURL></Representation>
          </AdaptationSet>
          <AdaptationSet mimeType="audio/mp4">
            <Representation bandwidth="32000"><BaseURL>low.m4a</BaseURL></Representation>
            <Representation bandwidth="96000"><BaseURL>song.m4a</BaseURL></Representation>
          </AdaptationSet>
        </Period></MPD>"#;
    let audio = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=sample_rate=32000:duration=1",
            "-c:a",
            "aac",
            "-movflags",
            "frag_keyframe+empty_moov",
            "-f",
            "mp4",
            "pipe:1",
        ])
        .output()
        .unwrap();
    assert!(audio.status.success());
    let f = Fixture::new(vec![
        ("/manifest", "application/dash+xml", manifest.to_vec()),
        ("/assets/song.m4a", "audio/mp4", audio.stdout),
    ]);
    f.verify("/manifest");
    assert_eq!(
        f.requests.try_iter().collect::<Vec<_>>(),
        ["/manifest", "/assets/song.m4a"]
    );
}

#[test]
fn imports_fragmented_dash_audio_with_template_or_list() {
    for template in ["1", "0"] {
        let dir = tempfile::tempdir().unwrap();
        let status = Command::new("ffmpeg")
            .current_dir(dir.path())
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=sample_rate=32000:duration=1.5",
                "-c:a",
                "aac",
                "-f",
                "dash",
                "-seg_duration",
                "1",
                "-use_template",
                template,
                "song.mpd",
            ])
            .status()
            .unwrap();
        assert!(status.success());
        let files = [
            "/song.mpd",
            "/init-stream0.m4s",
            "/chunk-stream0-00001.m4s",
            "/chunk-stream0-00002.m4s",
        ];
        let routes = files
            .iter()
            .map(|path| {
                (
                    *path,
                    "application/octet-stream",
                    fs::read(dir.path().join(&path[1..])).unwrap(),
                )
            })
            .collect();
        let f = Fixture::new(routes);
        f.verify("/song.mpd");
        assert_eq!(f.requests.try_iter().collect::<Vec<_>>(), files);
    }
}

#[test]
fn rejects_live_protected_or_insecure_dash_before_fetching_audio() {
    for (kind, protection, media) in [
        ("dynamic", "", "audio.m4a"),
        ("static", "<ContentProtection/>", "audio.m4a"),
        ("static", "", "http://127.0.0.1:1/file"),
    ] {
        let body = format!(
            "<MPD type='{kind}'><Period><AdaptationSet contentType='audio'>{protection}<Representation><BaseURL>{media}</BaseURL></Representation></AdaptationSet></Period></MPD>"
        );
        let f = Fixture::new(vec![(
            "/song.mpd",
            "application/dash+xml",
            body.into_bytes(),
        )]);
        assert!(!f.import("/song.mpd").status.success());
        assert_eq!(f.requests.try_iter().collect::<Vec<_>>(), ["/song.mpd"]);
        assert_eq!(fs::read_dir(f.dir.path().join("songs")).unwrap().count(), 0);
    }
}

#[test]
fn empty_hls_initialization_stops_before_media_download() {
    let playlist = b"#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:2\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:1,\npart.m4s\n#EXT-X-ENDLIST\n";
    let f = Fixture::new(vec![
        (
            "/song.m3u8",
            "application/vnd.apple.mpegurl",
            playlist.to_vec(),
        ),
        ("/init.mp4", "audio/mp4", vec![]),
        ("/part.m4s", "audio/mp4", vec![1]),
    ]);
    let out = f.import("/song.m3u8");
    assert!(!out.status.success());
    assert_eq!(
        f.requests.try_iter().collect::<Vec<_>>(),
        ["/song.m3u8", "/init.mp4"]
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("Empty HLS segment"));
    assert_eq!(fs::read_dir(f.dir.path().join("songs")).unwrap().count(), 0);
}

#[test]
fn imports_embedded_recording() {
    for markup in [
        r#"<script type="application/ld+json">{"@context":"https://schema.org","@graph":[{"@type":"ImageObject","contentUrl":"/ads"},{"@type":"AudioObject","contentUrl":"/file"}]}</script>"#,
        r#"<script type="application/ld+json">[{"@context":"https://schema.org","@type":"VideoObject","contentUrl":"../file"}]</script>"#,
        r#"<script>jwplayer('player').setup({"sources":[{"file":"/ads","type":"video/mp4"},{"file":"/file","type":"audio/wav"}]});</script>"#,
        r##"<script type="application/ld+json">{"@type":"VideoObject","contentUrl":"#video"}</script><video src="/file"></video>"##,
        r#"<base href="/other/"><audio src="/track/song#self"></audio><video src="../file"></video>"#,
        r#"<script data-tralbum='{"trackinfo":[{"file":{"mp3-128":"/ads","mp3-320":"/file"}}]}'></script>"#,
        r#"<script data-tralbum='{"trackinfo":[{"file":{"mp3-320":"/ads","wav":"/file"}}]}'></script>"#,
        r#"<script>jwplayer("id").setup({"sources":[{"file":"/ads","type":"audio/mpeg","bitrate":128},{"file":"/file","type":"audio/mpeg","bitrate":320}]});</script>"#,
        r#"<audio src="/file"></audio><script type="application/ld+json">{"@type":"VideoObject","contentUrl":"/ads"}</script>"#,
        r#"<script data-tralbum='{&quot;trackinfo&quot;:[{&quot;file&quot;:{&quot;mp3-128&quot;:&quot;/file&quot;}}]}'></script><iframe src="/ads"></iframe>"#,
    ] {
        let f = Fixture::new(vec![
            ("/track/song", "text/html", markup.as_bytes().to_vec()),
            ("/file", "audio/wav", tone("wav")),
            ("/ads", "text/plain", vec![]),
        ]);
        f.verify("/track/song");
        assert_eq!(
            f.requests.try_iter().collect::<Vec<_>>(),
            ["/track/song", "/file"]
        );
    }
}

#[test]
fn rejects_unsupported_embedded_recordings_before_fetch() {
    for markup in [
        r#"<script data-tralbum='{"trackinfo":[{"file":{"mp3-128":"/a"}},{"file":{"mp3-128":"/b"}}]}'></script>"#,
        r#"<script type="application/ld+json">{"@type":"AudioObject","contentUrl":"http://127.0.0.1:1/file"}</script>"#,
        r#"<script>jwplayer("p").setup({"playlist":[{"file":"/a"},{"file":"/b"}]});</script>"#,
        r#"<script>jwplayer("p").setup({"sources":[{"file":"/a","drm":{}}]});</script>"#,
        r#"<script>jwplayer("p").setup({"sources":[{"file":getUrl()}]});</script>"#,
    ] {
        let f = Fixture::new(vec![(
            "/track/song",
            "text/html",
            markup.as_bytes().to_vec(),
        )]);
        let out = f.import("/track/song");
        assert!(!out.status.success());
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("No supported HTTPS recording found")
        );
        assert_eq!(f.requests.try_iter().collect::<Vec<_>>(), ["/track/song"]);
        assert_eq!(fs::read_dir(f.dir.path().join("songs")).unwrap().count(), 0);
    }
}
