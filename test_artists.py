import datetime as dt
import unittest

from artists import cumulative, minute_series, rolling, safe
from export import export_ranking


class ArtistTests(unittest.TestCase):
    def test_line_retains_history_before_entry_and_across_gaps(self):
        start = dt.date(2020, 2, 28)
        history = {
            start + dt.timedelta(days=3): {"x": (1, 90000)},
            start: {"x": (1, 40000), "y": (2, 80000)},
            start + dt.timedelta(days=1): {"z": (1, 31000)},
        }
        meta = {"x": {"artist": "A"}, "y": {"artist": "A"}, "z": {"artist": "B"}}
        self.assertEqual(
            minute_series(history, meta, ["B", "A"]),
            [[[1, 31000]], [[0, 120000], [3, 210000]]],
        )

    def test_artist_years_use_minutes_without_a_ranking_field(self):
        self.assertEqual(
            export_ranking({"tracks": {"a": {"isArtist": True}}}), "minutes"
        )
        self.assertEqual(export_ranking({"artist_mode": True, "tracks": {}}), "minutes")
        self.assertEqual(export_ranking({"tracks": {}}), "plays")
        self.assertEqual(
            export_ranking({"tracks": {}, "ranking": "minutes"}), "minutes"
        )

    def test_sums_all_songs_without_expiring_history(self):
        meta = {"x": {"artist": "A"}, "y": {"artist": "A"}, "z": {"artist": "B"}}
        days = {
            dt.date(2023, 12, 1): {"x": (1, 60000), "z": (2, 110000)},
            dt.date(2024, 1, 1): {"y": (1, 60000)},
        }
        rows, results, _, _ = cumulative(days, meta)
        self.assertEqual(len(rows), 32)
        self.assertEqual(rows[30][0], ("B", 110000))
        self.assertEqual(rows[31][0], ("A", 120000))
        self.assertEqual(results[0], ["A", 120000, 2, 2])

    def test_reentry_counts_prior_minutes_outside_top_30(self):
        day = dt.date(2024, 1, 1)
        meta = {i: {"artist": str(i)} for i in range(31)}
        rows, _, _, _ = cumulative(
            {
                day: {i: (1, 60000 + i) for i in meta},
                day + dt.timedelta(days=1): {0: (1, 32000)},
            },
            meta,
        )
        self.assertEqual(len(rows[0]), 30)
        self.assertNotIn("0", dict(rows[0]))
        self.assertEqual(rows[1][0], ("0", 92000))
        lines = minute_series(
            {
                day: {i: (1, 60000 + i) for i in meta},
                day + dt.timedelta(days=1): {0: (1, 32000)},
            },
            meta,
            [str(i) for i in range(31)],
        )
        self.assertEqual(lines[0], [[0, 60000], [1, 92000]])

    def test_ties_and_safe_embedding(self):
        day = dt.date(2024, 1, 1)
        rows, *_ = cumulative(
            {day: {"a": (1, 80000), "b": (2, 80000)}},
            {"a": {"artist": "A"}, "b": {"artist": "B"}},
        )
        self.assertEqual(rows[0][0][0], "B")
        self.assertNotIn("<", safe(["</script>"]))

    def test_expiry_and_gaps(self):
        day = dt.date(2020, 12, 15)
        history = {
            day: {"a": (2, 120000)},
            day + dt.timedelta(days=29): {"b": (1, 65000)},
            day + dt.timedelta(days=61): {"a": (1, 90000)},
        }
        rows, table, choices, changes = rolling(
            history, {"a": {"artist": "A"}, "b": {"artist": "B"}}
        )
        self.assertEqual(rows[29], [("A", 120000), ("B", 65000)])
        self.assertEqual(rows[30], [("B", 65000)])
        self.assertEqual(choices[30], ["b"])
        self.assertEqual(rows[59], [])
        self.assertEqual(changes[30][0][1:4], [0, 0, 0])
        self.assertEqual(table, [["A", 90000, 1, 1]])

    def test_rolling_counts_every_track_and_promotes_lower_ranks(self):
        day = dt.date(2024, 1, 1)
        meta = {k: {"artist": str(k)} for k in range(31)}
        meta[31] = {"artist": "30"}
        history = {
            day: {k: (1, 200000) for k in range(30)},
            day + dt.timedelta(days=1): {30: (1, 60000), 31: (1, 70000)},
            day + dt.timedelta(days=30): {30: (1, 40000)},
        }
        rows, table, choices, _ = rolling(history, meta)
        self.assertEqual(len(rows[0]), 10)
        self.assertNotIn("30", dict(rows[29]))
        self.assertEqual(rows[30], [("30", 170000)])
        self.assertEqual(table, [["30", 170000, 3, 2]])
        self.assertEqual(choices[30], [30, 31])
