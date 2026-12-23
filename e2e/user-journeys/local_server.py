#!/usr/bin/env python3
"""Stands where the app looks for `llama-server` (CORTEX_LLAMA_SERVER) and passes every request on to
one that is already running, keeping what the app asked, what came back and when.

The app starts its server again with each launch; with this in between, a model of several gigabytes
is loaded once for many launches, may run on another computer, and the journeys can read the
requests as they do from the test model.

    CORTEX_REAL_URL     the running server, e.g. http://127.0.0.1:8080
    CORTEX_REAL_KEY     its key, when it has one
    CORTEX_REAL_DEVICE  the line `--list-devices` answers with (none: only the processor)
    CORTEX_REAL_LOG     the file that gets one line as a request starts and one as it ends
"""
import http.client
import itertools
import json
import os
import pathlib
import select
import socket
import sys
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from mock_model import last_user, sent_text

UPSTREAM = urllib.parse.urlsplit(os.environ.get("CORTEX_REAL_URL", "http://127.0.0.1:8080"))
KEY = os.environ.get("CORTEX_REAL_KEY", "")
APP_KEY = os.environ.get("LLAMA_API_KEY", "")  # the app's, made for this launch
LOG = os.environ.get("CORTEX_REAL_LOG", "")
lock = threading.Lock()
numbers = itertools.count(1)


def write(record):
    if not LOG:
        return
    with lock, pathlib.Path(LOG).open("a", encoding="utf-8") as f:
        f.write(json.dumps(record, ensure_ascii=False) + "\n")


class Answer:
    """What a reply said, put together from its stream, with the moment each kind of part began."""

    def __init__(self, start):
        self.start, self.first = start, {}
        self.text, self.thinking, self.calls = "", "", {}
        self.usage = self.timings = self.finish = self.error = None

    def saw(self, kind):
        self.first.setdefault(kind, round(time.time() - self.start, 3))

    def take(self, chunk):
        self.usage = chunk.get("usage") or self.usage
        self.timings = chunk.get("timings") or self.timings
        self.error = chunk.get("error") or self.error
        for choice in chunk.get("choices") or []:
            self.finish = choice.get("finish_reason") or self.finish
            part = choice.get("delta") or choice.get("message") or {}
            if part.get("reasoning_content"):
                self.saw("thinking")
                self.thinking += part["reasoning_content"]
            if part.get("content"):
                self.saw("text")
                self.text += part["content"]
            for i, call in enumerate(part.get("tool_calls") or []):
                self.saw("call")
                said = self.calls.setdefault(call.get("index", i), {"name": "", "arguments": ""})
                function = call.get("function") or {}
                said["name"] += function.get("name") or ""
                said["arguments"] += function.get("arguments") or ""

    def record(self):
        return {"first": self.first, "text": self.text, "thinking": self.thinking, "calls": list(self.calls.values()),
                "finish": self.finish, "usage": self.usage, "timings": self.timings, "error": self.error}


def follow(client, upstream, over):
    """Ends the request at the real server as soon as the app lets go of it (Stop, or its own time
    limit), as it would with nothing in between: else the model goes on writing for nobody."""
    while not over.wait(0.2):
        try:
            if select.select([client], [], [], 0)[0] and not client.recv(1, socket.MSG_PEEK):
                over.left = True
                if upstream.sock:
                    upstream.sock.shutdown(socket.SHUT_RDWR)
                return
        except (OSError, ValueError):
            return


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"  # the end of a reply is the end of the connection

    def log_message(self, *_):
        pass

    def pass_on(self):
        if APP_KEY and self.path != "/health" and self.headers.get("Authorization") != f"Bearer {APP_KEY}":
            return self.send_error(401)
        start, number = time.time(), next(numbers)
        raw = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        try:
            body = json.loads(raw) if raw else {}
        except ValueError:
            body = {}
        asked = self.command == "POST"
        if asked:
            write({"pid": os.getpid(), "n": number, "at": start, "method": self.command, "path": self.path, "model": body.get("model"),
                   "stream": bool(body.get("stream")), "user": last_user(body)[:200], "sent": sent_text(body), "body": body})
        answer, status, over = Answer(start), 502, threading.Event()
        upstream = http.client.HTTPConnection(UPSTREAM.hostname, UPSTREAM.port or 80, timeout=1800)
        try:
            headers = {"Content-Type": self.headers.get("Content-Type") or "application/json"}
            if KEY:
                headers["Authorization"] = f"Bearer {KEY}"
            upstream.connect()
            threading.Thread(target=follow, args=(self.connection, upstream, over), daemon=True).start()
            upstream.request(self.command, UPSTREAM.path.rstrip("/") + self.path, raw or None, headers)
            reply = upstream.getresponse()
            status = reply.status
            self.send_response(status)
            self.send_header("Content-Type", reply.getheader("Content-Type") or "application/json")
            self.end_headers()
            streamed = "event-stream" in (reply.getheader("Content-Type") or "")
            whole = b""
            for line in iter(reply.readline, b""):
                self.wfile.write(line)
                if not streamed:
                    whole += line
                elif line.startswith(b"data: {"):
                    self.wfile.flush()
                    answer.take(json.loads(line[6:]))
            if whole and asked:
                answer.take(json.loads(whole))
        except (OSError, ValueError, http.client.HTTPException) as e:
            answer.error = answer.error or f"{type(e).__name__}: {e}"
        finally:
            over.set()
            upstream.close()
            if getattr(over, "left", False):
                status, answer.error = 499, "the app let go of it"
            if asked:
                write({"pid": os.getpid(), "n": number, "ended": time.time(), "seconds": round(time.time() - start, 3), "status": status, **answer.record()})

    do_GET = do_POST = pass_on


def main():
    if "--list-devices" in sys.argv:
        print("Available devices:\n  " + os.environ["CORTEX_REAL_DEVICE"] if os.environ.get("CORTEX_REAL_DEVICE") else "Available devices:")
        return
    if "--version" in sys.argv:
        print("version: a stand-in that passes requests on")
        return
    write({"pid": os.getpid(), "at": time.time(), "started": [a.rsplit("/", 1)[-1] for a in sys.argv[1:]]})
    port = int(sys.argv[sys.argv.index("--port") + 1])
    ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()


if __name__ == "__main__":
    main()
