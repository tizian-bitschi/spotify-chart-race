"""Build a local HyperFrames chart race from Spotify Extended Streaming History."""

import argparse
import csv
import datetime as dt
import hashlib
import html
import json
import re
import shutil
import subprocess
import wave
import zipfile
from collections import Counter, defaultdict
from pathlib import Path
from zoneinfo import ZoneInfo

import local_media

BASE = Path(__file__).resolve().parent


def play_date(record, zone):
    """Prefer a plausible offline play time over the later sync timestamp."""
    synced = dt.datetime.fromisoformat(record["ts"].replace("Z", "+00:00"))
    stamp = record.get("offline_timestamp")
    if record.get("offline") is True and type(stamp) in (int, float) and stamp > 0:
        # Older exports use milliseconds, newer ones use seconds.
        seconds = stamp / 1000 if stamp >= 10**12 else stamp
        if 0 <= synced.timestamp() - seconds <= 30 * 86400:
            return dt.datetime.fromtimestamp(seconds, zone).date()
    return synced.astimezone(zone).date()


def read_history(src, zone, excluded_platforms=(), ranking="minutes", cap_minutes=None):
    by_time = ranking == "minutes"
    if cap_minutes is not None and (not by_time or cap_minutes < 1):
        raise ValueError("A positive cap requires minute ranking")
    by_day = defaultdict(dict)
    meta = {}
    with zipfile.ZipFile(src) as z:
        for path in sorted(z.namelist()):
            if not re.search(r"Streaming_History_Audio.*\.json$", path, re.I):
                continue
            for r in json.loads(z.read(path).decode("utf-8-sig")):
                title = r.get("master_metadata_track_name")
                artist = r.get("master_metadata_album_artist_name")
                ms = r.get("ms_played") or 0
                if (
                    not title
                    or not artist
                    or ms < 30000
                    or (by_time and ms == 30000)
                    or (
                        not by_time
                        and (
                            r.get("skipped") is True or r.get("reason_end") == "fwdbtn"
                        )
                    )
                    or r.get("platform") in excluded_platforms
                ):
                    continue
                day = play_date(r, zone)
                k = hashlib.sha256((artist + "\0" + title).encode()).hexdigest()[:16]
                info = meta.setdefault(
                    k, dict(title=title, artist=artist, albums=Counter(), ids=Counter())
                )
                info["albums"][r.get("master_metadata_album_album_name") or ""] += 1
                uri = r.get("spotify_track_uri") or ""
                if re.fullmatch("spotify:track:[A-Za-z0-9]{22}", uri):
                    info["ids"][uri[14:]] += 1
                s = by_day[day].setdefault(k, [0, 0])
                s[0] += 1
                s[1] += min(ms, cap_minutes * 60000) if cap_minutes else ms
    if not by_day:
        raise SystemExit(
            "No qualifying tracks. Use the Extended Streaming History ZIP."
        )
    for m in meta.values():
        m["ids"] = list(dict(m["ids"].most_common()))
        m["spotify_url"] = (
            "https://open.spotify.com/track/" + m["ids"][0] if m["ids"] else ""
        )
        m["album"] = m.pop("albums").most_common()[0][0]
    return by_day, meta


def read_zip(
    src, zone, window, excluded_platforms=(), ranking="minutes", cap_minutes=None
):
    by_day, meta = read_history(src, zone, excluded_platforms, ranking, cap_minutes)
    by_time = ranking == "minutes"
    weeks = []
    d = min(by_day)
    end = max(by_day)
    while d <= end:
        rolling = defaultdict(lambda: [0, 0])
        for back in range(window):
            for key, (n, ms) in by_day.get(d - dt.timedelta(days=back), {}).items():
                rolling[key][0] += n
                rolling[key][1] += ms

        def score(item):
            key, (plays, ms) = item
            return (-ms, -plays, key) if by_time else (-plays, -ms, key)

        items = sorted(rolling.items(), key=score)[:10]
        y, n, _ = d.isocalendar()
        weeks.append(
            dict(
                date=d.isoformat(),
                year=d.year,
                week=n,
                rows=[dict(k=k, n=s[0], ms=s[1]) for k, s in items],
            )
        )
        d += dt.timedelta(days=1)
    return weeks, meta


def leader(w):
    return w["rows"][0]["k"] if w["rows"] else ""


def consecutive_runs(days, key, starts_run=lambda day: False):
    i = 0
    while i < len(days):
        k = key(days[i])
        j = i + 1
        while j < len(days) and not starts_run(days[j]) and key(days[j]) == k:
            j += 1
        yield i, j, k
        i = j


def spans(weeks):
    """Split runs of the same recording at explicit music cue starts."""
    return consecutive_runs(weeks, leader, lambda day: day.get("cue_start"))


def write_csv(path, rows):
    with path.open("w", encoding="utf-8-sig", newline="") as f:
        csv.writer(f, delimiter=";").writerows(
            [
                [
                    (
                        "'" + v
                        if isinstance(v, str) and v.startswith(("=", "+", "-", "@"))
                        else v
                    )
                    for v in row
                ]
                for row in rows
            ]
        )


def mix_audio(weeks, tracks, folder, media, step, offsets, prior=0, half_seconds=None):
    assets = folder / "assets"
    cues = [
        [
            "start_s",
            "end_s",
            "date",
            "key",
            "artist",
            "title",
            "spotify_ids",
            "status",
            "source_s",
            "spotify_url",
        ]
    ]
    missing = set()
    ok = 0
    rate = 48000
    # Keep one span pending. Crossfade only available source handles, never shorten a week.
    import math
    from array import array

    half = (
        round(min(0.27, step * 0.41) * rate)
        if half_seconds is None
        else round(rate * half_seconds)
    )

    def blend(left, right, frames):
        out = array("h")
        for n in range(frames):
            t = (n + 0.5) / frames
            theta = math.pi * 0.5 * t
            x, y = math.cos(theta), math.sin(theta)
            for pos in (n * 2, n * 2 + 1):
                v = (left[pos] * x if left is not None else 0) + (
                    right[pos] * y if right is not None else 0
                )
                out.append(max(-32768, min(32767, round(v))))
        return out

    def edge(buf, opening):
        length = min(int(0.65 * rate), len(buf) // 5)
        if length and opening:
            buf[: length * 2] = blend(None, buf, length)
        elif length:
            buf[-length * 2 :] = blend(buf[-length * 2 :], None, length)

    pending = None
    had_audio = False
    with wave.open(str(assets / "mix.wav"), "wb") as wav:
        wav.setparams((2, 2, rate, 0, "NONE", "NONE"))
        for i, j, k in spans(weeks):
            m = tracks.get(k, {})
            sec = (j - i) * step
            f = local_media.recording(media, k, m) if k else None
            start = weeks[i].get("source_s", offsets.get(k, 0))
            if i == 0:
                start += prior * step
            before = min(half, max(0, round(start * rate))) if f else 0
            samples = array("h")
            if f:
                dur = sec + (before + half) / rate
                samples.frombytes(
                    subprocess.check_output(
                        [
                            "ffmpeg",
                            "-v",
                            "error",
                            "-ss",
                            str(max(0, start - before / rate)),
                            "-i",
                            str(f),
                            "-t",
                            str(dur),
                            "-vn",
                            "-af",
                            f"atrim=duration={dur},loudnorm=I=-16:TP=-3:LRA=9",
                            "-ac",
                            "2",
                            "-ar",
                            str(rate),
                            "-f",
                            "s16le",
                            "-",
                        ]
                    )
                )
            size = (round(j * step * rate) - round(i * step * rate)) * 2
            head = samples[: before * 2]
            body = samples[before * 2 : before * 2 + size]
            tail = samples[before * 2 + size : before * 2 + size + 2 * half]
            status = (
                "silence"
                if not k
                else "missing"
                if not f
                else "short"
                if len(body) < size - rate // 10
                else "ready"
            )
            if status in ("missing", "short"):
                missing.add(k)
            if body:
                ok += 1
            if pending is not None:
                last, extra = pending
                n = min(len(head) // 2, len(extra) // 2, len(body) // 2, len(last) // 2)
                if n > rate // 20:
                    cross = blend(
                        last[-2 * n :] + extra[: 2 * n],
                        head[-2 * n :] + body[: 2 * n],
                        2 * n,
                    )
                    last[-2 * n :] = cross[: 2 * n]
                    body[: 2 * n] = cross[2 * n :]
                else:
                    if had_audio:
                        edge(last, False)
                    edge(body, True)
                wav.writeframes(last.tobytes())
            else:
                edge(body, True)
            had_audio = bool(body)
            if len(body) < size:
                edge(body, False)
                body.extend(array("h", [0]) * (size - len(body)))
                had_audio = False
            pending = body, tail
            cues.append(
                [
                    round(i * step, 6),
                    round(j * step, 6),
                    weeks[i]["date"],
                    k,
                    m.get("artist", ""),
                    m.get("title", ""),
                    ",".join(m.get("ids", [])),
                    status,
                    start,
                    m.get("spotify_url", ""),
                ]
            )
        if had_audio:
            edge(pending[0], False)
        wav.writeframes(pending[0].tobytes())
    write_csv(folder / "cues.csv", cues)
    if not ok:
        (assets / "mix.wav").unlink()
    return ok, missing


def write_scene(
    folder, duration, weeks, tracks, step, window, ranking, offset_seconds=0, artist_mode=False
):
    data = json.dumps(
        dict(
            ranking=ranking,
            window_days=window,
            days_per_sample=1,
            weeks=weeks,
            tracks=tracks,
            step=step,
            offset_seconds=offset_seconds,
            artist_mode=artist_mode,
        ),
        ensure_ascii=False,
        separators=(",", ":"),
    ).replace("<", r"\u003c")
    (folder / "compositions/race.html").write_text(
        (BASE / "scene.html").read_text("utf-8-sig")
        .replace("DURATION", str(duration))
        .replace("RACE_RENDERER", (BASE / "race.js").read_text("utf8"))
        .replace("RACE_JSON", data),
        "utf8",
    )


def project_tracks(weeks, meta, media, assets):
    tracks = {r["k"]: dict(meta[r["k"]]) for w in weeks for r in w["rows"]}
    for k, m in tracks.items():
        if "film_portrait_ext" in m:
            # A rebuild can leave older formats in assets. Use only the film's choice.
            ext = m["film_portrait_ext"]
            if not ext:
                continue
            if not re.fullmatch("[a-f0-9]{16}", k) or ext not in local_media.PICTURE_SUFFIXES:
                raise ValueError("Invalid film portrait")
            art = media / (k + ext)
        else:
            art = local_media.picture(media, k, m)
        if art:
            dst = assets / (k + art.suffix)
            shutil.copyfile(art, dst)
            m["cover"] = "assets/" + dst.name
    return tracks


def write_index(folder, duration, audio=False, title="Weekly Top 10"):
    tag = (
        f'<audio id="music" class="clip" data-start="0" data-duration="{duration}" '
        'data-track-index="1" src="assets/mix.wav"></audio>'
        if audio else ""
    )
    (folder / "index.html").write_text(
        (BASE / "index.html").read_text("utf-8-sig")
        .replace("Weekly Top 10", title)
        .replace("DURATION", str(duration))
        .replace("AUDIO_TAG", tag),
        "utf8",
    )


def build(
    weeks, meta, folder, media, step, offsets, window, prior=0, ranking="minutes", soundtrack=None,
    artist_mode=False,
):
    assets = folder / "assets"
    assets.mkdir(exist_ok=True, parents=True)
    (folder / "compositions").mkdir(exist_ok=True)
    shutil.copyfile(BASE / "gsap.min.js", assets / "gsap.min.js")
    tracks = project_tracks(weeks, meta, media, assets)
    duration = round(step * len(weeks), 8)
    if soundtrack is not None:
        audio_days,audio_meta,audio_media,audio_offsets=soundtrack
        if len(audio_days)!=len(weeks):
            raise ValueError("Timeline and audio length differ")
        ok,missing=mix_audio(audio_days,audio_meta,folder,audio_media,step,audio_offsets)
    else:
        ok, missing = mix_audio(weeks, tracks, folder, media, step, offsets, prior)
    write_scene(folder, duration, weeks, tracks, step, window, ranking, artist_mode=artist_mode)
    write_index(folder, duration, audio=bool(ok))
    (folder / "hyperframes.json").write_text('{"authoringSkill":"hyperframes"}')
    print(
        folder,
        duration,
        "s |",
        len(missing),
        "missing/short tracks |",
        ok,
        "audio clips",
    )
    return tracks


def main():
    p = argparse.ArgumentParser()
    p.add_argument("zip", type=Path)
    p.add_argument("--out", type=Path, default=Path("race-build"))
    p.add_argument("--media", type=Path, default=BASE / "media")
    p.add_argument(
        "--mode", choices=["preview", "full", "years", "all", "data"], default="preview"
    )
    p.add_argument("--step", type=int, default=3, choices=range(1, 31))
    p.add_argument("--zone", default="Europe/Berlin")
    p.add_argument(
        "--exclude-platform",
        action="append",
        default=[],
        help="Exclude an exact Spotify platform value. May be repeated.",
    )
    p.add_argument(
        "--window", type=int, default=30, help="Trailing calendar days (7 or 30)"
    )
    p.add_argument("--ranking", choices=["minutes", "plays"], default="minutes")
    p.add_argument(
        "--cap-minutes", type=int, help="Optional maximum minutes per qualifying play"
    )
    a = p.parse_args()
    if a.cap_minutes is not None and (a.cap_minutes < 1 or a.ranking != "minutes"):
        p.error("--cap-minutes requires a positive integer and minute ranking")
    window = a.window
    if window not in (7, 30):
        p.error("Choose 7 or 30 days")
    weeks, meta = read_zip(
        a.zip, ZoneInfo(a.zone), window, a.exclude_platform, a.ranking, a.cap_minutes
    )
    root = a.out
    root.mkdir(exist_ok=True, parents=True)
    win = list(dict.fromkeys(leader(w) for w in weeks if leader(w)))
    used = {r["k"] for w in weeks for r in w["rows"]}
    (root / "charts.json").write_text(
        json.dumps(
            dict(
                ranking=a.ranking,
                cap_minutes=a.cap_minutes,
                window_days=window,
                days_per_sample=1,
                weeks=weeks,
                tracks={k: meta[k] for k in sorted(used)},
            ),
            ensure_ascii=False,
        ),
        "utf8",
    )
    write_csv(
        root / "winners.csv",
        [["key", "artist", "title", "album", "spotify_ids", "spotify_url"]]
        + [
            [
                k,
                meta[k]["artist"],
                meta[k]["title"],
                meta[k]["album"],
                ",".join(meta[k]["ids"]),
                meta[k]["spotify_url"],
            ]
            for k in win
        ],
    )
    print(
        len(weeks),
        "days,",
        len(win),
        "winners,",
        sum(not leader(w) for w in weeks),
        "empty days",
    )
    items = []
    for k in win:
        t = meta[k]
        urls = ["https://open.spotify.com/track/" + x for x in t["ids"]]
        links = " ".join(
            f'<a href="{url}" target="_blank" rel="noreferrer">{"Spotify ↗" if not j else "V" + str(j + 1)}</a>'
            for j, url in enumerate(urls)
        )
        items.append(
            f"<li><div><strong>{html.escape(t['title'])}</strong><br>{html.escape(t['artist'])}</div><div>{links}</div></li>"
        )
    header = """<!doctype html><html lang="de"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Spitzenreiter</title><style>body{background:#161227;color:#f9f5ee;font:18px system-ui;max-width:780px;margin:6vh auto;padding:0 16px}h1{font-size:clamp(30px,7vw,56px);letter-spacing:-.05em}input{width:100%;padding:14px;font:inherit;border:0;border-radius:8px;box-sizing:border-box}ul{padding:0}li{display:flex;align-items:center;justify-content:space-between;border-top:1px solid #49445f;gap:12px;padding:18px 0;color:#d4cced}strong{color:white}a{display:inline-block;color:#d6ff78;padding:6px;white-space:nowrap}li div+div{text-align:right}li[hidden]{display:none}</style>"""
    (root / "links.html").write_text(
        header
        + f'<h1>{len(win)} Spitzenreiter</h1><p>Nach dem ersten Sieg sortiert. V2, V3 usw. öffnen weitere Spotify-Versionen.</p><input type="search" placeholder="Titel oder Interpret suchen" aria-label="Suche" oninput="for(const row of document.querySelectorAll(&apos;li&apos;)) row.hidden=!row.firstChild.textContent.toLowerCase().includes(this.value.toLowerCase())"><ul>'
        + "".join(items)
        + "</ul></html>",
        "utf8",
    )
    off = a.media / "offsets.json"
    offsets = json.loads(off.read_text("utf-8-sig")) if off.exists() else {}

    def emit(ws, name, prior=0):
        build(
            ws,
            meta,
            root / name,
            a.media,
            a.step / 7,
            offsets,
            window,
            prior,
            a.ranking,
        )

    if a.mode in ("preview", "all"):
        emit(weeks[: max(1, 420 // a.step)], "preview")
    if a.mode in ("full", "all"):
        emit(weeks, "full")
    if a.mode in ("years", "all"):
        for year in sorted(set(w["year"] for w in weeks)):
            idx = next(i for i, w in enumerate(weeks) if w["year"] == year)
            prior = 0
            while idx > prior and leader(weeks[idx - prior - 1]) == leader(weeks[idx]):
                prior += 1
            emit([w for w in weeks if w["year"] == year], str(year), prior)


if __name__ == "__main__":
    main()
