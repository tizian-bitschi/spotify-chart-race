"""Run the annual export with a blank video in place of each HyperFrames render."""

import re
import subprocess
import sys
from unittest.mock import patch

import export


def run_export(folder, out, *options, forbid_render=False):
    popen = subprocess.Popen

    def render(cmd, **kwargs):
        if cmd[0] == "hyperframes":
            if forbid_render:
                raise AssertionError('Unexpected HyperFrames render')
            html = (kwargs["cwd"] / "index.html").read_text("utf8")
            duration = float(re.search(r'data-duration="([^"]+)"', html)[1])
            frames = round(duration * 30)
            if frames < 1:
                raise ValueError("Jahresfilm ohne Bilder")
            cmd = [
                "ffmpeg", "-v", "error", "-f", "lavfi", "-i",
                "color=s=1080x1920:r=30", "-frames:v", str(frames),
                "-preset", "ultrafast", cmd[cmd.index("--output") + 1],
            ]
        return popen(cmd, **kwargs)

    args = [
        "export.py", str(folder / "charts.json"),
        "--media", str(folder), "--out", str(out), *options,
    ]
    with (
        patch.object(sys, "argv", args),
        patch("shutil.which", return_value="hyperframes"),
        patch("subprocess.Popen", render),
    ):
        export.main()
