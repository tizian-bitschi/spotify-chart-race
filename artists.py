"""Cumulative Top 30 by Spotify album artist. Local HTML, CSV and HyperFrames."""

import argparse
import datetime as dt
import itertools
import json
import math
import shutil
import subprocess
from collections import Counter, defaultdict
from pathlib import Path
from zoneinfo import ZoneInfo
import race

BASE = Path(__file__).resolve().parent
AUDIO = ["mp3", "m4a", "wav", "flac", "ogg", "opus", "aac", "mp4"]


def cumulative(history, meta):
    """Update a daily leaderboard. Only changed artists can enter from below."""
    totals = Counter()
    plays = Counter()
    songs = defaultdict(Counter)
    first = {}
    start = min(history)
    rows = []
    top = []
    for i in range((max(history) - start).days + 1):
        day = start + dt.timedelta(days=i)
        candidates = set(top)
        for k, (n, ms) in history.get(day, {}).items():
            artist = meta[k]["artist"]
            totals[artist] += ms
            plays[artist] += n
            songs[artist][k] += ms
            first.setdefault(k, i)
            candidates.add(artist)

        def order(a):
            return (-totals[a], -plays[a], a.casefold(), a)

        top = sorted(candidates, key=order)[:30]
        rows.append([(a, totals[a]) for a in top])
    standings = [
        [a, totals[a], plays[a], len(songs[a])] for a in sorted(totals, key=order)
    ]
    return rows, standings, songs, first


def audio_schedule(rows, songs, first, meta, media, step, hold):
    """Rotate locally available excerpts while the artist remains on top."""
    lengths = {}
    schedule = []
    offsets = {}
    for artist, group in itertools.groupby(rows, key=lambda day: day[0][0]):
        i = len(schedule)
        end = i + sum(1 for _ in group)
        if end == len(rows):
            end += hold
        tracks = []
        for k, _ in songs[artist].most_common():
            f = race.findfile(media, k, meta[k], AUDIO)
            if not f:
                continue
            if k not in lengths:
                probe = subprocess.run(
                    [
                        "ffprobe",
                        "-v",
                        "error",
                        "-show_entries",
                        "format=duration",
                        "-of",
                        "csv=p=0",
                        f,
                    ],
                    capture_output=True,
                    text=True,
                )
                try:
                    lengths[k] = float(probe.stdout)
                except ValueError:
                    lengths[k] = 0
            if lengths[k] >= 2:
                tracks.append(k)
            if len(tracks) >= 18:
                break
        recent = []
        while i < end:
            if not tracks:
                schedule.extend([""] * (end - i))
                break
            eligible = [k for k in tracks if first[k] <= i] or tracks
            k = next((k for k in eligible if k not in recent), None)
            if k is None:
                k = next((k for k in tracks if k not in recent), tracks[0])
            limit = max(1, int(min(12, lengths[k] - 1.5) / step))
            size = end - i
            take = math.ceil(size / math.ceil(size / limit))
            if len(tracks) == 1 and size * step < lengths[k] - 1:
                take = size
            if len(tracks) == 1 and recent and recent[-1] == k:
                # Prevent adjacent uses of a short recording from merging into one long cue.
                alias = "repeat-" + k
                meta[alias] = dict(meta[k], ids=[k] + meta[k]["ids"])
                k = alias
            recent.append(k)
            if len(recent) >= len(tracks) and len(tracks) > 1:
                recent = recent[-(len(tracks) - 1) :]
            offsets[k] = min(
                offsets.get(k, 4),
                max(0.3, (lengths[k.removeprefix("repeat-")] - take * step) / 2),
            )
            schedule.extend([k] * take)
            i += take
    return schedule, offsets


def safe(data):
    return json.dumps(
        data, ensure_ascii=False, separators=(",", ":"), allow_nan=False
    ).replace("<", r"\u003c")


def build(history, meta, folder, media, step=0.06):
    rows, standings, songs, first = cumulative(history, meta)
    start = min(history)
    hold = round(4 / step)
    folder.mkdir(exist_ok=True, parents=True)
    project = folder / "film"
    assets = project / "assets"
    assets.mkdir(exist_ok=True, parents=True)
    (project / "compositions").mkdir(exist_ok=True)
    top_names = sorted({a for row in rows for a, _ in row})
    ids = {a: i for i, a in enumerate(top_names)}
    days = [[[ids[a], ms] for a, ms in row] for row in rows]
    schedule, offsets = audio_schedule(rows, songs, first, meta, media, step, hold)
    clips = [
        dict(
            date=(start + dt.timedelta(days=min(i, len(rows) - 1))).isoformat(),
            rows=[dict(k=k)] if k else [],
        )
        for i, k in enumerate(schedule)
    ]
    cues = [[i, meta[k]["title"] if k else ""] for i, _, k in race.spans(clips)]
    audio, missing = race.mix_audio(
        clips, meta, project, media, step, offsets, half_seconds=0.26
    )
    duration = round(len(clips) * step, 6)
    payload = dict(
        names=top_names,
        days=days,
        date=start.isoformat(),
        step=step,
        cues=cues,
        duration=duration,
    )
    race.write_csv(
        folder / "Top-30.csv",
        [["Rang", "Artist", "Minuten", "Wiedergaben", "Titel"]]
        + [
            [n, a, f"{ms / 60000:.2f}".replace(".", ","), count, tracks]
            for n, (a, ms, count, tracks) in enumerate(standings[:30], 1)
        ],
    )
    (folder / "artists.json").write_text(safe(payload), "utf8")
    engine = (BASE / "artists.js").read_text("utf-8-sig")
    script = engine + "\nconst chartData=" + safe(payload) + ";"
    root = (
        (BASE / "index.html")
        .read_text("utf-8-sig")
        .replace("Weekly Top 10", "All-Time Artists")
        .replace("DURATION", str(duration))
    )
    tag = f'<audio id="music" class="clip" data-start="0" data-duration="{duration}" data-track-index="1" src="assets/mix.wav"></audio>'
    (project / "index.html").write_text(
        root.replace("AUDIO_TAG", tag if audio else ""), "utf8"
    )
    scene = """<template><style>#root{position:absolute;inset:0}</style>
<div id="root" data-composition-id="race" data-width="1080" data-height="1920" data-duration="DURATION">
<canvas id="board" class="clip" data-start="0" data-duration="DURATION" data-track-index="0" width="1080" height="1920"></canvas></div>
<script>(()=>{
SCRIPT
const draw=artistChart(document.getElementById('board'),chartData),clock={t:0};
const tl=gsap.timeline({paused:true});
tl.to(clock,{t:DURATION,duration:DURATION,ease:'none',onUpdate:()=>draw(clock.t)},0);
window.addEventListener('hf-seek',e=>{if(Number.isFinite(e.detail?.time))draw(e.detail.time)});
draw(0);window.__timelines.race=tl;
})();</script></template>"""
    (project / "compositions/race.html").write_text(
        scene.replace("DURATION", str(duration)).replace("SCRIPT", script), "utf8"
    )
    shutil.copyfile(BASE / "gsap.min.js", assets / "gsap.min.js")
    (project / "hyperframes.json").write_text(
        '{"authoringSkill":"hyperframes"}', "utf8"
    )
    viewer = (BASE / "artists.html").read_text("utf-8-sig")
    (folder / "All-Time-Artists.html").write_text(
        viewer.replace(
            "/*DATA*/", script + "\nconst standings=" + safe(standings) + ";"
        ),
        "utf8",
    )
    print(
        len(days),
        "days,",
        len(standings),
        "artists,",
        len(ids),
        "in top 30,",
        duration,
        "seconds,",
        audio,
        "clips,",
        len(missing),
        "missing or short",
    )
    if not audio:
        print("No local audio. Rendering without sound.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("zip", type=Path)
    parser.add_argument("--out", type=Path, default=Path("artist-build"))
    parser.add_argument("--media", type=Path, default=BASE / "media")
    parser.add_argument("--seconds-per-day", type=float, default=0.06)
    parser.add_argument("--zone", default="Europe/Berlin")
    parser.add_argument("--exclude-platform", action="append", default=[])
    args = parser.parse_args()
    if not 1 / 30 <= args.seconds_per_day <= 1:
        parser.error("Use between 1/30 and 1 second per day.")
    history, meta = race.read_history(
        args.zip, ZoneInfo(args.zone), args.exclude_platform
    )
    build(history, meta, args.out, args.media, args.seconds_per_day)


if __name__ == "__main__":
    main()
