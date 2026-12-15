"""Cumulative or rolling Top 30 by Spotify album artist. Local HTML, CSV and HyperFrames."""

import argparse
import hashlib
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


def rolling(history, meta, window=30):
    """Keep the entire active pool so lower ranks can advance as old days expire."""
    totals, plays = Counter(), Counter()
    songs = defaultdict(Counter)
    start = min(history)
    rows, choices, changes = [], [], []
    name_order = {
        a: i
        for i, a in enumerate(
            sorted(
                {t["artist"] for t in meta.values()}, key=lambda a: (a.casefold(), a)
            )
        )
    }
    for i in range((max(history) - start).days + 1):
        today = start + dt.timedelta(days=i)
        touched = set()
        for d, sign in [(today - dt.timedelta(days=window), -1), (today, 1)]:
            for k, (n, ms) in history.get(d, {}).items():
                a = meta[k]["artist"]
                touched.add(a)
                totals[a] += sign * ms
                plays[a] += sign * n
                songs[a][k] += sign * ms
                if not songs[a][k]:
                    del songs[a][k]
                if not totals[a]:
                    del totals[a], plays[a], songs[a]
        ranked = sorted(totals, key=lambda a: (-totals[a], -plays[a], name_order[a]))
        rows.append([(a, totals[a]) for a in ranked[:10]])
        changes.append(
            [
                [a, totals[a], plays[a], len(songs.get(a, ())), name_order[a]]
                for a in sorted(touched)
            ]
        )
        choices.append([k for k, _ in songs[ranked[0]].most_common()] if ranked else [])
    standings = [[a, totals[a], plays[a], len(songs[a])] for a in ranked]
    return rows, standings, choices, changes


def rolling_music(rows, choices, meta, media, step, hold):
    """Use the highest-minute available track of the leader at each cue start."""
    schedule, offsets = [], {}
    limit = max(1, int(10.8 / step))
    for artist, group in itertools.groupby(
        rows, key=lambda day: day[0][0] if day else None
    ):
        i = len(schedule)
        end = i + sum(1 for _ in group)
        if end == len(rows):
            end += hold
        while i < end:
            options = choices[min(i, len(rows) - 1)]
            k = next(
                (x for x in options if race.findfile(media, x, meta[x], AUDIO)), ""
            )
            n = min(limit, end - i)
            if k:
                if schedule and schedule[-1] == k:
                    alias = "repeat-" + k
                    meta[alias] = dict(meta[k], ids=[k] + meta[k]["ids"])
                    k = alias
                offsets[k] = 1.25
            schedule.extend([k] * n)
            i += n
    return schedule, offsets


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


def artist_key(name):
    return hashlib.sha256(name.encode("utf8")).hexdigest()[:16]


def build_window(history, meta, folder, media, step, portraits, prepare=False):
    """Reuse the song race template at song speed, ranking artists by window time."""
    folder.mkdir(exist_ok=True, parents=True)
    rows, standings, choices, changes = rolling(history, meta)
    start = min(history)
    artists = list(
        dict.fromkeys([r[0][0] for r in rows if r] + [a for r in rows for a, _ in r])
    )
    scores = Counter()
    for day in history.values():
        for k, (_, ms) in day.items():
            scores[k] += ms
    by_artist = defaultdict(list)
    for k, _ in scores.most_common():
        by_artist[meta[k]["artist"]].extend(meta[k]["ids"][:1])
    keys = {a: artist_key(a) for a in artists}
    manifest = {keys[a]: dict(name=a, ids=by_artist[a][:3]) for a in artists}
    (folder / "profiles.json").write_text(safe(manifest), "utf8")
    if prepare:
        return
    plan, offsets = rolling_music(rows, choices, meta, media, step, 0)
    # A track key refers to audio. The independent artist key drives rank, colour and portrait.
    clips = []
    timeline = []
    active = {}
    for i, (r, k) in enumerate(zip(rows, plan)):
        day = start + dt.timedelta(days=i)
        for a, _, plays, count, _ in changes[i]:
            active[a] = (plays, count)
        entries = []
        for rank, (a, ms) in enumerate(r):
            plays, count = active[a]
            sub = (
                (meta[k]["title"] if k else "No audio preview")
                if rank == 0
                else f"{count} track" + ("s" if count != 1 else "")
            )
            entries.append(dict(k=keys[a], n=plays, ms=ms, sub=sub))
        timeline.append(dict(date=day.isoformat(), year=day.year, rows=entries))
        clips.append(dict(date=day.isoformat(), rows=[dict(k=k)] if k else []))
    tracks = {keys[a]: dict(title=a, artist=a, ids=[], isArtist=True) for a in artists}
    data = dict(
        window_days=30,
        days_per_sample=1,
        ranking="minutes",
        weeks=timeline,
        tracks=tracks,
        step=step,
        artist_mode=True,
    )
    (folder / "charts.json").write_text(safe(data), "utf8")
    race.write_csv(
        folder / "Top-10.csv",
        [["Rang", "Artist", "Minuten", "Wiedergaben", "Titel"]]
        + [
            [n, a, f"{ms / 60000:.2f}".replace(".", ","), count, titles]
            for n, (a, ms, count, titles) in enumerate(standings[:10], 1)
        ],
    )
    film = folder / "film"
    race.build(
        timeline,
        tracks,
        film,
        portraits,
        step,
        {},
        30,
        soundtrack=(clips, meta, media, offsets),
    )
    (folder / "changes.json").write_text(safe(changes), "utf8")
    artist_viewer(folder, portraits)


def artist_viewer(folder, portraits):
    import base64

    data = json.loads((folder / "charts.json").read_text("utf8"))
    changes = (folder / "changes.json").read_text("utf8")
    photos = {}
    for key, track in data["tracks"].items():
        pic = race.findfile(portraits, key, track, ["jpg", "jpeg", "webp", "png"])
        if pic:
            ext = "jpeg" if pic.suffix == ".jpg" else pic.suffix[1:]
            photos[key] = (
                "data:image/"
                + ext
                + ";base64,"
                + base64.b64encode(pic.read_bytes()).decode()
            )
    source = (BASE / "scene.html").read_text("utf-8-sig")
    renderer = (
        source.split("(()=>{", 1)[1]
        .split("// HyperFrames timeline", 1)[0]
        .replace("RACE_JSON", "data")
    )
    renderer = renderer.replace("loadPictures();", "")
    engine = (
        """function artistChart(canvas,data){
    """
        + renderer
        + """
    return t=>{
      clock.v=t;
      const i=Math.min(weeks.length-1,Math.floor(t/step));
      for(let j=Math.max(0,i-1);j<=Math.min(i+3,weeks.length-1);j++){
        for(const row of weeks[j].rows){
          if(!pics[row.k] && photos[row.k]){
            tracks[row.k].cover=photos[row.k];loadPictures({[row.k]:tracks[row.k]});
          }
        }
      }
      draw(t);
    };
    }"""
    )
    script = (
        engine
        + "\nconst photos="
        + safe(photos)
        + ";\nconst chartData="
        + safe(data)
        + ";chartData.days=chartData.weeks;chartData.date=chartData.days[0].date;chartData.duration=chartData.days.length*chartData.step;chartData.window=30;\nconst changes="
        + changes
        + ";\nconst standings=[];"
    )
    viewer = (
        (BASE / "artists.html")
        .read_text("utf-8-sig")
        .replace("All-Time Artists", "30-Day Artists")
        .replace("Kumulierte Top 30", "Top 10 der letzten 30 Tage")
        .replace(
            "Links läuft die Top 30 ab dem ersten Hörtag. Die Tabelle zeigt den Endstand. Die Suche umfasst alle Artists.",
            "Die Top 10 zeigen die Hörminuten der letzten 30 Tage. Die Suche umfasst alle Artists im angezeigten Zeitfenster.",
        )
        .replace("Top 30 von", "Top 10 von")
        .replace("++count>30", "++count>10")
        .replace("Math.min(30,count)", "Math.min(10,count)")
    )
    (folder / "30-Day-Artists.html").write_text(
        viewer.replace("/*DATA*/", script), "utf8"
    )
    print(
        len(data["weeks"]),
        "days,",
        len(photos),
        "portraits for",
        len(data["tracks"]),
        "artists",
    )


def minute_series(history, meta, names):
    """Keep every increment, including those before an artist first enters the top 30."""
    origin = min(history)
    index = {name: i for i, name in enumerate(names)}
    series = [[] for _ in names]
    totals = Counter()
    for day in sorted(history):
        increments = Counter()
        for key, (_, ms) in history[day].items():
            increments[meta[key]["artist"]] += ms
        for artist, ms in increments.items():
            totals[artist] += ms
            series[index[artist]].append([(day - origin).days, totals[artist]])
    return series


def build(history, meta, folder, media, step=0.06, window=None, lines=False):
    if window:
        return build_window(history, meta, folder, media, step, folder / "portraits")
    rows, standings, songs, first = cumulative(history, meta)
    changes = []
    start = min(history)
    hold = round(4 / step)
    folder.mkdir(exist_ok=True, parents=True)
    project = folder / "film"
    assets = project / "assets"
    assets.mkdir(exist_ok=True, parents=True)
    (project / "compositions").mkdir(exist_ok=True)
    top_names = sorted({a for row in rows for a, _ in row})
    if lines:
        top_names = [a for a, *_ in standings]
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
        clips,
        meta,
        project,
        media,
        step,
        offsets,
        half_seconds=0.14 if window else 0.26,
    )
    duration = round(len(clips) * step, 6)
    payload = dict(
        window=window,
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
    if lines:
        payload["series"] = minute_series(history, meta, top_names)
    (folder / "artists.json").write_text(safe(payload), "utf8")
    engine = (BASE / ("artist_lines.js" if lines else "artists.js")).read_text(
        "utf-8-sig"
    )
    script = engine + "\nconst chartData=" + safe(payload) + ";"
    title = "All-Time Artists Lines" if lines else "All-Time Artists"
    root = (
        (BASE / "index.html")
        .read_text("utf-8-sig")
        .replace("Weekly Top 10", title)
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
    (folder / (title.replace(" ", "-") + ".html")).write_text(
        viewer.replace(
            "/*DATA*/",
            script
            + "\nconst standings="
            + safe(standings)
            + ";\nconst changes="
            + safe(changes)
            + ";",
        ),
        "utf8",
    )
    print(
        len(days),
        "days,",
        len(standings),
        "artists,",
        len({a for row in rows for a, _ in row}),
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
    parser.add_argument("--seconds-per-day", type=float)
    parser.add_argument(
        "--lines", action="store_true", help="All-time trajectories instead of bars"
    )
    parser.add_argument("--portraits", type=Path)
    parser.add_argument(
        "--prepare", action="store_true", help="Only build the artist photo manifest"
    )
    parser.add_argument("--zone", default="Europe/Berlin")
    parser.add_argument("--exclude-platform", action="append", default=[])
    parser.add_argument(
        "--window",
        type=int,
        choices=[30],
        help="Rolling days. Omit for all-time totals.",
    )
    args = parser.parse_args()
    if args.lines and args.window:
        parser.error("--lines requires all-time ranking")
    if args.seconds_per_day is None:
        args.seconds_per_day = 3 / 7 if args.window else 0.06
    if not 1 / 30 <= args.seconds_per_day <= 1:
        parser.error("Use between 1/30 and 1 second per day.")
    history, meta = race.read_history(
        args.zip, ZoneInfo(args.zone), args.exclude_platform
    )
    if args.window:
        build_window(
            history,
            meta,
            args.out,
            args.media,
            args.seconds_per_day,
            args.portraits or args.out / "portraits",
            args.prepare,
        )
    else:
        build(
            history, meta, args.out, args.media, args.seconds_per_day, lines=args.lines
        )


if __name__ == "__main__":
    main()
