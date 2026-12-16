"""Read the actual line endpoints and labels in the generated Chrome viewer."""

import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile


@unittest.skipUnless(importlib.util.find_spec("playwright"), "Install playwright for browser tests")
class ArtistLinesTests(unittest.TestCase):
    def viewer(self, plays):
        from playwright.sync_api import sync_playwright

        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        folder = Path(tmp.name)
        records = [
            dict(ts=f"2023-01-{day:02}T12:00:00Z", master_metadata_album_artist_name=name,
                 master_metadata_track_name=name, spotify_track_uri=f"spotify:track:{i:022}",
                 ms_played=minutes * 60000)
            for i, (day, name, minutes) in enumerate(plays)
        ]
        source = folder / "history.zip"
        with zipfile.ZipFile(source, "w") as archive:
            archive.writestr("Streaming_History_Audio.json", json.dumps(records))
        subprocess.run([
            sys.executable, Path(__file__).with_name("artists.py"), source,
            "--lines", "--seconds-per-day", "1", "--out", folder, "--media", folder,
        ], check=True)
        pw = sync_playwright().start()
        self.addCleanup(pw.stop)
        browser = pw.chromium.launch(channel="chrome")
        self.addCleanup(browser.close)
        self.page = browser.new_page()
        self.page.set_default_timeout(5000)
        self.page.add_init_script("""
            const ctx = CanvasRenderingContext2D.prototype;
            const paint = ctx.fillText, arc = ctx.arc;
            ctx.fillText = function(text,x,y,...args) {
                if(x===72 && text==='ALL-TIME') window.frame={ticks:[], names:{}, points:[]};
                if(x===97 && this.textAlign==="right") window.frame.ticks.push([Number(text),y]);
                if(x===776) window.frame.names[text]=y;
                return paint.call(this,text,x,y,...args);
            };
            ctx.arc = function(x,y,...args) {
                if(x>=112 && x<=710 && y<1032 && window.frame) window.frame.points.push(y);
                return arc.call(this,x,y,...args);
            };
        """)
        self.page.goto((folder / "All-Time-Artists-Lines.html").as_uri())

    def check_frame(self, seconds, minutes, names):
        self.page.fill("#seek", str(seconds))
        frame = self.page.evaluate("window.frame")
        (_, zero), (tick, level) = frame["ticks"][:2]
        self.assertEqual(len(frame["points"]), len(minutes))
        for y, value in zip(sorted(frame["points"]), sorted(minutes, reverse=True)):
            self.assertAlmostEqual((zero - y) * tick / (zero - level), value)
            self.assertTrue(288 <= y <= 960, y)
        for name in names:
            self.assertTrue(288 <= frame["names"][name] <= 960)

    def test_leader_change(self):
        self.viewer([(1, "A", 2), (1, "B", 1), (2, "B", 19)])
        self.check_frame(0, [2, 1], "AB")
        self.check_frame(0.5, [2, 10.5], "AB")
        self.check_frame(1, [2, 20], "AB")

    def test_selected_artist_before_first_play_outside_top_30_and_back(self):
        self.viewer([(1, "A", 2), (2, "C", 1)]
                    + [(3, f"Other {n}", 3) for n in range(30)]
                    + [(4, "C", 19)])
        self.check_frame(2.5, [3] * 30, [])
        self.page.get_by_role("cell", name="C", exact=True).click()
        self.assertEqual(self.page.inner_text("#focusvalue"), "C · 03.01.2023 · 1 Min.")
        self.check_frame(2.5, [3] * 30 + [10.5], ["C"])
        self.check_frame(0.5, [2], ["A"])
        self.assertEqual(self.page.inner_text("#focusvalue"), "C · 01.01.2023 · 0 Min.")
        self.check_frame(1, [2, 1], "AC")
        self.check_frame(3, [3] * 29 + [20], ["C"])
        self.assertEqual(self.page.inner_text("#focusvalue"), "C · 04.01.2023 · 20 Min.")
        self.page.click("#clear")
        self.check_frame(3, [3] * 29 + [20], ["C"])
