import csv
from pathlib import Path
import tempfile
import unittest

from browser_fixture import BrowserTestCase, build_charts, wiedergabe


def history_with_pause():
    return [
        wiedergabe("2023-01-01", "Early", 7, "Intro"),
        wiedergabe("2023-01-01", "Early", 7, "Intro"),
        wiedergabe("2023-01-01", "Early", 6, "Finale"),
        wiedergabe("2023-02-02", "Late", 5),
    ]


def history_with_ties():
    day = "2023-02-02"
    return [
        wiedergabe(day, "Beta", 2),
        wiedergabe(day, "alpha", 2),
        wiedergabe(day, "Alpha", 2),
        wiedergabe(day, "Delta", 1),
        wiedergabe(day, "Delta", 1),
        wiedergabe(day, "Zulu", 2.25),
    ]


class ArtistCsvTests(unittest.TestCase):
    def assert_standings(self, records, rolling, overall):
        for filename, options, expected in [
            ("Top-10.csv", ["--window", "30"], rolling),
            ("Top-30.csv", [], overall),
        ]:
            with self.subTest(day="2023-02-02", chart=filename), tempfile.TemporaryDirectory() as tmp:
                folder = Path(tmp)
                build_charts(folder, records, *options)
                with (folder / filename).open(encoding="utf-8-sig", newline="") as file:
                    rows = csv.DictReader(file, delimiter=";")
                    actual = [
                        (row["Rang"], row["Artist"], row["Minuten"], row["Wiedergaben"], row["Titel"])
                        for row in rows
                    ]
                self.assertEqual(expected, actual)

    def test_only_overall_retains_the_leader_before_the_pause(self):
        self.assert_standings(
            history_with_pause(),
            rolling=[("1", "Late", "5,00", "1", "1")],
            overall=[("1", "Early", "20,00", "3", "2"), ("2", "Late", "5,00", "1", "1")],
        )

    def test_exact_duration_then_playback_count_then_case_insensitive_name_then_spelling(self):
        expected = [
            ("1", "Zulu", "2,25", "1", "1"),
            ("2", "Delta", "2,00", "2", "1"),
            ("3", "Alpha", "2,00", "1", "1"),
            ("4", "alpha", "2,00", "1", "1"),
            ("5", "Beta", "2,00", "1", "1"),
        ]
        self.assert_standings(history_with_ties(), rolling=expected, overall=expected)


class ArtistBrowserTests(BrowserTestCase):
    def assert_standings(self, records, rolling, overall):
        for title, options, expected in [
            ("30-Day-Artists", ["--window", "30"], rolling),
            ("All-Time-Artists", [], overall),
            ("All-Time-Artists-Lines", ["--lines"], overall),
        ]:
            with self.subTest(day="2023-02-02", chart=title):
                folder = self.folder / title
                folder.mkdir()
                build_charts(folder, records, *options)
                self.page.goto((folder / f"{title}.html").as_uri())
                self.page.press("#seek", "End")
                rows = self.page.locator("#results tr:visible")
                actual = [row.locator("td:visible").all_inner_texts() for row in rows.all()]
                self.assertEqual(expected, actual)

    def test_only_overall_retains_the_leader_before_the_pause(self):
        self.assert_standings(
            history_with_pause(),
            rolling=[["1", "Late", "5", "1", "1"]],
            overall=[["1", "Early", "20", "3", "2"], ["2", "Late", "5", "1", "1"]],
        )

    def test_longer_duration_leads_even_when_all_display_two_minutes(self):
        expected = [
            ["1", "Zulu", "2", "1", "1"],
            ["2", "Delta", "2", "2", "1"],
            ["3", "Alpha", "2", "1", "1"],
            ["4", "alpha", "2", "1", "1"],
            ["5", "Beta", "2", "1", "1"],
        ]
        self.assert_standings(history_with_ties(), rolling=expected, overall=expected)
