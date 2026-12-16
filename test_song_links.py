"""Check Song standings and Spotify links from a synthetic listening history."""

import csv
import json
from pathlib import Path
import tempfile
import unittest

from browser_fixture import BrowserTestCase, build_charts, wiedergabe

A = "A" * 22
B = "B" * 22
CHART = "Song Top 10 by listening time"
SPOTIFY = "https://open.spotify.com/track/"


def versions(day):
    return [wiedergabe(day, "Nord", 1, "Wind", track) for track in (A, B, B)]


def returning_leader():
    return [
        wiedergabe("2024-01-01", "West", 1, "Welle", "invalid"),
        wiedergabe("2024-01-02", "Ost", 2, "Flut", B),
        wiedergabe("2024-01-03", "West", 3, "Welle", "invalid"),
    ]


def build_song_charts(folder, records):
    build_charts(folder, records, "--mode", "data", "--window", "7", script="race.py")


class SongDataTests(unittest.TestCase):
    def load_song_data(self, records):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        build_song_charts(self.folder, records)
        charts = json.loads((self.folder / "charts.json").read_text("utf8"))
        self.tracks = charts["tracks"]
        self.days = {day["date"]: day["rows"] for day in charts["weeks"]}
        with (self.folder / "winners.csv").open(encoding="utf-8-sig", newline="") as file:
            self.winners = list(csv.DictReader(file, delimiter=";"))

    def test_most_frequent_track_id_is_the_main_link(self):
        day = "2024-01-01"
        with self.subTest(chart=CHART, day=day):
            self.load_song_data(versions(day))
            self.assertEqual([row["n"] for row in self.days[day]], [3])
            self.assertEqual(len(self.winners), 1)
            winner = self.winners[0]
            with self.subTest(output="winners.csv"):
                self.assertEqual(winner["spotify_url"], SPOTIFY + B)
                self.assertEqual(winner["spotify_ids"], f"{B},{A}")

    def test_album_uses_full_history_and_song_identity_is_exact(self):
        day = "2024-01-10"
        records = [
            dict(wiedergabe(date, "Nord", 4, "Wind", track),
                 master_metadata_album_album_name=album)
            for date, track, album in [
                ("2024-01-01", A, "Single"),
                ("2024-01-02", B, "Studio"),
                ("2024-01-03", B, "Studio"),
                (day, A, "Compilation"),
                (day, B, "Studio"),
                (day, A, "Compilation"),
            ]
        ]
        self.load_song_data(records + [
            wiedergabe(day, "Süd", 2, "Wind"),
            wiedergabe(day, "Nord", 1, "Wind Live"),
        ])
        with self.subTest(chart=CHART, day=day):
            standings = []
            for row in self.days[day]:
                song = self.tracks[row["k"]]
                standings.append((song["artist"], song["title"], row["n"]))
            self.assertEqual(standings, [
                ("Nord", "Wind", 3), ("Süd", "Wind", 1), ("Nord", "Wind Live", 1),
            ])
            leader = self.days[day][0]
            self.assertEqual(self.tracks[leader["k"]]["album"], "Studio")
            self.assertEqual([row["album"] for row in self.winners], ["Studio"])

    def test_returning_leader_appears_once_and_invalid_id_keeps_song_without_link(self):
        self.load_song_data(returning_leader())
        with self.subTest(chart=CHART, day="2024-01-01 to 2024-01-03"):
            leaders = [(date, self.tracks[rows[0]["k"]]["title"], rows[0]["n"])
                       for date, rows in self.days.items()]
            self.assertEqual(leaders, [
                ("2024-01-01", "Welle", 1),
                ("2024-01-02", "Flut", 1),
                ("2024-01-03", "Welle", 2),
            ])
            self.assertEqual([(row["title"], row["artist"], row["spotify_url"])
                              for row in self.winners],
                             [("Welle", "West", ""), ("Flut", "Ost", SPOTIFY + B)])


class SongLinksTests(BrowserTestCase):
    def open_links(self, records):
        build_song_charts(self.folder, records)
        self.page.goto((self.folder / "links.html").as_uri())
        self.entries = self.page.get_by_role("listitem")

    def test_most_frequent_track_id_is_the_main_link(self):
        with self.subTest(chart=CHART, day="2024-01-01"):
            self.open_links(versions("2024-01-01"))
            self.assertEqual(self.entries.get_by_role("link").count(), 2)
            for label, track in [("Spotify ↗", B), ("V2", A)]:
                with self.subTest(song="Wind", link=label):
                    link = self.entries.get_by_role("link", name=label, exact=True)
                    self.assertEqual(link.get_attribute("href"), SPOTIFY + track)

    def test_search_finds_returning_leader_without_link_and_other_leader(self):
        self.open_links(returning_leader())

        def visible_songs():
            return [text.splitlines()[:2] for text in self.entries.all_inner_texts()]

        with self.subTest(chart=CHART, day="2024-01-01 to 2024-01-03"):
            self.assertEqual(visible_songs(), [["Welle", "West"], ["Flut", "Ost"]])
            self.assertEqual(self.entries.first.locator("a").count(), 0)
            self.assertEqual(self.entries.last.get_by_role("link").get_attribute("href"), SPOTIFY + B)
            for query, expected in [("Flut", ["Flut", "Ost"]), ("West", ["Welle", "West"])]:
                with self.subTest(query=query):
                    self.page.get_by_role("searchbox").fill(query)
                    self.assertEqual(visible_songs(), [expected])
