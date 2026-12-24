#!/usr/bin/env bash
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${PORT:-8090}"

if [ ! -d "$REPO_ROOT/dist" ]; then
  echo "dist/ not found; building production bundle first..."
  bash "$REPO_ROOT/scripts/build-prod.sh"
fi

echo "==> Serving Playground production build at http://127.0.0.1:${PORT}/Playground/"
exec python3 - <<PY
import http.server
import mimetypes
import os
import socketserver
import urllib.parse

DIST = os.path.abspath("$REPO_ROOT/dist")
PREFIX = "/Playground"
PORT = int("$PORT")

mimetypes.add_type("application/wasm", ".wasm")
mimetypes.add_type("application/javascript", ".js")
mimetypes.add_type("image/svg+xml", ".svg")

class PlaygroundHandler(http.server.SimpleHTTPRequestHandler):
    def translate_path(self, path):
        parsed = urllib.parse.urlsplit(path).path
        if parsed == PREFIX:
            return os.path.join(DIST, "index.html")
        if parsed.startswith(PREFIX + "/"):
            rel = parsed[len(PREFIX) + 1:]
            candidate = os.path.normpath(os.path.join(DIST, rel))
            if not candidate.startswith(DIST):
                return os.path.join(DIST, "404.html")
            if os.path.isdir(candidate):
                idx = os.path.join(candidate, "index.html")
                if os.path.isfile(idx):
                    return idx
            if os.path.isfile(candidate):
                return candidate
            return os.path.join(DIST, "404.html")
        return os.path.join(DIST, "404.html")

    def do_GET(self):
        parsed = urllib.parse.urlsplit(self.path).path
        if parsed == "/" or parsed == PREFIX:
            self.send_response(302)
            self.send_header("Location", PREFIX + "/")
            self.end_headers()
            return
        if parsed.startswith(PREFIX + "/"):
            rel = parsed[len(PREFIX) + 1:]
            candidate = os.path.normpath(os.path.join(DIST, rel))
            if rel and not os.path.isfile(candidate) and not os.path.isdir(candidate):
                self.send_response(404)
                self.send_header("Content-Type", "text/html; charset=utf-8")
                with open(os.path.join(DIST, "404.html"), "rb") as f:
                    data = f.read()
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
        super().do_GET()

    def log_message(self, format, *args):
        pass

class ReuseServer(socketserver.ThreadingTCPServer):
    allow_reuse_address = True

with ReuseServer(("127.0.0.1", PORT), PlaygroundHandler) as httpd:
    httpd.serve_forever()
PY
