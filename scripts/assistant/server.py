"""Loopback, synthetic fixture only. Never accept external traffic."""
import base64
import http.server
import struct
import os
import json
import time
from pathlib import Path

if os.environ.get("LAB_RUNNER") != "github-hosted" or os.environ.get("GITHUB_REPOSITORY") != "kiko-love/OxPin":
    raise RuntimeError("Only for the disposable public test guest")

class Fixture(http.server.BaseHTTPRequestHandler):
    def log_message(self,*args):
        pass

    def do_POST(self):
        req=json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path=="/v1/messages":
            assert self.headers.get("anthropic-version")=="2023-06-01"
            assert not req["stream"] and req["model"]=="fixture-vision"
            assert len(req["messages"])==1
            prompt,photo=req["messages"][0]["content"]
            assert "TASK-IMAGE" in prompt["text"] and photo["source"]["media_type"]=="image/png"
            img=base64.b64decode(photo["source"]["data"],validate=True)
            assert img.startswith(b"\x89PNG") and struct.unpack(">II",img[16:24])==(551,341)
            with Path("received.txt").open("a",encoding="utf-8") as log:
                print("vision",file=log)
            self.send_response(200)
            self.send_header("Content-Type","application/json")
            self.end_headers()
            self.wfile.write(b'{"content":[{"type":"text","text":"VISION-551"}],"usage":{"input_tokens":4,"output_tokens":8}}')
            return
        assert self.path=="/v1/chat/completions"
        assert req["model"]=="fixture" and req["stream"]
        assert not self.headers.get('Authorization')
        prompt=req["messages"][-1]["content"]
        assert isinstance(prompt,str) and "data:image" not in prompt
        if "TASK-ERROR" in prompt:
            with Path("received.txt").open("a",encoding="utf-8") as log:
                print("rejected",file=log)
            self.send_error(429,"Fixture error body must not be displayed")
            return
        if "TASK-SLOW" in prompt:
            label="slow"
            with Path("received.txt").open("a",encoding="utf-8") as log:
                print("started",file=log)
            time.sleep(9)
            answer="stale"
        elif "TASK-REVIEW" in prompt:
            assert "Report" in prompt or "report" in prompt
            label="action"
            answer="已完成 · REV-804"
        elif "Reply with OK." in prompt:
            label="probe"
            answer="OK"
        else:
            lines=json.loads(prompt.splitlines()[-1])
            assert len(lines)>=2 and isinstance(lines[0],str)
            label="translation"
            answer=json.dumps(["季度报告" if n==0 else "团队反馈" if n==1 else "任务进度" for n in range(len(lines))],ensure_ascii=False)
        with Path("received.txt").open("a",encoding="utf-8") as log:
            print(label,file=log)
        self.send_response(200)
        self.send_header("Content-Type","text/event-stream")
        self.end_headers()
        for char in answer:
            data={"choices":[{"delta":{"content":char}}]}
            buf=("data: "+json.dumps(data,ensure_ascii=False)+"\r\n\r\n").encode()
            self.wfile.write(buf[:5]); self.wfile.flush()
            self.wfile.write(buf[5:]); self.wfile.flush()
            time.sleep(0.01)
        self.wfile.write(b'data: {"usage":{"total_tokens":42}}\n\ndata: [DONE]\n\n')

http.server.ThreadingHTTPServer(("127.0.0.1",19383),Fixture).serve_forever()
