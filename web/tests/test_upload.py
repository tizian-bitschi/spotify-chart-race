import zlib
from email.message import Message
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from zipfile import ZIP_DEFLATED, ZipFile

from upload import receive


AUDIO = "Spotify/Streaming_History_Audio_2024.json"


def archive(name=AUDIO, padding=0):
    data = BytesIO()
    with ZipFile(data, "w", ZIP_DEFLATED) as source:
        source.writestr(name, b"[]")
        if padding:
            with source.open("extra", "w") as entry:
                while padding:
                    block = bytes(min(padding, 1_000_000))
                    entry.write(block)
                    padding -= len(block)
    return data.getvalue()


class UploadTest(TestCase):
    def setUp(self):
        work = TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.path = Path(work.name) / "history.zip"

    def submit(self, body, **headers):
        message = Message()
        for key, value in (headers or {"Content-Length": str(len(body))}).items():
            message[key.replace("_", "-")] = value
        receive(BytesIO(body), message, self.path)

    def rejected(self, body, reason, **headers):
        with self.assertRaisesRegex(ValueError, reason):
            self.submit(body, **headers)
        self.assertEqual(list(self.path.parent.iterdir()), [])

    def test_upload_limit(self):
        self.rejected(b"", "95 MB", Content_Length="95000001")

    def test_chunked_upload_at_limit_and_one_byte_over(self):
        data = archive()
        body = f"{len(data):x}\r\n".encode() + data + b"\r\n"
        remaining = 95_000_000 - len(data)
        self.rejected(body + f"{remaining + 1:x}\r\n".encode(), "95 MB", Transfer_Encoding="chunked")
        prefix = f"{remaining:x}\r\n".encode() + bytes(remaining)
        self.submit(prefix + b"\r\n" + body + b"0\r\n\r\n", Transfer_Encoding="chunked")
        with ZipFile(self.path) as result:
            self.assertEqual(result.read(AUDIO), b"[]")

    def test_incomplete_upload(self):
        self.rejected(b"abc", "unvollständig", Content_Length="4")
        self.rejected(b"3\r\nabc\r\n", "unvollständig", Transfer_Encoding="chunked")

    def test_expanded_limit_includes_other_entries(self):
        self.rejected(archive(padding=499_999_999), "500 MB")
        self.submit(archive(padding=499_999_998))
        with ZipFile(self.path) as result:
            self.assertEqual(result.namelist(), [AUDIO])

    def test_bad_zip_and_missing_audio(self):
        self.rejected(b"kaputt", "erweiterten Hörverlauf")
        self.rejected(archive("video.json"), "Audio")
        self.rejected(archive("../" + AUDIO), "Eintrag")

    def test_false_size_with_valid_prefix_crc(self):

        data = bytearray(archive())
        central = data.index(b"PK\x01\x02")
        data[central + 24:central + 28] = (1).to_bytes(4, "little")
        data[central + 16:central + 20] = zlib.crc32(b"[").to_bytes(4, "little")
        self.rejected(data, "erweiterten Hörverlauf")
