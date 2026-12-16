"""Run the annual export with a blank video in place of each HyperFrames render."""

import subprocess
import sys
from unittest.mock import patch

import export


def run_export(folder, out, seconds_per_year):
    popen = subprocess.Popen

    def render(cmd, **kwargs):
        if cmd[0] == "hyperframes":
            cmd = [
                "ffmpeg", "-v", "error", "-f", "lavfi", "-i",
                f"color=s=1080x1920:r=30:d={seconds_per_year}",
                "-preset", "ultrafast", cmd[cmd.index("--output") + 1],
            ]
        return popen(cmd, **kwargs)

    args = [
        "export.py", str(folder / "charts.json"),
        "--media", str(folder), "--out", str(out),
    ]
    with (
        patch.object(sys, "argv", args),
        patch("shutil.which", return_value="hyperframes"),
        patch("subprocess.Popen", render),
    ):
        export.main()
