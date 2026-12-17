from html import escape
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from shutil import copyfileobj
from socketserver import ThreadingUnixStreamServer
from subprocess import CalledProcessError
from tempfile import TemporaryDirectory

from processing import build_charts
from upload import receive


class Handler(BaseHTTPRequestHandler):
    def address_string(self):
        return "unix"

    def do_GET(self):
        user = self.headers.get("Remote-User")
        if not user:
            return self.send_error(403)
        if self.path != "/":
            return self.send_error(404)

        template = Path(__file__).with_name("index.html").read_text(encoding="utf-8")
        body = template.replace("{{user}}", escape(user)).encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def problem(self, status, message):
        body = message.encode()
        self.send_response(status)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        if not self.headers.get("Remote-User"):
            return self.send_error(403)
        if self.path != "/charts":
            return self.send_error(404)
        if self.headers.get_content_type() != "application/zip":
            return self.send_error(415)
        length = self.headers.get("Content-Length", "")
        if not length.isdecimal() or len(length) > 18:
            return self.send_error(411)

        with TemporaryDirectory() as work:
            source = Path(work) / "history.zip"
            output = Path(work) / "Songcharts.zip"
            try:
                receive(self.rfile, int(length), source)
                build_charts(source, output)
            except ValueError as error:
                return self.problem(400, str(error))
            except CalledProcessError:
                return self.problem(422, "Keine Songcharts möglich. Wähle das unveränderte "
                                    "Spotify-ZIP mit deinem erweiterten Hörverlauf und "
                                    "Wiedergaben über 30 Sekunden.")
            except OSError:
                return self.problem(500, "Die Auswertung ist fehlgeschlagen. Versuche es später erneut.")
            self.send_response(200)
            self.send_header("Content-Type", "application/zip")
            self.send_header("Content-Disposition", f'attachment; filename="{output.name}"')
            self.send_header("Content-Length", str(output.stat().st_size))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            with output.open("rb") as archive:
                copyfileobj(archive, self.wfile)


if __name__ == "__main__":
    socket_path = Path("/run/charts/web.sock")
    socket_path.unlink(missing_ok=True)
    with ThreadingUnixStreamServer(str(socket_path), Handler) as server:
        socket_path.chmod(0o660)
        server.serve_forever()
