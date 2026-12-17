from html import escape
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from socketserver import ThreadingUnixStreamServer


class Handler(BaseHTTPRequestHandler):
    def address_string(self):
        return 'unix'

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


if __name__ == "__main__":
    socket_path = Path("/run/charts/web.sock")
    socket_path.unlink(missing_ok=True)
    with ThreadingUnixStreamServer(str(socket_path), Handler) as server:
        socket_path.chmod(0o660)
        server.serve_forever()
