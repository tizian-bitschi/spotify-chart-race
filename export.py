"""Render one year at a time and join the results with the continuous master mix."""

import argparse
import csv
import datetime as dt
import json
import os
import re
import shutil
import subprocess as sp
from pathlib import Path

import race


def export_ranking(data):
    """Artist charts are always ranked and displayed by time, even in older slices."""
    if data.get("artist_mode") or any(
        t.get("isArtist") for t in data["tracks"].values()
    ):
        return "minutes"
    return data.get("ranking", "plays")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("charts", type=Path)
    parser.add_argument("--media", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--step", type=int, default=3, choices=range(1, 31))
    parser.add_argument("--allow-missing", action="store_true")
    args = parser.parse_args()
    src = Path(__file__).resolve().parent
    data = json.loads(args.charts.read_text("utf-8-sig"))
    days, tracks = data["weeks"], data["tracks"]
    window = data["window_days"]
    ranking = export_ranking(data)
    if not days or data.get("days_per_sample") != 1 or window not in (7, 30):
        parser.error("Use charts.json from race.py --mode data")
    if any(
        not re.fullmatch("[a-f0-9]{16}", k)
        or any(not re.fullmatch("[a-zA-Z0-9]{22}", tid) for tid in m["ids"])
        for k, m in tracks.items()
    ):
        parser.error("Invalid track key or ID")
    cli = shutil.which("hyperframes.cmd" if os.name == "nt" else "hyperframes")
    if not cli:
        parser.error("Install HyperFrames CLI")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    base = out / "build"
    base.mkdir()
    media = args.media.resolve()
    artist_mode = data.get("artist_mode") is True
    step = data["step"] if artist_mode else args.step / 7
    report = out / "Fortschritt.txt"

    def update(msg):
        text = dt.datetime.now().isoformat(timespec="seconds") + "  " + msg
        print(text, flush=True)
        with report.open("a", encoding="utf-8") as file:
            file.write(text + "\n")

    def run(cmd):
        sp.run(cmd, cwd=base, check=True)

    offsets = (
        json.loads((media / "offsets.json").read_text("utf-8-sig"))
        if (media / "offsets.json").exists()
        else {}
    )
    if artist_mode:
        master = args.charts.resolve().parent / "film"
        media = master / "assets"
        if not (master / "cues.csv").is_file():
            parser.error("Build the artist film with artists.py --window 30 first.")
        update("Artist-Profilbilder und Tonspur werden aus dem Filmprojekt übernommen.")
    else:
        update("Tonspur wird gemischt.")
        master = base / "master"
        race.build(days, tracks, master, media, step, offsets, window, ranking=ranking)
    shutil.copyfile(master / "cues.csv", out / "Musikeinsaetze.csv")
    rows = list(
        csv.DictReader((master / "cues.csv").open(encoding="utf-8-sig"), delimiter=";")
    )
    bad = [x for x in rows if x["status"] in ["short", "missing"]]
    update(
        f"Tonspur fertig. {len(bad)} fehlende oder zu kurze Ausschnitte. Details in Musikeinsaetze.csv."
    )
    wav = master / "assets/mix.wav"
    if not wav.exists():
        raise RuntimeError("Tonspur fehlt")
    if bad and not args.allow_missing:
        raise SystemExit("Fehlende oder kurze Aufnahmen. Siehe Musikeinsaetze.csv.")
    years = sorted({w["year"] for w in days})
    files = []
    for year in years:
        first = next(j for j, w in enumerate(days) if w["year"] == year)
        end = first + sum(w["year"] == year for w in days)
        f0, f1 = round(first * 30 * step), round(end * 30 * step)
        duration = (f1 - f0) / 30
        job = base / str(year)
        assets = job / "assets"
        assets.mkdir(exist_ok=True, parents=True)
        (job / "compositions").mkdir(exist_ok=True)
        keys = {r["k"] for w in days[max(0, first - 2) : end + 2] for r in w["rows"]}
        subset = {k: dict(tracks[k]) for k in keys}
        for k, m in subset.items():
            art = race.findfile(media, k, m, ["jpg", "jpeg", "png", "webp"])
            if art:
                dst = assets / (k + art.suffix)
                shutil.copyfile(art, dst)
                m["cover"] = "assets/" + dst.name
        # Keep the neighboring dates so the ranking and the moving calendar continue across cuts.
        start = max(0, first - 4)
        series = days[start : end + 4]
        obj = dict(
            ranking=ranking, window_days=window, step=step, weeks=series, tracks=subset
        )
        raw = json.dumps(obj, ensure_ascii=False, separators=(",", ":")).replace(
            "<", r"\u003c"
        )
        scene = (
            (src / "scene.html")
            .read_text("utf-8-sig")
            .replace(
                "function draw(time){",
                "function draw(time){time+=" + str(f0 / 30 - start * step) + ";",
            )
        )
        (job / "compositions/race.html").write_text(
            scene.replace("DURATION", str(duration)).replace("RACE_JSON", raw), "utf8"
        )
        (job / "index.html").write_text(
            (src / "index.html")
            .read_text("utf-8-sig")
            .replace("DURATION", str(duration))
            .replace("AUDIO_TAG", ""),
            "utf8",
        )
        shutil.copyfile(src / "gsap.min.js", assets / "gsap.min.js")
        shutil.copyfile(master / "hyperframes.json", job / "hyperframes.json")
        vid = base / f"video{year}.mp4"
        files.append(vid)
        if not valid(vid, duration):
            update(f"{year} wird gerendert.")
            for attempt in range(2):
                temp = base / f"capture{year}-{os.getpid()}-{attempt}.mp4"
                cmd = [
                    cli,
                    "render",
                    "--fps",
                    "30",
                    "--quality",
                    "standard",
                    "--output",
                    str(temp),
                ]
                if attempt:
                    cmd += ["--workers", "1"]
                last = -1
                with sp.Popen(
                    cmd,
                    cwd=job,
                    stdout=sp.PIPE,
                    stderr=sp.STDOUT,
                    text=True,
                    encoding="utf8",
                    errors="replace",
                ) as proc:
                    for line in proc.stdout:
                        print(line.rstrip(), flush=True)
                        match = re.search(r'"pct":(\d+)', line)
                        if match and int(match[1]) // 10 > last:
                            last = int(match[1]) // 10
                            update(f"{year} · {match[1]} %")
                if proc.returncode == 0 and valid(temp, duration):
                    temp.replace(vid)
                    break
            if not valid(vid, duration):
                raise RuntimeError(f"Renderfehler {year}")
        annual = out / f"{year}.mp4"
        if not valid(annual, duration, True):
            tmp = base / f"year{year}.mp4"
            run(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-nostdin",
                    "-y",
                    "-i",
                    vid,
                    "-ss",
                    str(f0 / 30),
                    "-i",
                    wav,
                    "-t",
                    str(duration),
                    "-map",
                    "0:v",
                    "-map",
                    "1:a",
                    "-c:v",
                    "copy",
                    "-c:a",
                    "aac",
                    "-b:a",
                    "224k",
                    "-movflags",
                    "+faststart",
                    tmp,
                ]
            )
            if not valid(tmp, duration, True):
                raise RuntimeError(f"Prüfung fehlgeschlagen {year}")
            tmp.replace(annual)
        update(f"{year}.mp4 ist fertig und geprüft.")
    update("Zusammenfügen der Jahresabschnitte mit der durchgehenden Tonspur.")
    (base / "list.txt").write_text("".join("file '" + p.name + "'\n" for p in files))
    final = base / "complete.mp4"
    run(
        [
            "ffmpeg",
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-f",
            "concat",
            "-safe",
            "1",
            "-i",
            "list.txt",
            "-i",
            wav,
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "224k",
            "-movflags",
            "+faststart",
            final,
        ]
    )
    if not valid(final, len(days) * step, True):
        raise RuntimeError("Dauer des Gesamtfilms stimmt nicht")
    final.replace(out / f"Chart-Race-{years[0]}-{years[-1]}.mp4")
    update(
        f"Fertig. Gesamtfilm und Jahresvideos geprüft. Fehlende oder zu kurze Musikeinsätze: {len(bad)}."
    )


def valid(path, duration, audio=False):
    if not path.is_file():
        return False
    try:
        streams = json.loads(
            sp.check_output(
                ["ffprobe", "-v", "error", "-show_streams", "-of", "json", path]
            )
        )["streams"]
        return any(
            s.get("width") == 1080
            and s.get("height") == 1920
            and abs(float(s["duration"]) - duration) < 0.12
            for s in streams
        ) and (
            not audio
            or any(
                s["codec_type"] == "audio"
                and abs(float(s["duration"]) - duration) < 0.15
                for s in streams
            )
        )
    except (sp.CalledProcessError, KeyError, ValueError):
        return False


if __name__ == "__main__":
    main()
