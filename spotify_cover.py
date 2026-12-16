"""Lädt das größte Cover aus dem Spotify-Embed. Python 3.9+, keine Zusatzpakete."""

import argparse
import json
import re
from concurrent.futures import CancelledError
from pathlib import Path
from urllib.parse import urlsplit
from urllib.request import urlopen


def read_url(url, stop):
    if stop is not None and stop.is_set():
        raise CancelledError
    with urlopen(url, timeout=20) as response:
        return response.read()


def entity_data(kind, item_id, stop=None):
    if kind not in {"track", "album", "artist"} or not re.fullmatch(
        r"[a-zA-Z0-9]{22}", item_id
    ):
        raise ValueError("Invalid Spotify identifier")
    html = read_url(f"https://open.spotify.com/embed/{kind}/{item_id}", stop).decode(
        "utf-8"
    )
    match = re.search(
        r"""<script\b[^>]*\bid=["']__NEXT_DATA__["'][^>]*>(.*?)</script>""", html, re.S
    )
    if not match:
        raise ValueError("Keine Embed-Daten gefunden. Seitenaufbau prüfen.")
    data = json.loads(match[1])
    return data["props"]["pageProps"]["state"]["data"]["entity"]


def cover(kind, item_id, stop=None):
    entity = entity_data(kind, item_id, stop)
    images = (entity.get("visualIdentity") or {}).get("image")
    if not images:
        raise ValueError("Spotify liefert für diesen Eintrag kein Cover.")
    best = max(
        images, key=lambda i: (i.get("maxWidth") or 0) * (i.get("maxHeight") or 0)
    )
    url = best["url"]
    parts = urlsplit(url)
    if parts.scheme != "https" or not (parts.hostname or "").endswith(
        (".spotifycdn.com", ".scdn.co")
    ):
        raise ValueError("Unerwartete Bildadresse.")
    image = read_url(url, stop)
    if image.startswith(b"\xff\xd8\xff") and image.endswith(b"\xff\xd9"):
        return image, ".jpg"
    if image.startswith(b"\x89PNG\r\n\x1a\n"):
        return image, ".png"
    if image.startswith(b"RIFF") and image[8:12] == b"WEBP":
        return image, ".webp"
    raise ValueError("Unbekanntes oder unvollständiges Bildformat.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "link", help="Track- oder Album-Link, Spotify-URI oder Track-ID"
    )
    parser.add_argument("-o", "--output", type=Path, help="Dateiname für das Cover")
    args = parser.parse_args()
    match = re.fullmatch(
        r"(?:(?:https://open\.spotify\.com/(?:intl-[\w-]+/|embed/)?(track|album)/)"
        r"|spotify:(track|album):)?([a-zA-Z0-9]{22})/?(?:[?#].*)?",
        args.link.strip(),
    )
    if not match:
        parser.error("Bitte einen Spotify-Track- oder Album-Link angeben.")
    kind, uri_kind, item_id = match.groups()
    target = args.output or Path(item_id + "-cover")
    try:
        image, ext = cover(kind or uri_kind or "track", item_id)
        if not target.suffix:
            target = target.with_suffix(ext)
        elif target.suffix.lower().replace(".jpeg", ".jpg") != ext:
            parser.error(
                f"Spotify liefert {ext}. Bitte die Dateiendung ändern oder weglassen."
            )
        with target.open("xb") as f:
            f.write(image)
        print(target.resolve())
    except FileExistsError:
        parser.exit(
            1, f"{target} existiert bereits. Mit -o einen anderen Namen wählen.\n"
        )
    except (OSError, ValueError, KeyError, TypeError) as err:
        parser.exit(1, f"Abruf fehlgeschlagen: {err}\n")


if __name__ == "__main__":
    main()
