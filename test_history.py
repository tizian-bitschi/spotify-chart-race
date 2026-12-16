"""Check which entries in a synthetic history reach the daily song charts."""

import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from browser_fixture import build_charts, wiedergabe


class HistoryTests(unittest.TestCase):
    def setUp(self):
        self.folder = Path(self.enterContext(tempfile.TemporaryDirectory()))

    def daily_songs(self, records):
        build_charts(self.folder, records, "--mode", "data", "--zone", "UTC", script="race.py")
        charts = json.loads((self.folder / "charts.json").read_text(encoding="utf8"))
        return {
            day["date"]: [
                (charts["tracks"][row["k"]]["title"], row["n"], row["ms"])
                for row in day["rows"]
            ]
            for day in charts["weeks"]
        }

    def test_offline_time_counts_up_to_exactly_thirty_days_before_sync(self):
        # 2024-01-01 at 12:00:00 UTC and one second earlier, in both units.
        records = [
            dict(wiedergabe("2024-01-31", "Band", 1, song),
                 offline=True, offline_timestamp=stamp)
            for song, stamp in [
                ("Seconds", 1_704_110_400),
                ("Milliseconds", 1_704_110_400_000),
                ("Earlier seconds", 1_704_110_399),
                ("Earlier milliseconds", 1_704_110_399_000),
            ]
        ]
        days = self.daily_songs(records)
        for date, songs in [
            ("2024-01-01", ["Seconds", "Milliseconds"]),
            ("2024-01-30", ["Seconds", "Milliseconds"]),
            ("2024-01-31", ["Earlier seconds", "Earlier milliseconds"]),
        ]:
            with self.subTest(ranking="minutes", date=date):
                self.assertCountEqual([title for title, _, _ in days.get(date, [])], songs)

    def test_identical_entries_both_count_towards_listening_time(self):
        record = wiedergabe("2024-01-01", "Band", 2, "Echo")
        days = self.daily_songs([record, record])
        self.assertEqual(days, {"2024-01-01": [("Echo", 2, 240_000)]}, "minutes")

    def test_entries_without_title_or_artist_are_excluded(self):
        days = self.daily_songs([
            wiedergabe("2024-01-01", "Band", 1, None),
            wiedergabe("2024-01-01", None, 1, "Solo"),
            wiedergabe("2024-01-01", "Band", 1, "Echo"),
        ])
        self.assertEqual(days, {"2024-01-01": [("Echo", 1, 60_000)]}, "minutes")

    def test_no_qualifying_entries_explains_why_the_command_failed(self):
        records = [
            wiedergabe("2024-01-01", "Band", 1, ""),
            wiedergabe("2024-01-01", "", 1, "Solo"),
        ]
        with self.assertRaises(subprocess.CalledProcessError) as failure:
            build_charts(self.folder, records, "--mode", "data", "--zone", "UTC",
                         script="race.py", stderr=subprocess.PIPE)
        self.assertIn(b"No qualifying tracks", failure.exception.stderr, "minutes")
