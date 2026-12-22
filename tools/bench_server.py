"""Serve dist/ compressed, as a static host would, and keep benchmark results.

    python3 tools/bench_server.py [port [megabits]]

Open http://localhost:8018/?bench in each browser. Results are printed and added
to bench/results.jsonl. With a second number, the game's code is sent no faster
than that many megabits a second, to time the load as on a slower line.
"""

import gzip
import sys
import time
from functools import lru_cache
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RESULTS = ROOT / "bench" / "results.jsonl"


@lru_cache(maxsize=8)
def zipped(path: str, _modified: float) -> bytes:
    return gzip.compress(Path(path).read_bytes(), 6)


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args):
        super().__init__(*args, directory=str(ROOT / "dist"))

    def do_GET(self):
        path = Path(self.translate_path(self.path))
        if path.suffix not in {".wasm", ".js"} or not path.is_file():
            return super().do_GET()
        body = zipped(str(path), path.stat().st_mtime)
        self.send_response(200)
        self.send_header("Content-Type", self.guess_type(str(path)))
        self.send_header("Content-Encoding", "gzip")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if not MEGABITS:
            return self.wfile.write(body)
        piece = 16_384
        for i in range(0, len(body), piece):
            time.sleep(piece * 8 / (MEGABITS * 1e6))
            self.wfile.write(body[i : i + piece])

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_POST(self):
        size = int(self.headers.get("Content-Length", 0))
        if self.path != "/report" or size > 100_000:
            return self.send_error(404)
        line = self.rfile.read(size).decode().replace("\n", " ")
        RESULTS.parent.mkdir(exist_ok=True)
        with RESULTS.open("a") as out:
            out.write(line + "\n")
        print(line, flush=True)
        self.send_response(204)
        self.end_headers()

    def log_message(self, *_):
        pass


port = int(sys.argv[1]) if len(sys.argv) > 1 else 8018
MEGABITS = float(sys.argv[2]) if len(sys.argv) > 2 else 0
print(f"http://localhost:{port}/?bench", flush=True)
ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
