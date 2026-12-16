use anyhow::{Context, Result, ensure};
use roxmltree::{Document, Node};
use url::Url;

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|n| n.has_tag_name(name))
}

pub(super) fn recording(manifest: &Url, body: &str) -> Result<Vec<Url>> {
    let doc = Document::parse(body).context("Invalid DASH manifest")?;
    let mpd = doc.root_element();
    ensure!(
        mpd.has_tag_name("MPD") && mpd.attribute("type").unwrap_or("static") == "static",
        "Expected static DASH manifest"
    );
    ensure!(
        !mpd.descendants()
            .any(|n| n.has_tag_name("ContentProtection")),
        "Protected DASH not supported"
    );
    let mut periods = mpd.children().filter(|n| n.has_tag_name("Period"));
    let period = periods.next().context("Missing DASH period")?;
    ensure!(
        periods.next().is_none(),
        "Multiple DASH periods not supported"
    );
    let representation = period
        .children()
        .filter(|n| n.has_tag_name("AdaptationSet"))
        .flat_map(|set| set.children().filter(|r| r.has_tag_name("Representation")))
        .filter(|r| {
            [*r, r.parent().unwrap()].iter().any(|n| {
                n.attribute("contentType") == Some("audio")
                    || n.attribute("mimeType")
                        .is_some_and(|s| s.starts_with("audio/"))
            })
        })
        .max_by_key(|r| {
            r.attribute("bandwidth")
                .and_then(|b| b.parse::<u64>().ok())
                .unwrap_or_default()
        })
        .context("No DASH audio representation")?;
    let mut base = manifest.clone();
    let mut scheme = None;
    for level in [
        mpd,
        period,
        representation.parent().unwrap(),
        representation,
    ] {
        if let Some(path) = child(level, "BaseURL").and_then(|n| n.text()) {
            base = base.join(path.trim())?;
        }
        if let Some(node) = child(level, "SegmentTemplate").or_else(|| child(level, "SegmentList"))
        {
            scheme = Some(node);
        }
    }
    if let Some(node) = scheme {
        ensure!(base.as_str().len() <= 8192, "DASH base URL too long");
        return segments(&base, node, representation);
    }
    ensure!(
        base != *manifest && !base.path().ends_with('/'),
        "Missing DASH media file"
    );
    Ok(vec![base])
}

const MAX_PARTS: usize = 10_001;

fn segments(base: &Url, node: Node, representation: Node) -> Result<Vec<Url>> {
    let mut parts = Vec::new();
    if node.has_tag_name("SegmentList") {
        if let Some(init) = child(node, "Initialization") {
            ensure!(
                init.attribute("range").is_none(),
                "DASH byte ranges not supported"
            );
            parts.push(
                base.join(
                    init.attribute("sourceURL")
                        .context("Missing initialization URL")?,
                )?,
            );
        }
        let count = parts.len();
        for segment in node.children().filter(|n| n.has_tag_name("SegmentURL")) {
            ensure!(
                parts.len() < MAX_PARTS && segment.attribute("mediaRange").is_none(),
                "Unsupported DASH segment list"
            );
            parts.push(base.join(segment.attribute("media").context("Missing segment URL")?)?);
        }
        ensure!(parts.len() > count, "Empty DASH segment list");
        return Ok(parts);
    }
    let timeline =
        child(node, "SegmentTimeline").context("DASH template requires SegmentTimeline")?;
    let media = node.attribute("media").context("Missing DASH template")?;
    let mut number = node
        .attribute("startNumber")
        .unwrap_or("1")
        .parse::<u64>()?;
    let mut time = 0u64;
    let expand = |pattern: &str, index: u64, start: u64| -> Result<Url> {
        ensure!(pattern.len() <= 8192, "DASH template too long");
        let mut path = String::new();
        let mut tokens = pattern.split('$');
        path.push_str(tokens.next().unwrap());
        while let Some(token) = tokens.next() {
            match token {
                "RepresentationID" => path.push_str(
                    representation
                        .attribute("id")
                        .context("Missing representation ID")?,
                ),
                "Bandwidth" => path.push_str(
                    representation
                        .attribute("bandwidth")
                        .context("Missing bandwidth")?,
                ),
                "Number" => path.push_str(&index.to_string()),
                "Time" => path.push_str(&start.to_string()),
                "" => path.push('$'),
                _ => {
                    let width = token
                        .strip_prefix("Number%0")
                        .and_then(|v| v.strip_suffix('d'))
                        .context("Unsupported DASH template token")?
                        .parse::<usize>()?;
                    ensure!(width <= 20, "Unsupported segment number width");
                    path.push_str(&format!("{index:0width$}"));
                }
            }
            path.push_str(tokens.next().context("Malformed DASH template")?);
            ensure!(path.len() <= 8192, "DASH path too long");
        }
        Ok(base.join(&path)?)
    };
    if let Some(init) = node.attribute("initialization") {
        parts.push(expand(init, number, time)?);
    }
    let count = parts.len();
    for s in timeline.children().filter(|n| n.has_tag_name("S")) {
        if let Some(t) = s.attribute("t") {
            time = t.parse()?;
        }
        let duration = s
            .attribute("d")
            .context("Missing segment duration")?
            .parse::<u64>()?;
        let repeats = s.attribute("r").unwrap_or("0").parse::<usize>()?;
        ensure!(
            duration > 0 && repeats < MAX_PARTS - parts.len(),
            "Unsupported DASH timeline"
        );
        for _ in 0..=repeats {
            parts.push(expand(media, number, time)?);
            number = number.checked_add(1).context("DASH index overflow")?;
            time = time.checked_add(duration).context("DASH time overflow")?;
        }
    }
    ensure!(parts.len() > count, "Empty DASH timeline");
    Ok(parts)
}
