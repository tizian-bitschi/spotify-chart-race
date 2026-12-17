from html import escape
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class Handler(BaseHTTPRequestHandler):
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
    ThreadingHTTPServer(("", 8000), Handler).serve_forever()
