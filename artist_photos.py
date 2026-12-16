"""Fetch public artist profile images for a locally generated artist race."""

import argparse
import json
import re
from concurrent.futures import CancelledError, ThreadPoolExecutor
from pathlib import Path
from threading import Event
from urllib.error import HTTPError

import local_media
from spotify_cover import entity_data, cover


def resolve_artist(name, track_ids, stop=None):
    if stop is None:
        stop = Event()
    for track_id in track_ids[:3]:
        if stop.wait(0.35):
            raise CancelledError
        try:
            artists = entity_data("track", track_id, stop).get("artists", [])
        except HTTPError as error:
            if error.code == 404:
                continue
            raise
        for artist in artists:
            if artist["name"].casefold() == name.casefold():
                match = re.fullmatch(
                    "spotify:artist:([A-Za-z0-9]{22})", artist.get("uri", "")
                )
                if match:
                    return match[1]
    return None


def download(item, folder, stop=None):
    if stop is None:
        stop = Event()
    if stop.is_set():
        return False
    key, info = item
    if not re.fullmatch("[a-f0-9]{16}", key):
        raise ValueError("Invalid artist key")
    if local_media.picture(folder, key, info):
        return True
    try:
        artist_id = resolve_artist(info["name"], local_media.track_ids(info), stop)
        if artist_id:
            data, ext = cover("artist", artist_id, stop)
            with (folder / (key + ext)).open("xb") as f:
                f.write(data)
            return True
    except CancelledError:
        return False
    except HTTPError as error:
        if error.code in (403, 429):
            stop.set()
            raise SystemExit(f"Stopped on HTTP {error.code}")
        print(key, error)
    except (ValueError, OSError, KeyError, TypeError) as error:
        print(key, error)
    print("Missing", key, info["name"], flush=True)
    return False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(exist_ok=True, parents=True)
    items = list(json.loads(args.manifest.read_text("utf-8-sig")).items())
    stop = Event()
    hits = 0
    with ThreadPoolExecutor(4) as pool:
        for i in range(0, len(items), 10):
            batch = items[i : i + 10]
            hits += sum(pool.map(lambda item: download(item, args.out, stop), batch))
            print(f"{i + len(batch)}/{len(items)} · {hits} images", flush=True)


if __name__ == "__main__":
    main()
