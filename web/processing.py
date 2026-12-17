import subprocess
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import parse_qs
from zipfile import ZIP_DEFLATED, ZipFile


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


@dataclass(frozen=True)
class View:
    name: str
    options: tuple[str, ...] = ()


def parse_view(name, params):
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

    if VARIANTS[name].command == "songs":
        ranking = setting("ranking", "minutes")
        if ranking not in ("minutes", "plays"):
            raise ValueError("Ungültige Wertung.")
        options.append("--ranking=" + ranking)
        cap = setting("cap")
        if cap:
            if ranking != "minutes" or not cap.isdecimal() or len(cap) > 10 or not 1 <= int(cap) <= 4294967295:
                raise ValueError("Nur die Zeitwertung erlaubt eine positive ganze Minutengrenze.")
            options.append("--cap-minutes=" + str(int(cap)))
    return View(name, tuple(options))


def parse_views(query):
    params = parse_qs(query, keep_blank_values=True)
    names = params.pop("view", [])
    if not names:
        raise ValueError("Wähle mindestens eine Ansicht.")
    if len(names) != len(set(names)) or not set(names) <= VARIANTS.keys():
        raise ValueError("Ungültige Auswahl.")
    views = [parse_view(name, params) for name in names]
    if params:
        raise ValueError("Diese Ansicht unterstützt die gewählten Einstellungen nicht.")
    return views


def build_charts(source, output, views):
    with ZipFile(output, "w", compression=ZIP_DEFLATED) as archive:
        for view in views:
            variant = VARIANTS[view.name]
            folder = source.parent / view.name
            subprocess.run(
                ["chart-race", variant.command, source, *variant.flags, *view.options, "--out", folder],
                check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            )
            for filename in (variant.html, variant.csv):
                archive.write(folder / filename, f"{view.name}/{filename}")


if __name__ == "__main__":
    import sys

    try:
        source = Path(sys.argv[1])
        query = (source.parent / SETTINGS).read_text(encoding="utf-8")
        build_charts(source, Path(sys.argv[2]), parse_views(query))
    except subprocess.CalledProcessError:
        sys.exit(1)
