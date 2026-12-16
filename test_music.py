import csv
import json
import subprocess
import sys
import tempfile
import unittest
import wave
import zipfile
from pathlib import Path


class MusicCueTests(unittest.TestCase):
    def export(self, script, project, seconds, track_id, *options):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        events = [
            dict(
                ts=f"2024-01-{day:02d}T12:00:00Z",
                master_metadata_album_artist_name="Artist",
                master_metadata_track_name="Song",
                spotify_track_uri="spotify:track:" + (track_id or "invalid"),
                ms_played=60000,
            )
            for day in range(1, 13)
        ]
        history = root / "history.zip"
        with zipfile.ZipFile(history, "w") as archive:
            archive.writestr("Streaming_History_Audio.json", json.dumps(events))
        key = "1d3a891bbf5cf055"
        subprocess.run(
            [
                "ffmpeg",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                f"aevalsrc=0.1*sin(2*PI*(220*t+20*t*t)):d={seconds}",
                root / f"{key}.wav",
            ],
            check=True,
        )
        subprocess.run(
            [
                sys.executable,
                Path(__file__).with_name(script),
                history,
                "--out",
                root,
                "--media",
                root,
                *options,
            ],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        film = root / project
        with (film / "cues.csv").open(encoding="utf-8-sig", newline="") as stream:
            cues = list(csv.DictReader(stream, delimiter=";"))
        with wave.open(str(film / "assets" / "mix.wav")) as audio:
            self.assertEqual(
                audio.getnframes(), int(float(cues[-1]["end_s"]) * audio.getframerate())
            )
            while block := audio.readframes(audio.getframerate() // 10):
                self.assertTrue(any(block), "Silent interval in mix")
            # The tone rises by 40 Hz per second. Measure each excerpt away from fades.
            rate = audio.getframerate()
            for cue in cues:
                audio.setpos(round((float(cue["start_s"]) + 0.5) * rate))
                channel = memoryview(audio.readframes(rate)).cast("h")[
                    :: audio.getnchannels()
                ]
                cycles = sum(a <= 0 < b for a, b in zip(channel, channel[1:]))
                expected = 220 + 40 * (float(cue["source_s"]) + 1)
                self.assertAlmostEqual(cycles, expected, delta=2)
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
