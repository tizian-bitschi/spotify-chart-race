import subprocess
from zipfile import ZIP_DEFLATED, ZipFile


def build_charts(source, output):
    folder = source.parent / "songs"
    subprocess.run(
        ["chart-race", "songs", source, "--mode", "data", "--out", folder],
        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    with ZipFile(output, "w", compression=ZIP_DEFLATED) as archive:
        archive.write(folder / "Songs.html", "Songs.html")


if __name__ == "__main__":
    import sys
    from pathlib import Path

    try:
        build_charts(Path(sys.argv[1]), Path(sys.argv[2]))
    except subprocess.CalledProcessError:
        sys.exit(1)
