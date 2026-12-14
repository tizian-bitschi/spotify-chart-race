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
    def load(self, events, window=30, **options):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "history.zip"
            with zipfile.ZipFile(src, "w") as archive:
                archive.writestr("Streaming_History_Audio_0.json", json.dumps(events))
            zone = options.pop("zone", datetime.timezone.utc)
            return read_zip(src, zone, window, **options)

    def test_skip_flags_are_independent(self):
        days, tracks = self.load(
            [
                dict(event("2024-01-03", "A"), skipped=True, reason_end="trackdone"),
                dict(event("2024-01-03", "B"), skipped=False, reason_end="fwdbtn"),
                dict(event("2024-01-03", "C"), reason_end="fwdbtn"),
                dict(event("2024-01-03", "D"), reason_end="endplay"),
                event("2024-01-03", "E"),
            ]
        )
        self.assertEqual({t["title"] for t in tracks.values()}, {"D", "E"})
        self.assertEqual(len(days[0]["rows"]), 2)

    def test_offline_seconds_and_milliseconds_use_local_day(self):
        stamp = int(
            datetime.datetime.fromisoformat("2023-12-31T23:45:00+00:00").timestamp()
        )
        events = [
            dict(event("2024-01-03", "A"), offline=True, offline_timestamp=value)
            for value in (stamp, stamp * 1000 + 500)
        ]
        zone = datetime.timezone(datetime.timedelta(hours=1))
        days, _ = self.load(events, zone=zone)
        self.assertEqual([d["date"] for d in days], ["2024-01-01"])
        self.assertEqual(days[0]["rows"][0]["n"], 2)

    def test_invalid_or_online_offline_time_falls_back_to_ts(self):
        e = event("2024-01-03", "A")
        events = [
            dict(e, offline=True, offline_timestamp=stamp)
            for stamp in (None, 0, "invalid", 1704412800, 946684800)
        ]
        events.append(dict(e, offline=False, offline_timestamp=1704067200))
        days, _ = self.load(events)
        self.assertEqual([d["date"] for d in days], ["2024-01-03"])
        self.assertEqual(days[0]["rows"][0]["n"], len(events))

    def test_exclude_platform_is_exact_and_optional(self):
        events = [
            dict(event("2024-01-03", "A"), platform=name)
            for name in ("phone", "phone 2", "desktop")
        ]
        self.assertEqual(self.load(events)[0][0]["rows"][0]["n"], 3)
        days, _ = self.load(events, excluded_platforms=["phone", "desktop"])
        self.assertEqual(days[0]["rows"][0]["n"], 1)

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
