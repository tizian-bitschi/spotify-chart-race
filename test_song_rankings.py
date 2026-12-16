"""Check song standings generated from synthetic Spotify history."""

import json
from pathlib import Path
import tempfile
import unittest

from browser_fixture import build_charts, wiedergabe


DAY = "2024-01-01"


def song(title, seconds, day=DAY):
    return dict(wiedergabe(day, "Band", 0, title), ms_played=seconds * 1000, skipped=False)


def song_charts(records, ranking, window=30):
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        build_charts(folder, records, "--mode", "data", "--ranking", ranking,
                     "--window", str(window), script="race.py")
        return json.loads((folder / "charts.json").read_text(encoding="utf-8"))


def standings(records, ranking, window=30):
    charts = song_charts(records, ranking, window)
    return {
        day["date"]: [
            (charts["tracks"][row["k"]]["title"], row["n"], row["ms"])
            for row in day["rows"]
        ]
        for day in charts["weeks"]
    }


class SongRankingTests(unittest.TestCase):
    def test_leader_depends_on_ranking(self):
        records = [song("A", 31), song("A", 31), song("B", 90)]
        a, b = ("A", 2, 62000), ("B", 1, 90000)
        for ranking, expected in [("plays", [a, b]), ("minutes", [b, a])]:
            with self.subTest(ranking=ranking, day=DAY):
                self.assertEqual(standings(records, ranking)[DAY], expected)

    def test_top_ten_in_order(self):
        records = [song(str(minutes), minutes * 60) for minutes in range(1, 12)]
        for ranking in ("minutes", "plays"):
            with self.subTest(ranking=ranking, day=DAY):
                rows = standings(records, ranking)[DAY]
                self.assertEqual([title for title, _, _ in rows],
                                 ["11", "10", "9", "8", "7", "6", "5", "4", "3", "2"])

    def test_more_plays_break_equal_listening_time(self):
        records = [song("B", 90), song("A", 40), song("A", 50)]
        with self.subTest(ranking="minutes", day=DAY):
            self.assertEqual(standings(records, "minutes")[DAY],
                             [("A", 2, 90000), ("B", 1, 90000)])

    def test_smaller_song_key_breaks_full_tie_in_either_input_order(self):
        for ranking in ("plays", "minutes"):
            for order in ("AB", "BA"):
                with self.subTest(ranking=ranking, day=DAY, order=order):
                    charts = song_charts([song(title, 60) for title in order], ranking)
                    rows = charts["weeks"][0]["rows"]
                    self.assertEqual([(row["k"], charts["tracks"][row["k"]]["title"])
                                      for row in rows],
                                     [("42b5fa490b4e7e37", "B"), ("c53b3492e0291ecd", "A")])

    def test_longer_listening_time_wins_when_both_display_as_one_minute(self):
        records = [song("B", 60), song("A", 61)]
        with self.subTest(ranking="minutes", day=DAY):
            self.assertEqual(standings(records, "minutes")[DAY],
                             [("A", 1, 61000), ("B", 1, 60000)])

    def test_next_songs_move_up_when_leader_expires_during_break(self):
        records = [song("A", 660)]
        records.extend(song(title, minutes * 60, "2024-01-02")
                       for minutes, title in enumerate("KJIHGFEDCB", start=1))
        records.append(song("Later", 60, "2024-02-01"))
        for window, before, after in [(7, "2024-01-07", "2024-01-08"),
                                      (30, "2024-01-30", "2024-01-31")]:
            for ranking in ("minutes", "plays"):
                days = standings(records, ranking, window)
                for day, expected in [(before, "ABCDEFGHIJ"), (after, "BCDEFGHIJK")]:
                    with self.subTest(ranking=ranking, window=window, day=day):
                        self.assertEqual([title for title, _, _ in days[day]], list(expected))
