import array
import base64
import datetime as dt
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import wave

import artist_photos
import artists
from export_fixture import run_export
import race
import spotify_import


class MediaSelection(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.key = "a" * 16
        self.days = [dict(date="2024-01-01", rows=[dict(k=self.key)])]
        self.meta = {self.key: dict(title="Song", artist="A", album="Album", ids=[])}

    def test_startpunkt_und_tonspur_nutzen_dieselbe_m4a(self):
        for ext, hz, delay in [("wav", 880, 0), ("m4a", 440, 2)]:
            subprocess.run(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    f"sine=frequency={hz}:duration=1",
                    "-af",
                    f"adelay={delay * 1000},apad=whole_dur=4",
                    self.folder / f"{self.key}.{ext}",
                ],
                check=True,
            )
        charts = self.folder / "charts.json"
        charts.write_text(json.dumps(dict(weeks=self.days, tracks=self.meta)))
        offsets = self.folder / "offsets.json"
        with patch.object(
            sys,
            "argv",
            [
                "spotify_import.py",
                str(charts),
                "--media",
                str(self.folder),
                "--step",
                "1",
            ],
        ):
            spotify_import.main()
            starts = json.loads(offsets.read_text())
            self.assertEqual(starts[self.key], 2)
            (self.folder / "assets").mkdir()
            race.mix_audio(self.days, self.meta, self.folder, self.folder, 1, starts)
            with wave.open(str(self.folder / "assets/mix.wav")) as audio:
                audio.setpos(audio.getframerate() // 4)
                samples = array.array("h", audio.readframes(audio.getframerate() // 2))[
                    ::2
                ]
            cycles = sum(a <= 0 < b for a, b in zip(samples, samples[1:]))
            self.assertAlmostEqual(cycles, 220, delta=2)
            offsets.write_text(json.dumps({self.key: 1.75}))
            spotify_import.main()
            self.assertEqual(json.loads(offsets.read_text())[self.key], 1.75)

    def test_png_in_ansicht_film_und_jahresprojekt(self):
        portraits = self.folder / "portraits"
        portraits.mkdir()
        key = artists.artist_key("A")
        for ext in ["png", "webp"]:
            subprocess.run(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=red:s=16x16",
                    "-frames:v",
                    "1",
                    portraits / f"{key}.{ext}",
                ],
                check=True,
            )
        self.meta[self.key]["ids"] = ["invalid", "X" * 22]
        (portraits / ("X" * 22 + ".jpg")).write_bytes(b"fallback")
        subprocess.run(
            [
                "ffmpeg",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=4",
                self.folder / f"{self.key}.wav",
            ],
            check=True,
        )
        other = "b" * 16
        self.meta[other] = dict(title="Song B", artist="B", ids=[])
        history = {dt.date(2024, 1, 1): {self.key: (1, 60000), other: (1, 30000)}}
        charts = self.folder / "charts"
        previous = portraits / f"{key}.jpg"
        removed = portraits / (artists.artist_key("B") + ".jpg")
        removed.write_bytes(b"removed portrait")
        previous.write_bytes(b"old portrait")
        artists.build_window(history, self.meta, charts, self.folder, 1, portraits)
        previous.unlink()
        removed.unlink()
        artists.build_window(history, self.meta, charts, self.folder, 1, portraits)
        viewer = (charts / "30-Day-Artists.html").read_text("utf8")
        film = charts / "film/assets"
        expected = (portraits / f"{key}.png").read_bytes()
        self.assertEqual((film / f"{key}.png").read_bytes(), expected)
        self.assertTrue(
            "data:image/png;base64," + base64.b64encode(expected).decode() in viewer
        )
        (film / f"{key}.webp").write_bytes((portraits / f"{key}.webp").read_bytes())
        out = self.folder / "export"
        run_export(charts, out)
        self.assertFalse((out / "build/2024/assets" / removed.name).exists())
        self.assertEqual((film / removed.name).read_bytes(), b"removed portrait")
        self.assertEqual(
            (out / "build/2024/assets" / f"{key}.png").read_bytes(), expected
        )

    def test_jpeg_verhindert_fotoabruf(self):
        manifest = self.folder / "profiles.json"
        profiles = {}
        for ext, key in [("jpg", self.key), ("jpeg", "b" * 16)]:
            profiles[key] = dict(name="A", ids=["A" * 22])
            (self.folder / f"{key}.{ext}").write_bytes(b"jpeg")
        manifest.write_text(json.dumps(profiles))
        with (
            patch.object(
                sys,
                "argv",
                ["artist_photos.py", str(manifest), "--out", str(self.folder)],
            ),
            patch("spotify_cover.urlopen") as request,
        ):
            request.return_value.__enter__.return_value.read.return_value = b""
            artist_photos.main()
            request.assert_not_called()

    def test_portraet_unter_spaeterer_track_id_verhindert_fotoabruf(self):
        portraits = self.folder / "portraits"
        portraits.mkdir()
        self.meta[self.key]["ids"] = ["invalid", "A" * 22, "B" * 22, "C" * 22, "X" * 22]
        (portraits / "invalid.jpg").write_bytes(b"invalid")
        (portraits / ("X" * 22 + ".png")).write_bytes(b"fallback")
        charts = self.folder / "charts"
        history = {dt.date(2024, 1, 1): {self.key: (1, 60000)}}
        artists.build_window(history, self.meta, charts, self.folder, 1, portraits)
        image = charts / "film/assets" / (artists.artist_key("A") + ".png")
        self.assertEqual(image.read_bytes(), b"fallback")
        with (
            patch.object(sys, "argv", [
                "artist_photos.py", str(charts / "profiles.json"), "--out", str(portraits)
            ]),
            patch("spotify_cover.urlopen") as request,
        ):
            request.return_value.__enter__.return_value.read.return_value = b""
            artist_photos.main()
            request.assert_not_called()
