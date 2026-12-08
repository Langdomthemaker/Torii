#!/usr/bin/env python3
"""Host half of the design loop (loopback only; the test VM reaches it as 10.0.2.2:8765).
GET  /cmd          -> next queued shell command for the VM agent (empty if none)
GET  /f/<name>     -> a file from the serve dir (binaries, configs to copy in)
POST /done/<id>    -> command output; written to out/<id>.txt
POST /shot/<name>  -> a PNG; saved to ~/.cache/torii-vm/preview/<name>.png and shown (preview.sh)
Queue a command: write it to queue/<id>.sh (run.sh does this)."""
import http.server, os, re, subprocess, sys
from pathlib import Path

DEV = Path.home() / ".cache/torii-vm/dev"
PREVIEW = Path.home() / ".cache/torii-vm/preview"
HERE = Path(__file__).resolve().parent
for d in ("srv", "queue", "out"):
    (DEV / d).mkdir(parents=True, exist_ok=True)
PREVIEW.mkdir(parents=True, exist_ok=True)
SAFE = re.compile(r"^[A-Za-z0-9._-]{1,80}$")


class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def reply(self, body=b"", code=200):
        self.send_response(code)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path == "/cmd":
            jobs = sorted((DEV / "queue").glob("*.sh"))
            if not jobs:
                return self.reply()
            job = jobs[0]
            body = f"__ID={job.stem}\n".encode() + job.read_bytes()
            job.unlink()
            return self.reply(body)
        name = self.path.removeprefix("/f/")
        if self.path.startswith("/f/") and SAFE.match(name) and (DEV / "srv" / name).is_file():
            return self.reply((DEV / "srv" / name).read_bytes())
        self.reply(b"not found", 404)

    def do_POST(self):
        kind, _, name = self.path.strip("/").partition("/")
        data = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if not SAFE.match(name):
            return self.reply(b"bad name", 400)
        if kind == "done":
            (DEV / "out" / f"{name}.txt").write_bytes(data)
        elif kind == "shot":
            png = PREVIEW / f"{name}.png"
            png.write_bytes(data)
            subprocess.Popen([str(HERE / "preview.sh"), str(png)])
        else:
            return self.reply(b"?", 404)
        self.reply(b"ok")


if __name__ == "__main__":
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 8765), H)
    print("torii dev host on 127.0.0.1:8765", file=sys.stderr)
    srv.serve_forever()
