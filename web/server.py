import json
from html import escape
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from shutil import copyfileobj
from socketserver import ThreadingUnixStreamServer
from tempfile import TemporaryDirectory

from jobs import INPUT_ARCHIVE, ROOT, Jobs
from processing import SETTINGS, parse_views
from upload import UploadError, receive


class Handler(BaseHTTPRequestHandler):
    def address_string(self):
        return "unix"

    def do_GET(self):
        user = self.headers.get("Remote-User")
        if not user:
            return self.send_error(403)
        if self.path == "/":
            template = Path(__file__).with_name("index.html").read_text(encoding="utf-8")
            return self.send_text(200, template.replace("{{user}}", escape(user)), "text/html")
        if self.path == "/jobs":
            return self.send_json(jobs.personal(user))
        match self.path.split("/"):
            case ["", "jobs", key, *rest]:
                owned = jobs.find(user, key)
                if owned:
                    status, output = owned
                    if not rest:
                        return self.send_json(status)
                    if rest == ["download"] and status["state"] == "done":
                        return self.download(output)
        self.send_error(404)

    def download(self, output):
        with output.open("rb") as archive:
            self.send_response(200)
            self.send_header("Content-Type", "application/zip")
            self.send_header("Content-Disposition", f'attachment; filename="{output.name}"')
            self.send_header("Content-Length", str(output.stat().st_size))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            copyfileobj(archive, self.wfile)

    def send_json(self, data, status=200):
        self.send_text(status, json.dumps(data), "application/json", data["url"] if status == 202 else None)

    def send_text(self, status, message, content_type="text/plain", location=None):
        body = message.encode()
        self.send_response(status)
        if location:
            self.send_header("Location", location)
        self.send_header("Content-Type", f"{content_type}; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_DELETE(self):
        user = self.headers.get("Remote-User")
        if not user:
            return self.send_error(403)
        match self.path.split("/"):
            case ["", "jobs", key]:
                status = jobs.cancel(user, key)
                if status:
                    return self.send_json(status)
        self.send_error(404)

    def do_POST(self):
        user = self.headers.get("Remote-User")
        if not user:
            return self.send_error(403)
        path, _, query = self.path.partition("?")
        if path != "/charts":
            return self.send_error(404)
        if self.headers.get_content_type() != "application/zip":
            return self.send_error(415)

        with TemporaryDirectory(dir=ROOT) as work:
            try:
                parse_views(query)
                (Path(work) / SETTINGS).write_text(query, encoding="utf-8")
                receive(self.rfile, self.headers, Path(work) / INPUT_ARCHIVE)
                job = jobs.submit(user, Path(work))
            except UploadError as error:
                return self.send_text(error.status, str(error))
            except ValueError as error:
                return self.send_text(400, str(error))
            except OSError:
                return self.send_text(500, "Die Auswertung ist fehlgeschlagen. Versuche es später erneut.")
            self.send_json(job, 202)


if __name__ == "__main__":
    jobs = Jobs()
    socket_path = Path("/run/charts/web.sock")
    socket_path.unlink(missing_ok=True)
    with ThreadingUnixStreamServer(str(socket_path), Handler) as server:
        socket_path.chmod(0o660)
        server.serve_forever()
