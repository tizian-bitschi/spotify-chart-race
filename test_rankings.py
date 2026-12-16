"""Check the generated Artist rankings in local Chrome."""

import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile


@unittest.skipUnless(importlib.util.find_spec("playwright"), "Install playwright for browser tests")
class RankingTests(unittest.TestCase):
    def setUp(self):
        from playwright.sync_api import sync_playwright

        pw = sync_playwright().start()
        self.addCleanup(pw.stop)
        browser = pw.chromium.launch(channel="chrome")
        self.addCleanup(browser.close)
        self.page = browser.new_page()
        self.page.set_default_timeout(3000)
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        source = self.folder / "history.zip"
        records = []

        def play(day, artist, song, minutes):
            records.append(dict(ts=day + "T12:00:00Z", master_metadata_album_artist_name=artist,
                                master_metadata_track_name=song, ms_played=minutes * 60000))

        play("2023-11-30", "Band Alt", "Intro", 1)
        play("2023-12-31", "Solo", "Intro", 50)
        for i in range(1, 33):
            name = f"Band {i:02}"
            play("2023-12-31", name, "A", 33 - i)
            play("2023-12-31", name, "A", 1)
            play("2023-12-31", name, "B", 1)
        with zipfile.ZipFile(source, "w") as archive:
            archive.writestr("Streaming_History_Audio.json", json.dumps(records))
        for args in (["--window", "30"], [], ["--lines"]):
            subprocess.run([sys.executable, Path(__file__).with_name("artists.py"), source,
                            "--out", self.folder, "--media", self.folder, *args], check=True)

    def test_search_keeps_ranks_and_follows_only_the_rolling_window(self):
        page = self.page
        for title, limit in [("30-Day-Artists", 10), ("All-Time-Artists", 30),
                             ("All-Time-Artists-Lines", 30)]:
            for width in (375, 1280):
                with self.subTest(title=title, width=width):
                    page.set_viewport_size(dict(width=width, height=800))
                    page.goto((self.folder / (title + ".html")).as_uri())
                    self.assertIn(f"Top {limit}", page.title())
                    self.assertIn(f"Top {limit}", page.inner_text("#summary + p"))
                    self.assertEqual(page.locator("#results tr").count(), limit)
                    page.fill("#query", "band")
                    ranks = page.locator("#results td:first-child")
                    expected = [str(n) for n in range(2, limit + 2)]
                    self.assertEqual(ranks.all_inner_texts(), expected)
                    hits = 32 if limit == 10 else 33
                    self.assertEqual(page.inner_text("#more"), f"{hits} Treffer · {limit} angezeigt")
                    songs = page.locator("#results td:last-child")
                    self.assertEqual(songs.all_inner_texts(), ["2"] * limit)
                    self.assertTrue(songs.evaluate_all("""cells => cells.every(cell => {
                        const rect = cell.getBoundingClientRect();
                        return rect.width > 0 && rect.right <= window.innerWidth;
                    })"""))
                    page.press("#seek", "Home")
                    self.assertEqual(ranks.all_inner_texts(), ["1"] if limit == 10 else expected)
                    page.press("#seek", "End")
                    self.assertEqual(ranks.all_inner_texts(), expected)
