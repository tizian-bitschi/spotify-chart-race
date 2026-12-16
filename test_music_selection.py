import csv
import json
import subprocess
import tempfile
import unittest
import wave
from pathlib import Path

from browser_fixture import build_charts, wiedergabe


class MusicSelectionTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def recording(self, track_id, hz):
        # The pitch rises by 40 Hz per second to distinguish source positions.
        subprocess.run([
            "ffmpeg", "-v", "error", "-f", "lavfi", "-i",
            f"aevalsrc=0.1*sin(2*PI*({hz}*t+20*t*t)):d=20",
            self.root / f"{track_id}.wav",
        ], check=True)

    def assert_cues(self, project, expected):
        path = self.root / project / "cues.csv"
        with path.open(encoding="utf-8-sig", newline="") as stream:
            actual = [
                (float(c["start_s"]), float(c["end_s"]), c["title"],
                 float(c["source_s"]), c["status"])
                for c in csv.DictReader(stream, delimiter=";")
            ]
        self.assertEqual(actual, expected, project)

    def assert_pitch(self, project, second, hz):
        with wave.open(str(self.root / project / "assets" / "mix.wav")) as audio:
            rate = audio.getframerate()
            audio.setpos(round((second - 0.5) * rate))
            channel = memoryview(audio.readframes(rate)).cast("h")[::audio.getnchannels()]
            self.assertEqual(len(channel), rate)
            cycles = sum(a <= 0 < b for a, b in zip(channel, channel[1:]))
            self.assertAlmostEqual(cycles, hz, delta=2, msg=f"{project} at {second}s")

    def test_artist_top_10_selects_again_at_next_cue(self):
        self.recording("A" * 22, 220)
        self.recording("B" * 22, 660)
        build_charts(self.root, [
            wiedergabe("2024-01-01", "Artist", 3, "First", "A" * 22),
            wiedergabe("2024-01-01", "Artist", 1, "Second", "B" * 22),
            wiedergabe("2024-01-06", "Artist", 4, "Second", "B" * 22),
            wiedergabe("2024-01-12", "Artist", 1, "First", "A" * 22),
        ], "--seconds-per-day", "1", "--window", "30")
        self.assert_cues("film", [
            (0, 10, "First", 1.25, "ready"),
            (10, 12, "Second", 1.25, "ready"),
        ])
        self.assert_pitch("film", 9, 630)
        self.assert_pitch("film", 11, 750)

    def test_artist_top_10_uses_next_longest_available_song(self):
        self.recording("B" * 22, 440)
        self.recording("C" * 22, 660)
        build_charts(self.root, [
            wiedergabe("2024-01-01", "Artist", 1, "Shortest", "C" * 22),
            wiedergabe("2024-01-01", "Artist", 5, "Missing", "A" * 22),
            wiedergabe("2024-01-01", "Artist", 3, "Fallback", "B" * 22),
            wiedergabe("2024-01-03", "Artist", 1, "Missing", "A" * 22),
        ], "--seconds-per-day", "1", "--window", "30")
        self.assert_cues("film", [(0, 3, "Fallback", 1.25, "ready")])
        self.assert_pitch("film", 1, 530)

    def test_song_top_10_restarts_at_selected_offset_after_empty_window(self):
        key = "1d3a891bbf5cf055"  # Artist / Song
        self.recording(key, 220)
        (self.root / "offsets.json").write_text(json.dumps({key: 2}), encoding="utf8")
        build_charts(self.root, [
            wiedergabe("2024-01-01", "Artist", 1),
            wiedergabe("2024-01-11", "Artist", 1),
            wiedergabe("2024-01-13", "Artist", 1),
        ], "--mode", "full", "--window", "7", "--step", "7", script="race.py")
        days = json.loads((self.root / "charts.json").read_text("utf8"))["weeks"]
        self.assertEqual([d["date"] for d in days if not d["rows"]],
                         ["2024-01-08", "2024-01-09", "2024-01-10"])
        self.assert_cues("full", [
            (0, 7, "Song", 2, "ready"),
            (7, 10, "", 0, "silence"),
            (10, 13, "Song", 2, "ready"),
        ])
        self.assert_pitch("full", 1, 340)
        with wave.open(str(self.root / "full/assets/mix.wav")) as audio:
            rate = audio.getframerate()
            audio.setpos(8 * rate)
            gap = audio.readframes(rate)
            self.assertEqual(len(gap), rate * audio.getnchannels() * audio.getsampwidth())
            self.assertFalse(any(gap), "Song Top 10 expected silence at 8-9s")
        self.assert_pitch("full", 11, 340)
