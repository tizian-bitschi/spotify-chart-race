"""Local media in film project preference order."""

import re

PICTURE_SUFFIXES = (".jpg", ".jpeg", ".png", ".webp")


def track_ids(info):
    return [
        tid
        for tid in info["ids"]
        if isinstance(tid, str) and re.fullmatch("[A-Za-z0-9]{22}", tid)
    ]


def _find(folder, key, info, formats):
    for name in [key, *track_ids(info)]:
        for ext in formats:
            path = folder / f"{name}{ext}"
            if path.is_file():
                return path


def recording(folder, key, info):
    return _find(
        folder, key, info, (".mp3", ".m4a", ".wav", ".flac", ".ogg", ".opus", ".aac", ".mp4")
    )


def picture(folder, key, info):
    return _find(folder, key, info, PICTURE_SUFFIXES)
