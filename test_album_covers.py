import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import spotify_import


FIRST, SECOND, THIRD = ("1" * 16, "2" * 16, "3" * 16)
TRACK = "a" * 22
IMAGE = b"\xff\xd8\xffcover\xff\xd9"


def song(track_id=None, artist="A", album="Album"):
    return {"artist": artist, "album": album, "ids": [track_id] if track_id else []}


def response(url, timeout):
    if url == "https://i.scdn.co/image/test":
        return io.BytesIO(IMAGE)
    entity = {}
    if url.endswith("/" + TRACK):
        entity = {"visualIdentity": {"image": [{"url": "https://i.scdn.co/image/test"}]}}
    data = {"props": {"pageProps": {"state": {"data": {"entity": entity}}}}}
    return io.BytesIO(f'<script id="__NEXT_DATA__">{json.dumps(data)}</script>'.encode())


def run_import(folder, songs, request=response):
    charts = folder / "charts.json"
    rows = [{"k": key} for key in songs]
    charts.write_text(json.dumps({"tracks": songs, "weeks": [{"rows": rows}]}))
    # A local recording with a manual start keeps this test focused on covers.
    winner = next(iter(songs))
    (folder / f"{winner}.mp3").touch()
    (folder / "offsets.json").write_text(json.dumps({winner: 2}))
    args = ["spotify_import.py", str(charts), "--media", str(folder)]
    with patch.object(sys, "argv", args), patch("time.sleep"), patch(
        "spotify_cover.urlopen", side_effect=request
    ):
        spotify_import.main()


class AlbumCoverTests(unittest.TestCase):
    def test_song_without_track_id_shares_album_cover_in_either_order(self):
        for order in [(FIRST, SECOND), (SECOND, FIRST)]:
            with self.subTest(order=order), tempfile.TemporaryDirectory() as tmp:
                folder = Path(tmp)
                songs = {FIRST: song("invalid"), SECOND: song(TRACK)}
                run_import(folder, {key: songs[key] for key in order})
                for key in order:
                    self.assertEqual((folder / f"{key}.jpg").read_bytes(), IMAGE)

    def test_existing_album_cover_avoids_download_and_preserves_other_formats(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / f"{SECOND}.jpeg").write_bytes(b"manual")
            (folder / f"{THIRD}.png").write_bytes(b"another")
            songs = {FIRST: song(TRACK), SECOND: song(), THIRD: song()}
            run_import(folder, songs, AssertionError("Unexpected download"))
            self.assertEqual((folder / f"{FIRST}.jpeg").read_bytes(), b"manual")
            self.assertEqual((folder / f"{SECOND}.jpeg").read_bytes(), b"manual")
            self.assertEqual((folder / f"{THIRD}.png").read_bytes(), b"another")
            self.assertFalse((folder / f"{THIRD}.jpeg").exists())

    def test_next_song_supplies_cover_and_repeat_import_fills_missing_picture(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            songs = {FIRST: song("b" * 22), SECOND: song(TRACK)}
            run_import(folder, songs)
            for key in songs:
                self.assertEqual((folder / f"{key}.jpg").read_bytes(), IMAGE)
            songs[THIRD] = song()
            run_import(folder, songs, AssertionError("Unexpected download"))
            for key in songs:
                self.assertEqual((folder / f"{key}.jpg").read_bytes(), IMAGE)

    def test_same_album_title_for_different_artists_and_missing_albums_stay_separate(self):
        for other in [song(artist="B"), song(album="")]:
            with self.subTest(other=other), tempfile.TemporaryDirectory() as tmp:
                folder = Path(tmp)
                songs = {FIRST: song(TRACK, album=other["album"]), SECOND: other}
                run_import(folder, songs)
                self.assertEqual((folder / f"{FIRST}.jpg").read_bytes(), IMAGE)
                self.assertEqual(list(folder.glob(f"{SECOND}.*")), [])
