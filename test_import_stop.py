import io
import json
import tempfile
import threading
import unittest
from email.message import Message
from pathlib import Path
from unittest.mock import patch
from urllib.error import HTTPError

import artist_photos
import spotify_import
from spotify_fixture import embed


def artist_manifest(count):
    return {f"{i:016x}": {"name": str(i), "ids": [f"{i:022d}"]} for i in range(count)}


class ImportTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.source = self.folder / "input.json"

    def run_import(self, main, flag, data, respond):
        self.source.write_text(json.dumps(data), "utf8")
        with (
            patch("sys.argv", ["import", str(self.source), flag, str(self.folder)]),
            patch("spotify_cover.urlopen", respond),
            patch("spotify_preview.urlopen", respond),
            patch("time.sleep"),
        ):
            main()

    def test_individual_photo_calls_without_batch(self):
        key, info = next(iter(artist_manifest(1).items()))
        artist_id = "a" * 22
        image = b"\xff\xd8\xffimage\xff\xd9"

        def respond(url, timeout):
            if "/track/" in url:
                return embed(artists=[{"name": "0", "uri": "spotify:artist:" + artist_id}])
            if "/artist/" in url:
                return embed(visualIdentity={"image": [{"url": "https://i.scdn.co/a"}]})
            return io.BytesIO(image)

        with patch("spotify_cover.urlopen", respond):
            self.assertEqual(artist_photos.resolve_artist("0", info["ids"]), artist_id)
            self.assertTrue(artist_photos.download((key, info), self.folder))
        self.assertEqual((self.folder / f"{key}.jpg").read_bytes(), image)

    def test_artist_block_stops_waiting_jobs_and_delayed_image(self):
        for stage in ("track", "artist"):
            for status in (403, 429):
                with self.subTest(stage=stage, status=status):
                    self.check_artist_block(stage, status)

    def check_artist_block(self, stage, status):
        delayed = threading.Event()
        blocked = threading.Event()
        late = []

        def respond(url, timeout):
            if blocked.is_set():
                late.append(url)
                raise HTTPError(url, status, "", Message(), None)
            if "/artist/" in url or url.endswith("0" * 22):
                if f"/{stage}/" in url:
                    delayed.set()
                    self.assertTrue(blocked.wait(3))
                    threading.Event().wait(0.05)
                if "/artist/" in url:
                    return embed(
                        visualIdentity={"image": [{"url": "https://i.scdn.co/a"}]}
                    )
                return embed(
                    artists=[{"name": "0", "uri": "spotify:artist:" + "a" * 22}]
                )
            self.assertTrue(delayed.wait(3))
            if url.endswith("1"):
                error = HTTPError(url, status, "", Message(), None)
                blocked.set()
                raise error
            self.assertTrue(blocked.wait(3))
            return embed(artists=[])

        with self.assertRaisesRegex(SystemExit, f"Stopped on HTTP {status}"):
            self.run_import(artist_photos.main, "--out", artist_manifest(10), respond)
        self.assertTrue(blocked.is_set())
        self.assertEqual(late, [])

    def songs(self):
        tracks = {
            f"{i:016x}": {"artist": str(i), "album": str(i), "ids": [f"{i:022d}"]}
            for i in range(2)
        }
        (self.folder / "offsets.json").write_text(json.dumps(dict.fromkeys(tracks, 0)))
        return {"tracks": tracks, "weeks": [{"rows": [{"k": k}]} for k in tracks]}

    def test_song_import_stops_at_first_block(self):
        for status in (403, 429):
            with self.subTest(status=status):
                requests = []

                def respond(url, timeout):
                    requests.append(url)
                    raise HTTPError(url, status, "", Message(), None)

                with self.assertRaisesRegex(SystemExit, f"HTTP {status}.*stopped"):
                    self.run_import(
                        spotify_import.main, "--media", self.songs(), respond
                    )
                self.assertEqual(
                    requests, ["https://open.spotify.com/embed/track/" + "0" * 22]
                )

    def test_both_imports_finish_all_downloads_without_block(self):
        def respond(url, timeout):
            if url.startswith("https://i.scdn.co/"):
                return io.BytesIO(b"\xff\xd8\xffimage\xff\xd9")
            if url.startswith("https://p.scdn.co/"):
                return io.BytesIO(b"ID3audio")
            tid = url.split("/")[-1]
            return embed(
                title="Song",
                artists=[{"name": str(int(tid)), "uri": "spotify:artist:" + tid}],
                visualIdentity={"image": [{"url": "https://i.scdn.co/" + tid}]},
                audioPreview={"url": "https://p.scdn.co/mp3-preview/" + tid},
            )

        self.run_import(spotify_import.main, "--media", self.songs(), respond)
        for i in range(2):
            self.assertTrue((self.folder / f"{i:016x}.jpg").is_file())
            self.assertTrue((self.folder / f"{i:022d}.mp3").is_file())

        self.folder = self.folder / "photos"
        artists = artist_manifest(11)
        self.run_import(artist_photos.main, "--out", artists, respond)
        for key in artists:
            self.assertTrue((self.folder / (key + ".jpg")).is_file())
