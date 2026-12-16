"""Exercise generated files with Playwright and local Chrome."""

import importlib.util
import json
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile

from export_fixture import run_export


def build_charts(folder, wiedergaben, step, options=("--window", "30")):
    source = folder / "history.zip"
    records = [
        dict(ts=date + "T12:00:00Z", master_metadata_album_artist_name=artist,
             spotify_track_uri="spotify:track:" + "a" * 22,
             master_metadata_track_name="Song", ms_played=minutes * 60000)
        for date, artist, minutes in wiedergaben
    ]
    with zipfile.ZipFile(source, "w") as archive:
        archive.writestr("Streaming_History_Audio.json", json.dumps(records))
    subprocess.run([
        sys.executable, Path(__file__).with_name("artists.py"), source,
        *options, "--seconds-per-day", str(step),
        "--out", folder, "--media", folder,
    ], check=True)


@unittest.skipUnless(importlib.util.find_spec("playwright"), "Install playwright for browser tests")
class CalendarTests(unittest.TestCase):
    def setUp(self):
        from playwright.sync_api import sync_playwright

        pw = sync_playwright().start()
        self.addCleanup(pw.stop)
        browser = pw.chromium.launch(channel="chrome")
        self.addCleanup(browser.close)
        self.page = browser.new_page()
        self.page.set_default_timeout(5000)
        # Read the actual text drawn at the highlighted day on the 1080px canvas.
        self.page.add_init_script("""
            const paint = CanvasRenderingContext2D.prototype.fillText;
            CanvasRenderingContext2D.prototype.fillText = function(text,x,y,...args) {
                if (x === 720 && y === 271) window.calendarDay = text;
                return paint.call(this,text,x,y,...args);
            };
        """)
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)

    def test_leader_changes_on_exact_day_boundary(self):
        self.page.add_init_script("""
            const ctx = CanvasRenderingContext2D.prototype;
            const drawText = ctx.fillText;
            ctx.fillText = function(text,x,y,...args) {
                if ((x===251 && y===1788) || (x===222 && y===1807)) window.leader = text;
                return drawText.call(this,text,x,y,...args);
            };
        """)
        for title, options in [("All-Time-Artists", []), ("All-Time-Artists-Lines", ["--lines"])]:
            with self.subTest(title=title):
                build_charts(self.folder, [("2023-01-01", "A", 2), ("2023-01-04", "B", 3)],
                             0.1, options)
                self.page.goto((self.folder / (title + ".html")).as_uri())
                for seconds, date, leader in [("0.299", "03.01.2023", "A"), ("0.3", "04.01.2023", "B")]:
                    self.page.fill("#seek", seconds)
                    self.assertEqual(self.page.inner_text("#date"), date)
                    self.assertEqual(self.page.evaluate("window.leader"), leader)

    def test_calendar_and_table_after_listening_gap(self):
        build_charts(self.folder, [
            ("2023-11-29", "A", 2),
            ("2023-12-31", "B", 3),
            ("2023-12-31", "A", 1),
        ], 0.1)
        page = self.page
        page.goto((self.folder / "30-Day-Artists.html").as_uri())

        def check(start, date, artists):
            self.assertEqual(page.inner_text("#date"), date)
            self.assertEqual(page.inner_text("#range"), start + " – " + date)
            self.assertEqual(page.locator("#results td:nth-child(2)").all_inner_texts(), artists)
            self.assertEqual(page.evaluate("window.calendarDay"), date[:2])

        check("02.12.2023", "31.12.2023", ["B", "A"])
        page.select_option("#speed", "4")
        page.click("#play")
        page.get_by_role("button", name="Abspielen").wait_for()
        check("02.12.2023", "31.12.2023", ["B", "A"])
        page.fill("#seek", "3.15")
        check("01.12.2023", "30.12.2023", [])
        page.press("#seek", "Home")
        check("29.11.2023", "29.11.2023", ["A"])
        page.press("#seek", "End")
        check("02.12.2023", "31.12.2023", ["B", "A"])

    @unittest.skipUnless(shutil.which("ffmpeg") and shutil.which("ffprobe"), "Requires FFmpeg")
    def test_january_project_starts_on_new_years_day(self):
        # Supply the same local recording for both days of a single leading phase.
        subprocess.run([
            "ffmpeg", "-v", "error", "-f", "lavfi", "-i", "sine=duration=4",
            self.folder / "aaaaaaaaaaaaaaaaaaaaaa.wav",
        ], check=True)
        build_charts(self.folder, [("2023-12-27", "A", 2), ("2024-01-05", "A", 1)], 0.1)
        output = self.folder / "export"
        run_export(self.folder, output, 0.5)

        project = output / "build" / "2024"
        self.page.goto((project / "index.html").as_uri())
        self.page.evaluate("""html => {
            const template = document.createElement('div');
            template.innerHTML = html;
            const scene = template.querySelector('template').content;
            const script = document.createElement('script');
            script.textContent = scene.querySelector('script').textContent;
            scene.querySelector('script').remove();
            document.querySelector('#race').append(scene, script);
        }""", (project / "compositions/race.html").read_text("utf8"))
        self.assertEqual(self.page.evaluate("window.calendarDay"), "01")
