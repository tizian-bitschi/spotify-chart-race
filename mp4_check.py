"""Opt-in acceptance test of the actual HyperFrames export."""

import csv
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile

from browser_fixture import wiedergabe


def render(folder):
    events = [
        wiedergabe("2023-12-26", "Artist", 8, track_id="A" * 22),
        wiedergabe("2023-12-26", "BLUE", 2),
        wiedergabe("2023-12-26", "GREEN", 1),
        wiedergabe("2024-01-01", "GREEN", 3),
        wiedergabe("2024-01-06", "Artist", 1, track_id="A" * 22),
    ]
    history = folder / "history.zip"
    with zipfile.ZipFile(history, "w") as archive:
        archive.writestr("Streaming_History_Audio.json", json.dumps(events))
    subprocess.run([
        "ffmpeg", "-v", "error", "-f", "lavfi", "-i",
        "aevalsrc=0.1*sin(2*PI*(220*t+20*t*t)):d=14", folder / ("A" * 22 + ".wav"),
    ], check=True)
    subprocess.run([
        sys.executable, Path(__file__).with_name("artists.py"), history,
        "--out", folder, "--media", folder, "--window", "30", "--seconds-per-day", "1",
    ], check=True)
    charts = folder / "charts.json"
    data = json.loads(charts.read_text("utf8"))
    del data["artist_mode"], data["ranking"]
    charts.write_text(json.dumps(data), "utf8")
    out = folder / "export"
    subprocess.run([
        sys.executable, Path(__file__).with_name("export.py"), charts,
        "--out", out, "--media", folder,
    ], check=True)
    return out


def read_label(frame, crop, digits=False):
    png = subprocess.check_output([
        "ffmpeg", "-v", "error", "-f", "rawvideo", "-s", "1080x1920", "-pix_fmt", "gray",
        "-i", "-", "-vf", f"crop={crop},scale=iw*3:ih*3",
        "-f", "image2pipe", "-vcodec", "png", "-",
    ], input=frame)
    args = ["-c", "tessedit_char_whitelist=0123456789"] if digits else []
    return subprocess.check_output([
        "tesseract", "stdin", "stdout", "--psm", "7", *args,
    ], input=png).decode().strip().upper()


def image(path, seconds):
    return subprocess.check_output([
        "ffmpeg", "-v", "error", "-ss", str(seconds), "-i", path, "-frames:v", "1",
        "-pix_fmt", "gray", "-f", "rawvideo", "-",
    ])


def read_day(frame):
    return read_label(frame, "56:40:692:251", digits=True)


def labels(frame):
    return (
        read_day(frame),
        read_label(frame, "390:100:495:478"),
        read_label(frame, "300:40:262:795"),
        read_label(frame, "300:40:262:889"),
    )


def frequencies(path, centers):
    # The source rises by 40 Hz per second. Count positive zero crossings
    # over 200 ms, including the last and first samples at the year boundary.
    audio = memoryview(subprocess.check_output([
        "ffmpeg", "-v", "error", "-i", path, "-ac", "1", "-ar", "24000", "-f", "s16le", "-",
    ])).cast("h")
    result = []
    for seconds in centers:
        center = round(seconds * 24000)
        block = audio[center - 2400:center + 2400]
        result.append(5 * sum(a <= 0 < b for a, b in zip(block, block[1:])))
    return result


class YearBoundary(unittest.TestCase):
    def test_jahreswechsel(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.check_export(render(Path(tmp)))

    def check_export(self, out):
        full = out / "Chart-Race-2023-2024.mp4"
        december, january = out / "2023.mp4", out / "2024.mp4"
        cut = 6
        for path, duration in [(full, 12), (december, cut), (january, 12 - cut)]:
            streams = json.loads(subprocess.check_output([
                "ffprobe", "-v", "error", "-show_streams", "-of", "json", path,
            ]))["streams"]
            video, audio = (next(s for s in streams if s["codec_type"] == kind)
                            for kind in ("video", "audio"))
            self.assertEqual((video["width"], video["height"]), (1080, 1920))
            self.assertEqual(video["avg_frame_rate"], "30/1")
            self.assertLess(abs(float(video["duration"]) - duration), 0.12)
            self.assertLess(abs(float(audio["duration"]) - duration), 0.15)

        # The full film copies the annual video streams without re-encoding.
        for path, offset, boundary, middle, day, month, crop, ranks in [
            (december, 0, 179 / 30, 5.5, "31", "DEC 2023", "270:60:410:168", ("BLUE", "GREEN")),
            (january, cut, 0, 0.5, "01", "JAN 2024", "270:60:740:168", ("GREEN", "BLUE")),
        ]:
            frame = image(path, boundary)
            self.assertTrue(frame == image(full, offset + boundary), path.name)
            self.assertEqual(read_day(frame), day)
            self.assertEqual(read_label(frame, crop), month)
            # At the boundary the two lower ranks cross. Read at rest.
            frame = image(path, middle)
            self.assertTrue(frame == image(full, offset + middle), path.name)
            self.assertEqual(labels(frame), (day, "ARTIST", *ranks))

        with (out / "Musikeinsaetze.csv").open(encoding="utf-8-sig", newline="") as stream:
            cues = list(csv.DictReader(stream, delimiter=";"))
        self.assertEqual([
            (float(c["start_s"]), float(c["end_s"]), float(c["source_s"])) for c in cues
        ], [(0, 10, 1.25), (10, 12, 1.25)])
        # Sample either side of the cut and either side of the scheduled crossfade.
        centers = [5.9, 6.1, 9.5, 10.5]
        annual = frequencies(december, [t for t in centers if t < cut])
        annual += frequencies(january, [t - cut for t in centers if t >= cut])
        for t, hz, part in zip(centers, frequencies(full, centers), annual):
            cue = next(c for c in cues if float(c["start_s"]) <= t < float(c["end_s"]))
            source = float(cue["source_s"]) + t - float(cue["start_s"])
            self.assertAlmostEqual(hz, 220 + 40 * source, delta=5, msg=f"{t} s")
            self.assertAlmostEqual(part, hz, delta=5, msg=f"{t} s")


if __name__ == "__main__":
    unittest.main()
