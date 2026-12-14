"""Lädt die öffentliche Hörprobe eines Spotify-Tracks. Python 3.9+, keine Pakete."""

import argparse
import json
import re
from pathlib import Path
from urllib.request import urlopen


def preview(track_id):
    with urlopen(f"https://open.spotify.com/embed/track/{track_id}", timeout=20) as r:
        html = r.read().decode("utf-8")
    match = re.search(
        r"""<script\b[^>]*\bid=["']__NEXT_DATA__["'][^>]*>(.*?)</script>""", html, re.S
    )
    if not match:
        raise ValueError("Keine Embed-Daten gefunden. Seitenaufbau prüfen.")
    data = json.loads(match[1])
    entity = data["props"]["pageProps"]["state"]["data"]["entity"]
    print(entity["title"], "-", ", ".join(a["name"] for a in entity["artists"]))
    url = (entity.get("audioPreview") or {}).get("url")
    if not url:
        raise ValueError("Spotify liefert für diesen Track keine Hörprobe.")
    if not url.startswith("https://p.scdn.co/mp3-preview/"):
        raise ValueError("Unerwartete Adresse der Hörprobe.")
    with urlopen(url, timeout=20) as r:
        audio = r.read()
    if not (
        audio.startswith(b"ID3")
        or (len(audio) > 2 and audio[0] == 255 and audio[1] & 224 == 224)
    ):
        raise ValueError("Die Antwort enthält keine erkennbare MP3-Datei.")
    return audio


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("track", help="Spotify-Link oder Track-ID")
    parser.add_argument("-o", "--output", type=Path, help="Neue MP3-Datei")
    args = parser.parse_args()
    match = re.fullmatch(
        r"(?:https://open\.spotify\.com/(?:intl-[\w-]+/|embed/)?track/|spotify:track:)?"
        r"([a-zA-Z0-9]{22})/?(?:[?#].*)?",
        args.track.strip(),
    )
    if not match:
        parser.error("Bitte einen Spotify-Track-Link oder eine Track-ID angeben.")
    target = args.output or Path(match[1] + "-preview.mp3")
    try:
        audio = preview(match[1])
        with target.open("xb") as f:
            f.write(audio)
        print(target.resolve())
    except FileExistsError:
        parser.exit(
            1, f"{target} existiert bereits. Mit -o einen anderen Namen wählen.\n"
        )
    except (OSError, ValueError, KeyError, TypeError) as err:
        parser.exit(1, f"Abruf fehlgeschlagen: {err}\n")


if __name__ == "__main__":
    main()
