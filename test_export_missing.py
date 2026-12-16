import csv
from pathlib import Path
import subprocess
import tempfile
import unittest
import wave

from browser_fixture import build_charts, wiedergabe
from export_fixture import run_export


class ExportWithGaps(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        build_charts(self.root, [
            wiedergabe("2024-01-01", "Artist", 1, "First", "A" * 22),
            wiedergabe("2024-01-02", "Artist", 2, "Second", "B" * 22),
        ], "--mode", "data", script="race.py")

    def record(self, letter, seconds):
        subprocess.run([
            "ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"sine=duration={seconds}",
            self.root / f"{letter * 22}.wav",
        ], check=True)

    def check_cues(self, out, first, second):
        with (out / "Musikeinsaetze.csv").open(encoding="utf-8-sig", newline="") as stream:
            cues = csv.DictReader(stream, delimiter=";")
            self.assertEqual(
                [(c["title"], float(c["start_s"]), float(c["end_s"]), c["status"])
                 for c in cues],
                [("First", 0, 2, first), ("Second", 2, 4, second)],
            )

    def check_gap(self, status):
        self.record("A", 3)
        with self.subTest(ranking="minutes", cue="Second 2-4 s", allow_missing=False):
            out = self.root / "blocked"
            with self.assertRaisesRegex(SystemExit, r"Fehlende oder kurze Aufnahmen.*Musikeinsaetze\.csv"):
                run_export(self.root, out, "--step", "14", forbid_render=True)
            self.check_cues(out, "ready", status)

        with self.subTest(ranking="minutes", cue="Second 2-4 s", allow_missing=True):
            out = self.root / "allowed"
            run_export(self.root, out, "--step", "14", "--allow-missing")
            self.check_cues(out, "ready", status)
            self.check_mix(out, status)

    def check_mix(self, out, status):
        with wave.open(str(out / "build/master/assets/mix.wav")) as audio:
            rate = audio.getframerate()
            self.assertEqual(audio.getnframes(), 4 * rate, "Full mix 0-4 s")
            audio.setpos(rate // 2)
            peak = max(map(abs, memoryview(audio.readframes(rate)).cast("h")))
            self.assertGreater(peak, 1000, "First at 0.5-1.5 s (16-bit PCM)")
            # A short recording covers only the first half second of Second.
            start = 2.5 if status == "short" else 2
            audio.setpos(round(start * rate))
            rest = audio.readframes(2 * rate)
            self.assertEqual(max(rest), 0, f"Second at {start}-4 s")

    def test_missing_recording(self):
        self.check_gap("missing")

    def test_short_recording(self):
        self.record("B", 0.5)
        self.check_gap("short")

    def test_allow_missing_still_requires_audio(self):
        with self.subTest(ranking="minutes", cue="First 0-2 s, Second 2-4 s", allow_missing=True):
            out = self.root / "no-audio"
            with self.assertRaisesRegex(RuntimeError, "Tonspur fehlt"):
                run_export(self.root, out, "--step", "14", "--allow-missing", forbid_render=True)
            self.check_cues(out, "missing", "missing")
