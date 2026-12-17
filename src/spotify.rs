use crate::media::valid_key;
use anyhow::{Context, Result, bail, ensure};
use clap::Args;
use reqwest::{Url, blocking::Client};
use scraper::{Html, Selector};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU16, Ordering},
    time::Duration,
};

mod cache;

pub(crate) struct Spotify {
    cache: Option<std::sync::Mutex<cache::Cache>>,
    client: Client,
    blocked: AtomicU16,
    test_port: Option<u16>,
}

pub(crate) fn valid_id(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|c| c.is_ascii_alphanumeric())
}

fn valid_ids(ids: &[Value]) -> impl Iterator<Item = &String> + Clone {
    ids.iter().filter_map(|v| match v {
        Value::String(id) if valid_id(id) => Some(id),
        _ => None,
    })
}

impl Spotify {
    pub(crate) fn new() -> Result<Self> {
        let test_port = std::env::var("CHART_RACE_SPOTIFY_TEST_PORT")
            .ok()
            .map(|s| s.parse())
            .transpose()?;
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            cache: cache::Cache::open()?,
            client,
            blocked: AtomicU16::new(0),
            test_port,
        })
    }

    pub(crate) fn check(&self) -> Result<()> {
        let code = self.blocked.load(Ordering::SeqCst);
        ensure!(code == 0, "Spotify HTTP {code}. Import stopped.");
        Ok(())
    }

    fn read(&self, url: Url) -> Result<Vec<u8>> {
        let target = match self.test_port {
            Some(port) => Url::parse(&format!("http://127.0.0.1:{port}{}", url.path()))?,
            None => url,
        };
        self.check()?;
        let response = self.client.get(target).send()?;
        let status = response.status();
        if matches!(status.as_u16(), 403 | 429) {
            self.blocked.store(status.as_u16(), Ordering::SeqCst);
        }
        self.check()?;
        response.error_for_status_ref()?;
        ensure!(status == reqwest::StatusCode::OK, "Spotify HTTP {status}");
        let mut bytes = Vec::new();
        const LIMIT: u64 = 16 * 1024 * 1024;
        response.take(LIMIT + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= LIMIT as usize, "Spotify response too large");
        Ok(bytes)
    }

    pub(crate) fn entity(&self, kind: &str, id: &str) -> Result<Value> {
        ensure!(
            matches!(kind, "track" | "album" | "artist") && valid_id(id),
            "Invalid Spotify identifier"
        );
        let bytes = self.read(Url::parse(&format!(
            "https://open.spotify.com/embed/{kind}/{id}"
        ))?)?;
        let html = Html::parse_document(std::str::from_utf8(&bytes)?);
        let selector = Selector::parse("script#__NEXT_DATA__").unwrap();
        let data = html
            .select(&selector)
            .next()
            .context("Missing Spotify embed data")?
            .inner_html();
        let mut json: Value = serde_json::from_str(&data)?;
        Ok(json
            .pointer_mut("/props/pageProps/state/data/entity")
            .filter(|v| v.is_object())
            .context("Missing Spotify entity")?
            .take())
    }

    fn cached_media(
        &self,
        kind: &str,
        id: &str,
        delay: Duration,
    ) -> Result<(Vec<u8>, &'static str)> {
        self.cached(format!("{kind}-{id}"), || {
            if self.test_port.is_none() && !delay.is_zero() {
                std::thread::sleep(delay);
            }
            if kind == "preview" {
                self.preview(id)
            } else {
                self.cover(kind, id)
            }
        })
    }

    fn cover(&self, kind: &str, id: &str) -> Result<(Vec<u8>, &'static str)> {
        let entity = self.entity(kind, id)?;
        let best = entity["visualIdentity"]["image"]
            .as_array()
            .and_then(|images| {
                images.iter().max_by_key(|i| {
                    i["maxWidth"]
                        .as_u64()
                        .unwrap_or_default()
                        .saturating_mul(i["maxHeight"].as_u64().unwrap_or_default())
                })
            })
            .context("Missing cover")?;
        let url = Url::parse(best["url"].as_str().context("Missing image URL")?)?;
        let host = url.host_str().unwrap_or_default();
        ensure!(
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none()
                && (host.ends_with(".spotifycdn.com") || host.ends_with(".scdn.co")),
            "Unexpected image URL"
        );
        let bytes = self.read(url)?;
        let ext = if bytes.starts_with(b"\xff\xd8\xff") && bytes.ends_with(b"\xff\xd9") {
            "jpg"
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "png"
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            "webp"
        } else {
            bail!("Invalid image")
        };
        let mut reader =
            image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        reader.decode().context("Invalid image")?;
        Ok((bytes, ext))
    }
}

fn parse_link(link: &str) -> Result<(&str, &str)> {
    let link = link
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap()
        .trim_end_matches('/');
    let (kind, id) = if let Some(path) = link.strip_prefix("https://open.spotify.com/") {
        let parts: Vec<_> = path.split('/').collect();
        match parts.as_slice() {
            [k, id] => (*k, *id),
            [locale, k, id] if *locale == "embed" || locale.starts_with("intl-") => (*k, *id),
            _ => bail!("Invalid Spotify link"),
        }
    } else if let Some(uri) = link.strip_prefix("spotify:") {
        uri.split_once(':').context("Invalid Spotify URI")?
    } else {
        ("track", link)
    };
    ensure!(
        matches!(kind, "track" | "album") && valid_id(id),
        "Invalid Spotify link"
    );
    Ok((kind, id))
}

pub(crate) fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::File::create_new(path)
        .with_context(|| format!("Cannot create {}", path.display()))?
        .write_all(bytes)?;
    Ok(())
}

#[derive(Args)]
pub struct Single {
    /// Spotify link, URI or track ID.
    link: String,
    #[arg(short, long)]
    output: Option<PathBuf>,
}

impl Single {
    pub fn run(self) -> Result<()> {
        let (kind, id) = parse_link(&self.link)?;
        let mut path = self.output.unwrap_or_else(|| format!("{id}-cover").into());
        ensure!(!path.exists(), "{} already exists", path.display());
        let spotify = Spotify::new()?;
        let (bytes, ext) = spotify.cached_media(kind, id, Duration::ZERO)?;
        if let Some(suffix) = path.extension() {
            let suffix = suffix.to_string_lossy().to_lowercase();
            ensure!(
                suffix == ext || (ext == "jpg" && suffix == "jpeg"),
                "Expected .{ext}"
            );
        } else {
            path.set_extension(ext);
        }
        save(&path, &bytes)?;
        println!("{}", path.canonicalize()?.display());
        Ok(())
    }
}

impl Spotify {
    fn preview(&self, id: &str) -> Result<(Vec<u8>, &'static str)> {
        let entity = self.entity("track", id)?;
        let url = Url::parse(
            entity["audioPreview"]["url"]
                .as_str()
                .context("Missing preview")?,
        )?;
        ensure!(
            url.as_str().starts_with("https://p.scdn.co/mp3-preview/"),
            "Unexpected preview URL"
        );
        let bytes = self.read(url)?;
        ensure!(
            bytes.starts_with(b"ID3")
                || (bytes.len() > 2 && bytes[0] == 255 && bytes[1] & 224 == 224),
            "Invalid MP3"
        );
        validate_mp3(&bytes).context("Invalid MP3")?;
        Ok((bytes, "mp3"))
    }
}
impl Single {
    pub fn preview(self) -> Result<()> {
        let (kind, id) = parse_link(&self.link)?;
        ensure!(kind == "track", "Expected Spotify track");
        let path = self
            .output
            .unwrap_or_else(|| format!("{id}-preview.mp3").into());
        ensure!(!path.exists(), "{} already exists", path.display());
        let spotify = Spotify::new()?;
        let (bytes, _) = spotify.cached_media("preview", id, Duration::ZERO)?;
        save(&path, &bytes)?;
        println!("{}", path.canonicalize()?.display());
        Ok(())
    }
}
mod photos;
pub use photos::Photos;
mod import;
pub use import::Import;
fn validate_mp3(bytes: &[u8]) -> Result<()> {
    use symphonia::core::{codecs::CODEC_TYPE_MP3, errors::Error, io::MediaSourceStream};
    let input = MediaSourceStream::new(
        Box::new(std::io::Cursor::new(bytes.to_vec())),
        Default::default(),
    );
    let mut reader = symphonia::default::get_probe()
        .format(
            &Default::default(),
            input,
            &Default::default(),
            &Default::default(),
        )?
        .format;
    let params = &reader
        .default_track()
        .context("Missing audio track")?
        .codec_params;
    ensure!(params.codec == CODEC_TYPE_MP3, "Expected MP3");
    let mut decoder = symphonia::default::get_codecs().make(params, &Default::default())?;
    let mut decoded = false;
    loop {
        match reader.next_packet() {
            Ok(packet) => decoded |= decoder.decode(&packet)?.frames() > 0,
            Err(Error::IoError(err))
                if decoded && err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                return Ok(());
            }
            Err(err) => return Err(err.into()),
        }
    }
}
