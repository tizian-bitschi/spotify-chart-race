"""Generate Artist viewers from synthetic Spotify history and open them in Chrome."""

import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile


def wiedergabe(date, artist, minutes, song="Song", track_id=None):
    return dict(ts=date + "T12:00:00Z", master_metadata_album_artist_name=artist,
                spotify_track_uri="spotify:track:" + track_id if track_id else None,
                master_metadata_track_name=song, ms_played=minutes * 60000)


def build_charts(folder, records, *options, script="artists.py", stderr=None):
    source = folder / "history.zip"
    with zipfile.ZipFile(source, "w") as archive:
        archive.writestr("Streaming_History_Audio.json", json.dumps(records))
    subprocess.run([
        sys.executable, Path(__file__).with_name(script), source,
        "--out", folder, "--media", folder, *options,
    ], check=True, stdout=subprocess.DEVNULL, stderr=stderr)


def daily_standings(charts):
    return {
        day["date"]: [
            (charts["tracks"][row["k"]]["title"], row["n"], row["ms"])
            for row in day["rows"]
        ]
        for day in charts["weeks"]
    }


@unittest.skipUnless(importlib.util.find_spec("playwright"), "Install playwright for browser tests")
class BrowserTestCase(unittest.TestCase):
    def setUp(self):
        from playwright.sync_api import sync_playwright

        pw = sync_playwright().start()
        self.addCleanup(pw.stop)
        browser = pw.chromium.launch(channel="chrome")
        self.addCleanup(browser.close)
        self.page = browser.new_page()
        self.page.set_default_timeout(5000)
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
