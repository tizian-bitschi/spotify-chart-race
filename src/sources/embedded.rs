use scraper::{Html, Selector};
use serde_json::Value;
use url::Url;

fn media_url(base: &Url, value: &Value) -> Option<Url> {
    let path = value.as_str()?.trim();
    if path.is_empty() {
        return None;
    }
    base.join(path).ok().filter(super::approved)
}

pub(super) fn recording(html: &Html, base: &Url, track_page: bool) -> Option<Url> {
    if track_page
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
            .values()
            .find_map(|file| media_url(base, file));
    }
    for script in html.select(&Selector::parse("script").unwrap()) {
        let text = script.text().collect::<String>();
        if let Some(url) = jw_player(base, &text) {
            return Some(url);
        }
        if script.attr("type") == Some("application/ld+json")
            && let Ok(data) = serde_json::from_str::<Value>(&text)
            && let Some(url) = linked_media(base, &data)
        {
            return Some(url);
        }
    }
    None
}

fn linked_media(base: &Url, data: &Value) -> Option<Url> {
    if let Some(items) = data.as_array() {
        return items.iter().find_map(|item| linked_media(base, item));
    }
    if matches!(data["@type"].as_str(), Some("AudioObject" | "VideoObject")) {
        return media_url(base, &data["contentUrl"]);
    }
    data.get("@graph")
        .and_then(|graph| linked_media(base, graph))
}

fn jw_player(base: &Url, script: &str) -> Option<Url> {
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
    let sources = data["sources"].as_array()?;
    let mut fallback = None;
    for source in sources {
        if source.get("drm").is_some() {
            continue;
        }
        if let Some(url) = media_url(base, &source["file"]) {
            if source["type"]
                .as_str()
                .is_some_and(|kind| kind.starts_with("audio/"))
            {
                return Some(url);
            }
            fallback.get_or_insert(url);
        }
    }
    fallback
}
