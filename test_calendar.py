"""Exercise generated files with Playwright and local Chrome."""

import importlib.util
import json
import os
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile


def build_charts(folder, plays, step):
    source = folder / "history.zip"
    records = [
        dict(ts=date + "T12:00:00Z", master_metadata_album_artist_name=artist,
             spotify_track_uri="spotify:track:" + "a" * 22,
             master_metadata_track_name="Song", ms_played=minutes * 60000)
        for date, artist, minutes in plays
    ]
    with zipfile.ZipFile(source, "w") as archive:
        archive.writestr("Streaming_History_Audio.json", json.dumps(records))
    subprocess.run([
        sys.executable, Path(__file__).with_name("artists.py"), source,
        "--window", "30", "--seconds-per-day", str(step),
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
        # Substitute a blank half-second video for each expensive HyperFrames render.
        windows = os.name == "nt"
        cli = self.folder / ("hyperframes.cmd" if windows else "hyperframes")
        cli.write_text(("@echo off" if windows else "#!/bin/sh") + "\n"
                       + 'ffmpeg -v error -f lavfi -i color=size=1080x1920:rate=30:duration=0.5 '
                       + '-preset ultrafast ' + ('"%~7"' if windows else '"$7"'), "utf8")
        cli.chmod(0o755)
        output = self.folder / "export"
        subprocess.run([
            sys.executable, Path(__file__).with_name("export.py"), self.folder / "charts.json",
            "--media", self.folder, "--out", output,
        ], check=True, env=dict(os.environ, PATH=str(self.folder) + os.pathsep + os.environ["PATH"]))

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
