import json
import os
import subprocess
from dataclasses import dataclass
from datetime import date, timedelta
from math import ceil
from pathlib import Path
from urllib.parse import parse_qs
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile


SETTINGS = "settings.txt"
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
    start = date.fromisoformat(data["date"])
    last = start + timedelta(days=len(data["days"]) - 1)
    full = folder / "full.mp4"
    films.mkdir()
    if start.year == last.year:
        os.link(full, films / f"{start.year}.mp4")
        return

    first_frame = 0
    for year in range(start.year, last.year + 1):
        # Match chart-race export: assign frames by start time. Keep the final hold.
        args = ["ffmpeg", "-v", "error", "-ss", str(first_frame / 30), "-i", full]
        if year < last.year:
            days = (date(year + 1, 1, 1) - start).days
            next_frame = ceil(days * data["step"] * 30 - 1e-8)
            args.extend(["-t", str((next_frame - first_frame) / 30)])
            first_frame = next_frame
        subprocess.run([*args, "-c:v", "libx264", "-c:a", "aac", films / f"{year}.mp4"], check=True)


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
            raise ValueError("Tonspur fehlt.")
    write_phase(folder.parent, "Rendering läuft …")
    if view.name in ("artists-bars", "artists-lines"):
        (folder / "film").rename(folder / "full")
        run("render", folder, "--allow-missing")
        if "years" in view.outputs:
            split_overall_film(folder, films)
        return folder / "full.mp4"
    run("export", charts, "--media", media, "--allow-missing", "--out", films)
    film, = films.glob("Chart-Race-*.mp4")
    return film


def build_charts(source, output, views):
    with ZipFile(output, "w", compression=ZIP_DEFLATED) as archive:
        for view in views:
            variant = VARIANTS[view.name]
            folder = source.parent / view.name
            write_phase(source.parent, "Hörverlauf wird ausgewertet …")
            command = (variant.command, source, *variant.flags, *view.options, "--out", folder)
            if view.outputs & {"film", "years"}:
                full = build_film(folder, view, command)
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


if __name__ == "__main__":
    import sys

    try:
        source = Path(sys.argv[1])
        query = (source.parent / SETTINGS).read_text(encoding="utf-8")
        build_charts(source, Path(sys.argv[2]), parse_views(query))
    except subprocess.CalledProcessError:
        sys.exit(1)
