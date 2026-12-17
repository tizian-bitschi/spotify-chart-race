import csv
import json
import os
import subprocess
from dataclasses import dataclass
from datetime import date
from pathlib import Path
from urllib.parse import parse_qs
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile


SETTINGS = "settings.txt"
WARNINGS = "warnings.json"
NO_SOUNDTRACK = 22
ZONES = frozenset(Path(__file__).with_name("zones.txt").read_text(encoding="utf-8").splitlines())


@dataclass(frozen=True)
class Variant:
    command: str
    flags: tuple[str, ...]
    html: str
    csv: str


VARIANTS = {
    "songs-30": Variant("songs", ("--mode", "data", "--window", "30"), "Songs.html", "winners.csv"),
    "songs-7": Variant("songs", ("--mode", "data", "--window", "7"), "Songs.html", "winners.csv"),
    "artists-30": Variant("artists", ("--window", "30"), "30-Day-Artists.html", "Top-10.csv"),
    "artists-bars": Variant("artists", (), "All-Time-Artists.html", "Top-30.csv"),
    "artists-lines": Variant("artists", ("--lines",), "All-Time-Artists-Lines.html", "Top-30.csv"),
}
SONG_NAMES = {name for name, variant in VARIANTS.items() if variant.command == "songs"}


@dataclass(frozen=True)
class View:
    name: str
    outputs: frozenset[str]
    options: tuple[str, ...] = ()


def parse_view(name, params, outputs):
    def setting(key, default=""):
        values = params.pop(f"{name}.{key}", [default])
        if len(values) != 1 or "\0" in values[0]:
            raise ValueError("Ungültige Einstellungen.")
        return values[0]

    zone = setting("zone", "Europe/Berlin")
    if zone not in ZONES:
        raise ValueError(f"Unbekannte Zeitzone für {name}. Gib zum Beispiel Europe/Berlin ein.")
    options = ["--zone=" + zone]
    for platform in setting("exclude").splitlines():
        if platform:
            options.append("--exclude-platform=" + platform)

    if name in SONG_NAMES:
        ranking = setting("ranking", "minutes")
        if ranking not in ("minutes", "plays"):
            raise ValueError("Ungültige Wertung.")
        options.append("--ranking=" + ranking)
        cap = setting("cap")
        if cap:
            if ranking != "minutes" or not cap.isdecimal() or len(cap) > 10 or not 1 <= int(cap) <= 4294967295:
                raise ValueError("Nur die Zeitwertung erlaubt eine positive ganze Minutengrenze.")
            options.append("--cap-minutes=" + str(int(cap)))
    return View(name, outputs, tuple(options))


def parse_views(query):
    params = parse_qs(query, keep_blank_values=True)
    names = params.pop("view", [])
    if not names:
        raise ValueError("Wähle mindestens eine Ansicht.")
    if len(names) != len(set(names)) or not set(names) <= VARIANTS.keys():
        raise ValueError("Ungültige Auswahl.")
    outputs = params.pop("output", [])
    if not outputs:
        raise ValueError("Wähle mindestens eine Ausgabe.")
    selected = frozenset(outputs)
    if len(selected) != len(outputs) or not selected <= {"film", "years", "html", "csv"}:
        raise ValueError("Ungültige Ausgabe.")
    views = [parse_view(name, params, selected) for name in names]
    if params:
        raise ValueError("Diese Ansicht unterstützt die gewählten Einstellungen nicht.")
    return views


def write_phase(work, phase):
    temp = work / "phase.tmp"
    temp.write_text(phase, encoding="utf-8")
    temp.replace(work / "phase")


def read_phase(work):
    try:
        return (work / "phase").read_text(encoding="utf-8")
    except FileNotFoundError:
        return None


def run(*args):
    subprocess.run(["chart-race", *args], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def split_overall_film(folder, films):
    data = json.loads((folder / "artists.json").read_text(encoding="utf-8"))
    first_year = date.fromisoformat(data["date"]).year
    cuts = data.get("year_cuts", [])
    full = folder / "full.mp4"
    films.mkdir()
    if not cuts:
        os.link(full, films / f"{first_year}.mp4")
        return

    first_frame = 0
    for year, next_frame in enumerate([*cuts, None], start=first_year):
        args = ["ffmpeg", "-v", "error", "-ss", str(first_frame / 30), "-i", full]
        if next_frame is not None:  # Keep the final hold in the last year.
            args.extend(["-t", str((next_frame - first_frame) / 30)])
            first_frame = next_frame
        subprocess.run([*args, "-c:v", "libx264", "-c:a", "aac", films / f"{year}.mp4"], check=True)


class MissingSoundtrack(Exception):
    pass


def build_film(folder, view, command):
    charts = folder / "charts.json"
    media = folder / "media"
    films = folder / "films"
    if view.name in SONG_NAMES:
        run(*command)
        write_phase(folder.parent, "Medien werden geladen …")
        run("spotify-import", charts, "--weeks", "0", "--media", media)
    else:
        run(*command, "--prepare")
        write_phase(folder.parent, "Medien werden geladen …")
        run("artist-photos", folder / "profiles.json", "--out", folder / "portraits")
        run(*command, "--media", media, "--import-previews")
        if not (folder / "film/assets/mix.wav").is_file():
            raise MissingSoundtrack
    write_phase(folder.parent, "Rendering läuft …")
    if view.name in ("artists-bars", "artists-lines"):
        (folder / "film").rename(folder / "full")
        run("render", folder, "--allow-missing")
        if "years" in view.outputs:
            split_overall_film(folder, films)
        return folder / "full.mp4"
    try:
        run("export", charts, "--media", media, "--allow-missing", "--out", films)
    except subprocess.CalledProcessError:
        if (view.name in SONG_NAMES and (films / "Musikeinsaetze.csv").is_file()
                and not (films / "build/master/assets/mix.wav").is_file()):
            raise MissingSoundtrack
        raise
    film, = films.glob("Chart-Race-*.mp4")
    return film


def silent_leaders(data, cue):
    # A silent cue can span several leaders, empty days and the final hold.
    start = round(float(cue["start_s"]) / data["step"])
    end = round(float(cue["end_s"]) / data["step"])
    if "days" in data:
        for day in data["days"][start:end]:
            if day:
                yield data["names"][day[0][0]]
    else:
        for day in data["weeks"][start:end]:
            if day["rows"]:
                yield data["tracks"][day["rows"][0]["k"]]["artist"]


def media_gaps(folder, view):
    songs = view.name in SONG_NAMES
    overall = view.name in ("artists-bars", "artists-lines")
    project = folder / ("full" if overall else "film")
    if songs:
        project = folder / "films/build/master"
    images = {file.stem for file in (project / "assets").iterdir()}
    charts = folder / ("artists.json" if overall else "charts.json")
    data = json.loads(charts.read_text(encoding="utf-8-sig"))
    if songs:
        visible = {row["k"] for day in data["weeks"] for row in day["rows"]}
        for key in visible - images:
            song = data["tracks"][key]
            yield f"Cover fehlt · {song['artist']} – {song['title']}"
    else:
        profiles = json.loads((folder / "profiles.json").read_text(encoding="utf-8"))
        for key in profiles.keys() - images:
            yield f"Porträt fehlt · {profiles[key]['name']}"

    with (project / "cues.csv").open(encoding="utf-8-sig", newline="") as stream:
        for cue in csv.DictReader(stream, delimiter=";"):
            if cue["status"] in ("missing", "short"):
                reason = "fehlt" if cue["status"] == "missing" else "zu kurz"
                yield f"Hörprobe {reason} · {cue['artist']} – {cue['title']}"
            elif not songs and cue["status"] == "silence":
                for artist in silent_leaders(data, cue):
                    yield f"Hörprobe fehlt · {artist}"


def build_charts(source, output, views):
    warnings = {}
    with ZipFile(output, "w", compression=ZIP_DEFLATED) as archive:
        for view in views:
            variant = VARIANTS[view.name]
            folder = source.parent / view.name
            write_phase(source.parent, "Hörverlauf wird ausgewertet …")
            command = (variant.command, source, *variant.flags, *view.options, "--out", folder)
            if view.outputs & {"film", "years"}:
                full = build_film(folder, view, command)
                if gaps := sorted(set(media_gaps(folder, view))):
                    warnings[view.name] = gaps
                if "film" in view.outputs:
                    archive.write(full, f"{view.name}/Gesamtfilm.mp4", compress_type=ZIP_STORED)
                if "years" in view.outputs:
                    for movie in sorted((folder / "films").glob("????.mp4")):
                        archive.write(movie, f"{view.name}/{movie.name}", compress_type=ZIP_STORED)
            else:
                run(*command)
            for option, filename in (("html", variant.html), ("csv", variant.csv)):
                if option in view.outputs:
                    archive.write(folder / filename, f"{view.name}/{filename}")
    (source.parent / WARNINGS).write_text(json.dumps(warnings), encoding="utf-8")


if __name__ == "__main__":
    import sys

    try:
        source = Path(sys.argv[1])
        query = (source.parent / SETTINGS).read_text(encoding="utf-8")
        build_charts(source, Path(sys.argv[2]), parse_views(query))
    except MissingSoundtrack:
        sys.exit(NO_SOUNDTRACK)
    except subprocess.CalledProcessError:
        sys.exit(1)
