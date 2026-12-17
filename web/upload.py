import re
import stat
import struct
import zlib
from contextlib import nullcontext
from tempfile import TemporaryFile
from zipfile import BadZipFile, ZIP_DEFLATED, ZIP_STORED, ZipFile

UPLOAD_LIMIT = 95_000_000
EXPANDED_LIMIT = 500_000_000


class UploadError(ValueError):
    def __init__(self, message, status=400):
        super().__init__(message)
        self.status = status


INVALID = "Der Upload ist unvollständig oder ungültig. Bitte erneut versuchen."


def _sizes(stream, headers):
    lengths = headers.get_all("Content-Length", [])
    encodings = headers.get_all("Transfer-Encoding", [])
    if not encodings:
        if len(lengths) != 1 or not re.fullmatch("[0-9]{1,18}", lengths[0]):
            raise UploadError(INVALID, 411)
        yield int(lengths[0])
        return
    if lengths or len(encodings) != 1 or encodings[0].lower() != "chunked":
        raise UploadError(INVALID)
    while True:
        line = stream.readline(1024)
        match = re.fullmatch(rb"([0-9a-fA-F]{1,16})(?:;[^\r\n]*)?\r\n", line)
        if not match:
            raise UploadError(INVALID)
        size = int(match[1], 16)
        yield size
        if stream.read(2) != b"\r\n":
            raise UploadError(INVALID)
        if not size:
            return


def receive(stream, headers, path):
    with TemporaryFile(dir=path.parent) as source:
        budget = UPLOAD_LIMIT
        for size in _sizes(stream, headers):
            budget -= size
            if budget < 0:
                raise UploadError("Das ZIP darf höchstens 95 MB groß sein.", 413)
            while size:
                chunk = stream.read(min(size, 65536))
                if not chunk:
                    raise UploadError(INVALID)
                source.write(chunk)
                size -= len(chunk)
        try:
            _prepare(source, path)
        except UploadError:
            path.unlink(missing_ok=True)
            raise
        except (BadZipFile, EOFError, ValueError, RuntimeError, struct.error, zlib.error) as error:
            path.unlink(missing_ok=True)
            raise UploadError("Ungültiges ZIP. Wähle das unveränderte Spotify-ZIP "
                              "mit deinem erweiterten Hörverlauf.") from error


def _prepare(source, path):
    budget = EXPANDED_LIMIT
    with ZipFile(source) as archive, ZipFile(path, "x") as output:
        seen = set()
        for entry in archive.infolist():
            raw = entry.orig_filename
            kind = stat.S_IFMT(entry.external_attr >> 16)
            if (raw.startswith("/") or "\\" in raw or ":" in raw or "\x00" in raw
                    or ".." in raw.split("/") or raw in seen
                    or kind not in (0, stat.S_IFREG, stat.S_IFDIR)
                    or entry.compress_type not in (ZIP_STORED, ZIP_DEFLATED)
                    or entry.flag_bits & 1):
                raise UploadError("Unzulässiger Eintrag im Spotify-ZIP.")
            seen.add(raw)
            name = entry.filename.lower()
            audio = "streaming_history_audio" in name and name.endswith(".json")
            target = output.open(entry.filename, "w") if audio else nullcontext()
            # ZipExtFile truncates at file_size before checking the CRC. Read to
            # the real end (or one byte over budget) and verify the size separately.
            expected = entry.file_size
            entry.file_size = budget + 1
            before = budget
            with target as dest, archive.open(entry) as data:
                while chunk := data.read(65536):
                    budget -= len(chunk)
                    if budget < 0:
                        raise UploadError("Das ZIP darf entpackt höchstens 500 MB groß sein.", 413)
                    if dest:
                        dest.write(chunk)
            if before - budget != expected:
                raise BadZipFile("Size mismatch")
        if not output.namelist():
            raise UploadError("Im ZIP fehlt der erweiterte Audio-Hörverlauf.")
