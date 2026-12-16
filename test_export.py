import datetime as dt
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

import artists
from export_fixture import run_export


def project_data(project):
    html = (project / "compositions/race.html").read_text("utf8")
    decoder = json.JSONDecoder()
    for i, char in enumerate(html):
        if char != "{":
            continue
        try:
            data, _ = decoder.raw_decode(html, i)
        except json.JSONDecodeError:
            continue
        if "weeks" in data and "tracks" in data:
            return data
    raise AssertionError("Tagesstände fehlen im Filmprojekt")


class AnnualExport(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.charts = self.folder / "charts.json"

    def recording(self):
        song = "a" * 16
        subprocess.run([
            "ffmpeg", "-v", "error", "-f", "lavfi", "-i", "sine=duration=4",
            self.folder / f"{song}.wav",
        ], check=True)
        return song

    def test_jahreswechsel_am_ersten_frame_im_januar(self):
        song = self.recording()
        days = [dt.date(2023, 12, 28) + dt.timedelta(days=i) for i in range(8)]
        self.charts.write_text(json.dumps(dict(
            days_per_sample=1, window_days=7,
            tracks={song: dict(title="Song", artist="A", ids=[])},
            weeks=[dict(date=d.isoformat(), year=d.year,
                        rows=[dict(k=song, n=1, ms=120000)]) for d in days],
        )))
        out = self.folder / "export"
        run_export(self.folder, out, 1.7)
        january = project_data(out / "build/2024")
        # Four days at 3/7 s end between frames 51 and 52.
        self.assertAlmostEqual(january["offset_seconds"], 52 / 30)

    def test_artist_modus_bleibt_im_leeren_jahresprojekt_erhalten(self):
        song = self.recording()
        artists.build_window(
            {dt.date(2023, 11, 30): {song: (1, 120000)}, dt.date(2024, 2, 1): {}},
            {song: dict(title="Song", artist="A", ids=[])},
            self.folder, self.folder, 1 / 30, self.folder,
        )
        out = self.folder / "export"
        run_export(self.folder, out, 32 / 30)
        january = project_data(out / "build/2024")
        self.assertEqual(january["tracks"], {})
        self.assertTrue(january["artist_mode"])

    def test_artist_jahresfilm_mit_und_ohne_modusangabe(self):
        song = self.recording()
        artist = artists.artist_key("A")
        portraits = self.folder / "portraits"
        portraits.mkdir()
        (portraits / f"{artist}.png").write_bytes(b"Portrait A")
        artists.build_window(
            {dt.date(2024, 1, 1): {song: (1, 120000)}},
            {song: dict(title="Song", artist="A", ids=[])},
            self.folder,
            self.folder,
            1,
            portraits,
        )
        charts = json.loads(self.charts.read_text("utf8"))
        audio = []
        for version in ("aktuell", "alt"):
            if version == "alt":
                del charts["artist_mode"], charts["ranking"]
                self.charts.write_text(json.dumps(charts))
            out = self.folder / version
            run_export(self.folder, out, 1)
            project = out / "build/2024"
            data = project_data(project)
            self.assertTrue(data["artist_mode"])
            self.assertEqual(data["ranking"], "minutes")
            self.assertEqual(data["step"], 1)
            self.assertEqual(data["weeks"][0]["rows"][0]["ms"], 120000)
            self.assertEqual(
                (project / data["tracks"][artist]["cover"]).read_bytes(), b"Portrait A"
            )
            audio.append(
                subprocess.check_output(
                    [
                        "ffmpeg",
                        "-v",
                        "error",
                        "-i",
                        out / "2024.mp4",
                        "-map",
                        "0:a",
                        "-c",
                        "copy",
                        "-f",
                        "adts",
                        "-",
                    ]
                )
            )
        self.assertTrue(audio[0])
        self.assertEqual(audio[0], audio[1])

    def test_alte_songdaten_anzahlwertung_stummes_projekt_kein_mp4(self):
        song = "a" * 16
        self.charts.write_text(
            json.dumps(
                dict(
                    days_per_sample=1,
                    window_days=7,
                    tracks={song: dict(title="Song", artist="A", ids=[])},
                    weeks=[
                        dict(
                            date="2024-01-01",
                            year=2024,
                            rows=[dict(k=song, n=1, ms=120000)],
                        )
                    ],
                )
            )
        )
        out = self.folder / "export"
        with self.assertRaisesRegex(RuntimeError, "Tonspur fehlt"):
            run_export(self.folder, out, 1)
        master = out / "build/master"
        self.assertEqual(project_data(master)["ranking"], "plays")
        self.assertNotIn("<audio", (master / "index.html").read_text("utf8"))
        self.assertFalse((master / "assets/mix.wav").exists())
        self.assertFalse(list(out.glob("*.mp4")))
