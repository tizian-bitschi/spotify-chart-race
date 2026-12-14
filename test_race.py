import datetime
import json
import tempfile
import unittest
import zipfile
from pathlib import Path

from race import read_zip, spans


def event(date, title, ms=30000):
    return dict(
        ts=date + "T12:00:00Z",
        master_metadata_track_name=title,
        master_metadata_album_artist_name="Example",
        ms_played=ms,
    )


class ChartTests(unittest.TestCase):
    def load(self, events, window=30):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "history.zip"
            with zipfile.ZipFile(src, "w") as archive:
                archive.writestr("Streaming_History_Audio_0.json", json.dumps(events))
            return read_zip(src, datetime.timezone.utc, window)

    def test_calendar_boundary_and_tie(self):
        days, tracks = self.load(
            [
                event("2023-12-31", "A"),
                event("2024-01-01", "B", 35000),
                event("2024-01-01", "C", 29999),
            ]
        )
        self.assertEqual(len(tracks), 2)
        self.assertEqual(
            [tracks[row["k"]]["title"] for row in days[1]["rows"]], ["B", "A"]
        )

    def test_gaps_and_window_edges(self):
        for window in (7, 30):
            days, _ = self.load(
                [event("2024-01-01", "A"), event("2024-02-01", "B")], window
            )
            self.assertEqual(
                [(i, j, bool(k)) for i, j, k in spans(days)],
                [(0, window, True), (window, 31, False), (31, 32, True)],
            )

    def test_continuous_winner(self):
        days, _ = self.load([event("2024-02-28", "A"), event("2024-03-01", "A")])
        self.assertEqual(len(list(spans(days))), 1)
        self.assertEqual(days[-1]["rows"][0]["n"], 2)
