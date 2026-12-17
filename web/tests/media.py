"""Run the local Compose service with synthetic Spotify responses."""
import json
import os
import runpy
import subprocess
import threading
import time
from datetime import datetime, timedelta
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import jobs


def generate(source, *flags):
    return subprocess.check_output(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", source, *flags, "-"])


class Media(BaseHTTPRequestHandler):
    def do_GET(self):
        with open("/media-requests", "a") as log:
            print(self.path, file=log)
        key = self.path.split("/")[-1]
        if key not in ("a" * 22, "b" * 22, "g" * 22):
            return self.send_error(404)
        if self.path.startswith("/embed/"):
            time.sleep(0.6)  # Keep media acquisition visible across a status refresh.
            entity = {
                "artists": [{"name": "West" if key.startswith("a") else "Ost",
                             "uri": f"spotify:artist:{key}"}],
                "audioPreview": {"url": f"https://p.scdn.co/mp3-preview/{key}"},
                "visualIdentity": {"image": [{"url": f"https://i.scdn.co/{key}"}]},
            }
            data = {"props": {"pageProps": {"state": {"data": {"entity": entity}}}}}
            body = f'<script id="__NEXT_DATA__">{json.dumps(data)}</script>'.encode()
        elif self.path.startswith("/mp3-preview/"):
            hz = 440 if key.startswith("a") else 880
            duration = 0.3 if key.startswith("g") else 12
            body = generate(f"sine=frequency={hz}:duration={duration}", "-f", "mp3")
        else:
            color = "red" if key.startswith("a") else "blue"
            body = generate(f"color={color}:s=300x300", "-frames:v", "1", "-f", "mjpeg")
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


with ThreadingHTTPServer(("127.0.0.1", 0), Media) as server:
    os.environ["CHART_RACE_SPOTIFY_TEST_PORT"] = str(server.server_port)
    threading.Thread(target=server.serve_forever, daemon=True).start()

    offset = Path("/jobs/clock-offset")

    if not offset.exists():
        offset.write_text("0")

    class Clock(datetime):
        @classmethod
        def now(cls, tz=None):
            return super().now(tz) + timedelta(seconds=int(offset.read_text()))

    jobs.datetime = Clock
    normal_timeout = jobs.timeout_seconds
    jobs.timeout_seconds = lambda: 2 if Path("/tmp/short-timeout").exists() else normal_timeout()
    runpy.run_path("server.py", run_name="__main__")
