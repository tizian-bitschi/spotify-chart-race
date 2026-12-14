"""Import only user-selected, permitted HTTPS downloads. No search or account access."""

import argparse
import csv
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
from urllib.parse import urlsplit

p = argparse.ArgumentParser()
p.add_argument("csv", type=Path)
p.add_argument(
    "--download",
    action="store_true",
    help="Actually retrieve approved URLs. Default is dry run.",
)
p.add_argument("--media", type=Path, default=Path(__file__).resolve().parent / "media")
a = p.parse_args()
with a.csv.open(encoding="utf-8-sig", newline="") as f:
    rows = list(csv.DictReader(f, delimiter=";"))
for row in rows:
    url = row.get("url", "").strip()
    if not url:
        continue
    k = row["key"].strip()
    if (
        not re.fullmatch("[a-f0-9]{16}", k)
        or urlsplit(url).scheme != "https"
        or not urlsplit(url).hostname
    ):
        raise SystemExit("Invalid key or HTTPS URL")
    print(k, urlsplit(url).hostname)
    if not a.download:
        continue
    if not shutil.which("yt-dlp"):
        raise SystemExit("Install yt-dlp first")
    a.media.mkdir(exist_ok=True, parents=True)
    dst = a.media / (k + ".flac")
    if dst.exists():
        continue
    with tempfile.TemporaryDirectory(dir=a.media) as tmp:
        subprocess.run(
            [
                "yt-dlp",
                "--ignore-config",
                "--no-playlist",
                "--max-downloads",
                "1",
                "-f",
                "bestaudio/best",
                "--no-progress",
                "-o",
                str(Path(tmp) / "source.%(ext)s"),
                "--",
                url,
            ],
            check=False,
        )
        files = [
            x
            for x in Path(tmp).glob("source.*")
            if x.suffix not in (".part", ".ytdl", ".tmp")
        ]
        if len(files) != 1:
            raise SystemExit("No unambiguous source for " + k)
        audio = Path(tmp) / "converted.flac"
        subprocess.run(
            [
                "ffmpeg",
                "-v",
                "error",
                "-nostdin",
                "-protocol_whitelist",
                "file,pipe",
                "-i",
                str(files[0]),
                "-map",
                "0:a:0",
                "-c:a",
                "flac",
                str(audio),
            ],
            check=True,
        )
        audio.rename(dst)
