import datetime as dt
import unittest

from artists import cumulative, safe


class ArtistTests(unittest.TestCase):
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

    def test_ties_and_safe_embedding(self):
        day = dt.date(2024, 1, 1)
        rows, *_ = cumulative(
            {day: {"a": (1, 80000), "b": (2, 80000)}},
            {"a": {"artist": "A"}, "b": {"artist": "B"}},
        )
        self.assertEqual(rows[0][0][0], "B")
        self.assertNotIn("<", safe(["</script>"]))
