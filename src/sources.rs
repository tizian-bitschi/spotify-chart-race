use anyhow::{Context, Result, ensure};
use reqwest::blocking::{Client, Response};
use scraper::{Html, Selector};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use url::Url;

mod dash;
mod embedded;

#[derive(clap::Args)]
pub struct Options {
    /// Semicolon-separated file with key and url columns.
    csv: PathBuf,
    /// Retrieve the selected recordings and convert them to FLAC with FFmpeg.
    #[arg(long)]
    download: bool,
    /// Destination for recordings.
    #[arg(long, default_value = "media")]
    media: PathBuf,
    /// Trust an additional PEM certificate for private HTTPS servers.
    #[arg(long)]
    ca_cert: Option<PathBuf>,
}

fn approved(url: &Url) -> bool {
    url.scheme() == "https"
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
}

pub fn run(options: Options) -> Result<()> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .flexible(true)
        .from_path(options.csv)?;
    let headers = reader.headers()?;
    let key_index = headers
        .iter()
        .position(|h| h == "key")
        .context("Missing key column")?;
    let url_index = headers
        .iter()
        .position(|h| h == "url")
        .context("Missing url column")?;
    let mut entries = Vec::new();
    for row in reader.records() {
        let row = row?;
        let raw = row.get(url_index).unwrap_or_default().trim();
        if raw.is_empty() {
            continue;
        }
        let key = row.get(key_index).unwrap_or_default().trim();
        let error = "Invalid key or HTTPS URL";
        ensure!(crate::media::valid_key(key), error);
        let url = Url::parse(raw).context(error)?;
        ensure!(
            approved(&url)
                && raw
                    .get(..8)
                    .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
                && !raw[8..].starts_with(['/', '\\', '?', '#']),
            error
        );
        entries.push((key.to_owned(), url));
    }
    let mut client = None;
    for (key, url) in entries {
        println!("{key} {}", url.host_str().unwrap());
        if !options.download {
            continue;
        }
        let dst = options.media.join(format!("{key}.flac"));
        if dst.try_exists()? {
            continue;
        }
        if client.is_none() {
            let mut builder = Client::builder()
                .https_only(true)
                .referer(false)
                .timeout(Duration::from_secs(300))
                .redirect(reqwest::redirect::Policy::custom(|attempt| {
                    if !approved(attempt.url()) || attempt.previous().len() >= 10 {
                        attempt.error("Invalid redirect")
                    } else {
                        attempt.follow()
                    }
                }));
            if let Some(cert) = &options.ca_cert {
                builder =
                    builder.add_root_certificate(reqwest::Certificate::from_pem(&fs::read(cert)?)?);
            }
            client = Some(builder.build()?);
        }
        fs::create_dir_all(&options.media)?;
        import(client.as_ref().unwrap(), url, &dst)
            .with_context(|| format!("Cannot import {key}"))?;
    }
    Ok(())
}

fn import(client: &Client, url: Url, dst: &Path) -> Result<()> {
    let dir = tempfile::tempdir_in(dst.parent().unwrap())?;
    let input = dir.path().join("source");
    retrieve(client, url, &input)?;
    let output = tempfile::NamedTempFile::new_in(dir.path())?.into_temp_path();
    let status = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-abort_on",
            "empty_output",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(input)
        .args(["-map", "0:a:0", "-c:a", "flac", "-f", "flac", "-y"])
        .arg(&output)
        .status()
        .context("Cannot start FFmpeg")?;
    ensure!(status.success(), "FLAC conversion failed");
    output.persist_noclobber(dst)?;
    Ok(())
}

fn fetch(client: &Client, url: Url) -> Result<Response> {
    ensure!(approved(&url), "Invalid media URL");
    let response = client
        .get(url)
        .send()
        .map_err(reqwest::Error::without_url)?;
    ensure!(
        response.status() == reqwest::StatusCode::OK,
        "HTTP {}",
        response.status()
    );
    Ok(response)
}
fn document(response: Response) -> Result<String> {
    let mut body = String::new();
    const LIMIT: u64 = 8 * 1024 * 1024;
    response.take(LIMIT + 1).read_to_string(&mut body)?;
    ensure!(body.len() <= LIMIT as usize, "Source page too large");
    Ok(body)
}
struct PageLinks<'a> {
    page: &'a Url,
    base: Url,
}

impl PageLinks<'_> {
    fn resolve(&self, path: &str) -> Option<Url> {
        let path = path.trim();
        if path.is_empty() {
            return None;
        }
        let url = self.base.join(path).ok()?;
        (approved(&url)
            && url[..url::Position::AfterQuery] != self.page[..url::Position::AfterQuery])
            .then_some(url)
    }
}

fn page_source(page: &Url, body: &str) -> Result<Url> {
    let html = Html::parse_document(body);
    let track_page = page.path().starts_with("/track/");
    let base = html
        .select(&Selector::parse("base[href]").unwrap())
        .next()
        .and_then(|e| page.join(e.attr("href")?).ok())
        .unwrap_or_else(|| page.clone());
    let links = PageLinks { page, base };
    let audio = [
        ("audio[src], audio source[src]", "src"),
        (
            "meta[property='og:audio'], meta[property='og:audio:url'], meta[property='og:audio:secure_url']",
            "content",
        ),
    ];
    let players = [
        ("video[src], video source[src]", "src"),
        (
            "meta[property='og:video'], meta[property='og:video:url'], meta[property='og:video:secure_url'], meta[name='twitter:player:stream'], meta[name='twitter:player']",
            "content",
        ),
        ("iframe[src],embed[src]", "src"),
        ("object[data]", "data"),
    ];
    first_link(&html, &links, &audio)
        .or_else(|| embedded::recording(&html, &links, track_page))
        .or_else(|| first_link(&html, &links, &players))
        .context("No supported HTTPS recording found")
}

fn first_link(html: &Html, links: &PageLinks, selectors: &[(&str, &str)]) -> Option<Url> {
    for &(selector, attr) in selectors {
        for element in html.select(&Selector::parse(selector).unwrap()) {
            if let Some(url) = element.attr(attr).and_then(|src| links.resolve(src)) {
                return Some(url);
            }
        }
    }
    None
}

fn append_segment(client: &Client, url: Url, file: &mut fs::File, protocol: &str) -> Result<()> {
    let size = std::io::copy(&mut fetch(client, url)?, file)?;
    ensure!(size > 0, "Empty {protocol} segment");
    Ok(())
}

fn retrieve(client: &Client, mut url: Url, input: &Path) -> Result<()> {
    for _ in 0..6 {
        let mut response = fetch(client, url)?;
        let base = response.url().clone();
        let mime = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if mime.starts_with("text/html") || mime.starts_with("application/xhtml+xml") {
            url = page_source(&base, &document(response)?)?;
            continue;
        }
        if mime.starts_with("application/dash+xml")
            || base.path().to_ascii_lowercase().ends_with(".mpd")
        {
            let parts = dash::recording(&base, &document(response)?)?;
            ensure!(parts.iter().all(approved), "Invalid DASH media URL");
            let mut file = fs::File::create(input)?;
            for part in parts {
                append_segment(client, part, &mut file, "DASH")?;
            }
            return Ok(());
        }
        if mime.contains("mpegurl") || base.path().to_ascii_lowercase().ends_with(".m3u8") {
            match hls(client, &base, &document(response)?, input)? {
                Some(variant) => {
                    url = variant;
                    continue;
                }
                None => return Ok(()),
            }
        }
        std::io::copy(&mut response, &mut fs::File::create(input)?)?;
        return Ok(());
    }
    anyhow::bail!("Too many nested source pages")
}

// Master playlists select one rendition. Media playlists produce one local input.
fn hls(client: &Client, base: &Url, body: &str, input: &Path) -> Result<Option<Url>> {
    use m3u8_rs::{AlternativeMediaType, Playlist};
    let playlist = m3u8_rs::parse_playlist_res(body.as_bytes())
        .map_err(|_| anyhow::anyhow!("Invalid HLS manifest"))?;
    match playlist {
        Playlist::MasterPlaylist(master) => {
            let variant = master
                .variants
                .iter()
                .filter(|v| !v.is_i_frame)
                .max_by_key(|v| v.bandwidth)
                .context("No HLS variant")?;
            let audio = master
                .alternatives
                .iter()
                .filter(|a| {
                    a.media_type == AlternativeMediaType::Audio
                        && Some(&a.group_id) == variant.audio.as_ref()
                })
                .max_by_key(|a| a.default);
            Ok(Some(base.join(
                audio.and_then(|a| a.uri.as_deref()).unwrap_or(&variant.uri),
            )?))
        }
        Playlist::MediaPlaylist(media) => {
            ensure!(
                media.end_list && !media.segments.is_empty() && media.segments.len() <= 10000,
                "Expected finite HLS recording"
            );
            let mut file = fs::File::create(input)?;
            for segment in media.segments {
                ensure!(
                    segment.key.is_none() && segment.byte_range.is_none() && !segment.discontinuity,
                    "Unsupported HLS segment"
                );
                if let Some(map) = segment.map {
                    ensure!(map.byte_range.is_none(), "Unsupported HLS byte range");
                    append_segment(client, base.join(&map.uri)?, &mut file, "HLS")?;
                }
                append_segment(client, base.join(&segment.uri)?, &mut file, "HLS")?;
            }
            Ok(None)
        }
    }
}
