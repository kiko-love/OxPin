"""Loopback-only synthetic SSE load, no inference or external requests."""
import http.server
import json
import os
from pathlib import Path
import time

if os.environ.get("LAB_RUNNER")!="github-hosted" or os.environ.get("GITHUB_REPOSITORY")!="kiko-love/OxPin":
    raise RuntimeError("Disposable runner required")

class Stream(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def token(self, text):
        msg={"choices":[{"delta":{"content":text}}]}
        self.wfile.write(("data: "+json.dumps(msg)+"\n\n").encode())
        self.wfile.flush()

    def do_POST(self):
        body=json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        assert body["stream"] and body["model"]=="fixture" and not self.headers.get("Authorization")
        index=1 if not Path("reply-1.start").exists() else 2
        key="reply-"+str(index)
        Path(key+".start").touch()
        self.send_response(200)
        self.send_header("Content-Type","text/event-stream")
        self.end_headers()
        start=time.monotonic()
        i=0
        while not Path(key+".stop").exists():
            if time.monotonic()-start>87:
                return
            self.token("工作计划，" if i%5 else "进展更新\n")
            i+=1
            time.sleep(.031)
        self.token("END-"+str(index))
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()
        Path(key+".end").touch()

http.server.HTTPServer(("127.0.0.1",19383),Stream).serve_forever()
