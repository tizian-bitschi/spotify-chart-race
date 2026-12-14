"""Download song previews and album covers for the specified chart range."""

import argparse
import array
import itertools
import json
import re
import subprocess
import sys
import time
from pathlib import Path
from urllib.error import HTTPError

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
    winners = dict.fromkeys(w["rows"][0]["k"] for w in ws if w["rows"])
    keys = dict.fromkeys([*winners, *[r["k"] for w in ws for r in w["rows"]]])

    def fetch(k, audio):
        t = tracks[k]
        exts = (
            [".mp3", ".wav", ".flac", ".m4a", ".opus", ".ogg", ".aac", ".mp4"]
            if audio
            else [".jpg", ".jpeg", ".png", ".webp"]
        )
        ids = [x for x in t["ids"] if re.fullmatch("[A-Za-z0-9]{22}", x)]
        for name in [k] + ids:
            if not re.fullmatch("[A-Za-z0-9]{16,22}", name):
                raise ValueError("Invalid key")
            for ext in exts:
                f = dest / (name + ext)
                if f.is_file():
                    return f
        for tid in ids:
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
        print("Missing", k, "audio" if audio else "cover")

    audio = {k: fetch(k, True) for k in winners}
    hits = sum(bool(x) for x in audio.values())
    offsets = dest / "offsets.json"
    starts = json.loads(offsets.read_text("utf-8-sig")) if offsets.exists() else {}
    lengths = {}
    for key, run in itertools.groupby(
        data["weeks"], lambda w: w["rows"][0]["k"] if w["rows"] else ""
    ):
        lengths[key] = max(lengths.get(key, 0), len(list(run)) * args.step / factor)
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
    print("Audio", hits, "/", len(winners), flush=True)
    albums = {}
    count = 0
    for k in keys:
        t = tracks[k]
        album = (t["artist"], t["album"] or k)
        if album not in albums:
            file = fetch(k, False)
            if not file:
                continue
            albums[album] = file
        file = albums[album]
        if not re.fullmatch("[a-f0-9]{16}", k):
            raise ValueError("Invalid key")
        dst = dest / (k + file.suffix)
        if not dst.exists():
            with dst.open("xb") as f:
                f.write(file.read_bytes())
        count += 1
    print("Covers", count, "/", len(keys), "tracks,", len(albums), "albums")


if __name__ == "__main__":
    main()
