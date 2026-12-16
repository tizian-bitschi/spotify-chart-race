"""Download song previews and album covers for the specified chart range."""

import argparse
import array
import json
import re
import subprocess
import sys
import time
from pathlib import Path
from urllib.error import HTTPError

import local_media
import race
from spotify_cover import cover
from spotify_preview import preview


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("charts", type=Path)
    p.add_argument("--media", type=Path, default=Path(__file__).parent / "media")
    p.add_argument("--weeks", type=int, default=20, help="0 = all")
    p.add_argument("--start", type=int, default=0)
    p.add_argument("--step", type=int, default=3)
    args = p.parse_args()
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    dest = args.media
    dest.mkdir(parents=True, exist_ok=True)
    data = json.loads(args.charts.read_text("utf-8-sig"))
    factor = 7 if data.get("days_per_sample") == 1 else 1
    ws = data["weeks"][args.start * factor :][: args.weeks * factor or None]
    tracks = data["tracks"]
    leaders = dict.fromkeys(w["rows"][0]["k"] for w in ws if w["rows"])
    keys = dict.fromkeys([*leaders, *[r["k"] for w in ws for r in w["rows"]]])

    if any(not re.fullmatch("[a-f0-9]{16}", k) for k in keys):
        raise ValueError("Invalid key")

    def download(k, *, audio):
        for tid in local_media.track_ids(tracks[k]):
            try:
                time.sleep(0.65)
                buf, ext = (preview(tid), ".mp3") if audio else cover("track", tid)
                target = dest / (tid + ext)
                with target.open("xb") as f:
                    f.write(buf)
                return target
            except HTTPError as e:
                if e.code in (403, 429):
                    raise SystemExit(f"Spotify HTTP {e.code}. Import stopped.")
                print(tid, e)
            except (OSError, ValueError, TypeError, KeyError) as e:
                print(tid, e)
        if audio:
            print("Missing", k, "audio")

    audio = {
        k: local_media.recording(dest, k, tracks[k]) or download(k, audio=True)
        for k in leaders
    }
    hits = sum(bool(x) for x in audio.values())
    offsets = dest / "offsets.json"
    starts = json.loads(offsets.read_text("utf-8-sig")) if offsets.exists() else {}
    lengths: dict[str, float] = {}
    for first, end, key in race.spans(data["weeks"]):
        lengths[key] = max(lengths.get(key, 0), (end - first) * args.step / factor)
    # Choose a steady passage in each excerpt using quarter-second signal energy.
    for k, f in audio.items():
        if not f or k in starts:
            continue
        samples = array.array(
            "h",
            subprocess.check_output(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-i",
                    str(f),
                    "-t",
                    "60",
                    "-ac",
                    "1",
                    "-ar",
                    "8000",
                    "-f",
                    "s16le",
                    "-",
                ]
            ),
        )
        energy = [
            sum(v * v for v in samples[j : j + 2000]) ** 0.5
            for j in range(0, len(samples) - 1999, 2000)
        ]
        size = max(4, round(lengths[k] * 4))

        def quality(j):
            seq = energy[j : j + size]
            return 0.6 * sum(seq) / size + 0.4 * min(seq)

        if len(energy) >= size + 4:
            starts[k] = max(range(2, len(energy) - size - 1), key=quality) / 4
    offsets.write_text(json.dumps(starts, indent=2), "utf8")
    print("Audio", hits, "/", len(leaders), flush=True)
    albums: dict[tuple[str, ...], list[str]] = {}
    for k in keys:
        t = tracks[k]
        album = (t["artist"], t["album"]) if t.get("album") else (k,)
        albums.setdefault(album, []).append(k)

    count = covered = 0
    for songs in albums.values():
        existing = {k: local_media.picture(dest, k, tracks[k]) for k in songs}
        source = next(filter(None, existing.values()), None)
        if not source:
            source = next(filter(None, (download(k, audio=False) for k in songs)), None)
        if not source:
            for k in songs:
                print("Missing", k, "cover")
            continue
        covered += 1
        for k, image in existing.items():
            file = image or source
            if file.stem != k:
                with (dest / (k + file.suffix)).open("xb") as f:
                    f.write(file.read_bytes())
            count += 1
    print("Covers", count, "/", len(keys), "tracks,", covered, "albums")


if __name__ == "__main__":
    main()
