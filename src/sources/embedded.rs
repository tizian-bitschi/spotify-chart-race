use super::PageLinks;
use scraper::{Html, Selector};
use serde_json::Value;
use url::Url;

pub(super) fn recording(html: &Html, links: &PageLinks) -> Option<Url> {
    if links.page.path().starts_with("/track/")
        && let Some(script) = html
            .select(&Selector::parse("script[data-tralbum]").unwrap())
            .next()
    {
        let data: Value = serde_json::from_str(script.attr("data-tralbum")?).ok()?;
        let [track] = data["trackinfo"].as_array()?.as_slice() else {
            return None;
        };
        return track["file"]
            .as_object()?
            .iter()
            .filter_map(|(format, file)| {
                let url = links.resolve(file.as_str()?)?;
                let (codec, rate) = format.split_once('-').unwrap_or((format, ""));
                let lossless = matches!(codec, "flac" | "alac" | "wav" | "aiff");
                Some(((lossless, rate.parse::<u32>().unwrap_or_default()), url))
            })
            .max_by_key(|(quality, _)| *quality)
            .map(|(_, url)| url);
    }
    for script in html.select(&Selector::parse("script").unwrap()) {
        let text = script.text().collect::<String>();
        if let Some(url) = jw_player(links, &text) {
            return Some(url);
        }
        if script.attr("type") == Some("application/ld+json")
            && let Ok(data) = serde_json::from_str::<Value>(&text)
            && let Some(url) = linked_media(links, &data)
        {
            return Some(url);
        }
    }
    None
}

fn linked_media(links: &PageLinks, data: &Value) -> Option<Url> {
    if let Some(items) = data.as_array() {
        return items.iter().find_map(|item| linked_media(links, item));
    }
    if matches!(data["@type"].as_str(), Some("AudioObject" | "VideoObject")) {
        return links.resolve(data["contentUrl"].as_str()?);
    }
    data.get("@graph")
        .and_then(|graph| linked_media(links, graph))
}

fn jw_player(links: &PageLinks, script: &str) -> Option<Url> {
    let (id, args) = script
        .trim()
        .trim_end_matches(';')
        .trim_end()
        .strip_prefix("jwplayer(")?
        .strip_suffix(')')?
        .split_once(").setup(")?;
    let id = id.trim();
    let quote = id.chars().next()?;
    if !matches!(quote, '\'' | '"') || id.strip_prefix(quote)?.strip_suffix(quote)?.contains(quote)
    {
        return None;
    }
    let data: Value = serde_json::from_str(args).ok()?;
    if data.get("playlist").is_some() || data.get("drm").is_some() {
        return None;
    }
    data["sources"]
        .as_array()?
        .iter()
        .rev()
        .filter(|source| source.get("drm").is_none())
        .filter_map(|source| {
            let url = links.resolve(source["file"].as_str()?)?;
            let audio = source["type"]
                .as_str()
                .is_some_and(|kind| kind.starts_with("audio/"));
            let bitrate = source["bitrate"].as_u64().unwrap_or_default();
            Some(((audio, bitrate), url))
        })
        .max_by_key(|(quality, _)| *quality)
        .map(|(_, url)| url)
}
