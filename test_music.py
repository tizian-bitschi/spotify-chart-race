import csv
import tempfile
import unittest
import wave
from pathlib import Path

from browser_fixture import build_charts, wiedergabe
from music_fixture import pitch_at, rising_tone


class MusicCueTests(unittest.TestCase):
    def export(self, script, project, seconds, track_id, *options):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        events = [
            wiedergabe(f"2024-01-{day:02d}", "Artist", 1, track_id=track_id or "invalid")
            for day in range(1, 13)
        ]
        key = "1d3a891bbf5cf055"
        rising_tone(root / f"{key}.wav", 220, seconds)
        build_charts(root, events, *options, script=script)
        film = root / project
        with (film / "cues.csv").open(encoding="utf-8-sig", newline="") as stream:
            cues = list(csv.DictReader(stream, delimiter=";"))
        with wave.open(str(film / "assets" / "mix.wav")) as audio:
            self.assertEqual(
                audio.getnframes(), int(float(cues[-1]["end_s"]) * audio.getframerate())
            )
            while block := audio.readframes(audio.getframerate() // 10):
                self.assertTrue(any(block), "Silent interval in mix")
            for cue in cues:
                second = float(cue["start_s"]) + 1
                expected = 220 + 40 * (float(cue["source_s"]) + 1)
                self.assertAlmostEqual(pitch_at(audio, second), expected, delta=2, msg=f"{project} at {second}s")
        for cue in cues:
            self.assertEqual(cue["key"], key)
            self.assertEqual(cue["spotify_ids"], track_id)
            self.assertEqual(cue["status"], "ready")
        return [
            (float(c["start_s"]), float(c["end_s"]), float(c["source_s"])) for c in cues
        ]

    def test_artist_top_10_repeats_song(self):
        for track_id in ("A" * 22, ""):
            with self.subTest(track_id=track_id):
                cues = self.export(
                    "artists.py",
                    "film",
                    14,
                    track_id,
                    "--seconds-per-day",
                    "1",
                    "--window",
                    "30",
                )
                self.assertEqual(cues, [(0, 10, 1.25), (10, 12, 1.25)])

    def test_all_time_artists_repeat_short_recording_through_final_hold(self):
        for track_id in ("A" * 22, ""):
            with self.subTest(track_id=track_id):
                cues = self.export(
                    "artists.py", "film", 8, track_id, "--seconds-per-day", "1"
                )
                self.assertEqual(cues, [(0, 6, 1), (6, 11, 1.5), (11, 16, 1.5)])

    def test_song_top_10_keeps_one_cue_for_uninterrupted_lead(self):
        cues = self.export("race.py", "full", 14, "", "--mode", "full", "--step", "7")
        self.assertEqual(cues, [(0, 12, 0)])
