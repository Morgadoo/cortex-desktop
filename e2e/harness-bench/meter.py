#!/usr/bin/env python3
"""A metering proxy for benchmark runs, as the Harness Leaderboard's in-sandbox one.

Every harness under test talks to it as an OpenAI-compatible endpoint, at
http://<host>:<port>/t/<tag>/v1, where <tag> names the trial. It forwards each request to the
real gateway and:

- counts every request's tokens (input, cached, output) by tag, in --log (JSON lines), so cost
  is measured the same way for every harness, whatever the harness itself reports;
- sets the same reasoning effort on every call (--effort), as the leaderboard enforces it;
- refuses every call once the run's spend, at the leaderboard's prices, reaches --budget;
- keeps the gateway's key on this side: the containers get a placeholder key;
- smooths three differences of the gateway from plain OpenAI that would break some harnesses and
  not others: replies whose `content` is a list with thinking parts become a text `content` plus
  `reasoning_content`, and `reasoning_content`/`reasoning` on earlier assistant messages, which
  the gateway refuses, are dropped before sending, as are request fields it refuses (`store`...).

Standard library only. Usage:
  UPSTREAM=$OPENAI_BASE_URL UPSTREAM_KEY=$OPENAI_API_KEY \
    meter.py --port 18787 --log runs/meter.jsonl --effort high --budget 15 \
    --prices 0.15,0.03,0.50
"""

import argparse
import http.client
import http.server
import json
import os
import sys
import threading
import time
import urllib.parse

ARGS = None
LOCK = threading.Lock()
SPENT = [0.0]


def priced(usage):
    """US dollars for one usage block (Chat Completions' or Responses') at --prices (in, cached,
    out per million)."""
    p_in, p_cached, p_out = ARGS.prices
    prompt = usage.get("prompt_tokens") or usage.get("input_tokens") or 0
    details = usage.get("prompt_tokens_details") or usage.get("input_tokens_details") or {}
    cached = details.get("cached_tokens") or 0
    out = usage.get("completion_tokens") or usage.get("output_tokens") or 0
    return ((prompt - cached) * p_in + cached * p_cached + out * p_out) / 1e6, prompt, cached, out


def record(tag, model, usage, seconds, status, error=None):
    cost, prompt, cached, out = priced(usage or {})
    with LOCK:
        SPENT[0] += cost
        total = SPENT[0]
        with open(ARGS.log, "a") as f:
            f.write(json.dumps({
                "t": time.time(), "tag": tag, "model": model, "status": status,
                "input": prompt, "cached": cached, "output": out,
                "cost": round(cost, 8), "spent": round(total, 6), "s": round(seconds, 2),
                **({"error": error[:2000]} if error else {}),
            }) + "\n")


def split_content(content):
    """A list content with thinking parts -> (text, reasoning)."""
    text, thinking = [], []
    for part in content:
        if not isinstance(part, dict):
            continue
        kind = part.get("type")
        if kind == "text":
            text.append(part.get("text") or "")
        elif kind == "thinking":
            inner = part.get("thinking")
            if isinstance(inner, list):
                thinking.extend(p.get("text") or "" for p in inner if isinstance(p, dict))
            elif isinstance(inner, str):
                thinking.append(inner)
    return "".join(text), "".join(thinking)


def fix_message(msg):
    if isinstance(msg, dict) and isinstance(msg.get("content"), list):
        text, thinking = split_content(msg["content"])
        msg["content"] = text
        if thinking:
            msg["reasoning_content"] = msg.get("reasoning_content", "") + thinking
    return msg


def fix_responses_request(body):
    """The Responses API: earlier reasoning items are refused by the gateway, so they go."""
    if isinstance(body.get("input"), list):
        body["input"] = [i for i in body["input"]
                         if not (isinstance(i, dict) and i.get("type") == "reasoning")]
    if ARGS.effort:
        reasoning = body.get("reasoning") if isinstance(body.get("reasoning"), dict) else {}
        reasoning["effort"] = ARGS.effort
        body["reasoning"] = reasoning
    return body


# OpenAI request fields the gateway refuses outright ("Extra inputs are not permitted").
REFUSED_FIELDS = ("store", "prompt_cache_key", "safety_identifier", "metadata")


def fix_request(body):
    for name in REFUSED_FIELDS:
        body.pop(name, None)
    for m in body.get("messages", []):
        if m.get("role") == "assistant":
            m.pop("reasoning_content", None)
            m.pop("reasoning", None)
            m.pop("thinking_blocks", None)
            # An assistant turn with tool calls and an empty list content is refused too.
            if isinstance(m.get("content"), list) and not m["content"]:
                m["content"] = ""
    if ARGS.effort:
        body["reasoning_effort"] = ARGS.effort
        body.pop("reasoning", None)
        body.pop("thinking", None)
    if body.get("stream"):
        opts = body.setdefault("stream_options", {})
        opts["include_usage"] = True
    return body


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def do_GET(self):
        self.forward(None)

    def do_POST(self):
        n = int(self.headers.get("content-length") or 0)
        self.forward(self.rfile.read(n))

    def reply(self, code, payload):
        data = json.dumps(payload).encode()
        self.send_response(code)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def forward(self, raw):
        path = self.path
        tag = "untagged"
        if path.startswith("/t/"):
            _, _, tag, path = path.split("/", 3)
            path = "/" + path
        if path.startswith("/v1"):
            path = path[3:]
        body = None
        if raw:
            try:
                body = json.loads(raw)
            except ValueError:
                body = None
        responses = path.rstrip("/").endswith("/responses")
        chat = path.rstrip("/").endswith("/chat/completions") or responses
        if chat and SPENT[0] >= ARGS.budget:
            self.reply(429, {"error": {"message": "benchmark budget reached", "type": "budget"}})
            return
        if chat and isinstance(body, dict):
            body = fix_responses_request(body) if responses else fix_request(body)
            if ARGS.model_alias and body.get("model") in ARGS.model_alias:
                body["model"] = ARGS.model_alias[body["model"]]
            raw = json.dumps(body).encode()
        up = urllib.parse.urlsplit(ARGS.upstream)
        conn_cls = http.client.HTTPSConnection if up.scheme == "https" else http.client.HTTPConnection
        conn = conn_cls(up.netloc, timeout=900)
        headers = {
            "authorization": f"Bearer {ARGS.key}",
            "content-type": "application/json",
            "accept": self.headers.get("accept", "*/*"),
        }
        started = time.time()
        model = body.get("model") if isinstance(body, dict) else None
        try:
            conn.request(self.command, up.path.rstrip("/") + path, body=raw, headers=headers)
            resp = conn.getresponse()
        except Exception as e:  # noqa: BLE001 - any upstream failure is a 502 to the harness
            self.reply(502, {"error": {"message": f"upstream: {e}"}})
            return
        ctype = resp.getheader("content-type", "")
        if "text/event-stream" in ctype:
            self.stream(resp, tag, model, started)
            return
        data = resp.read()
        usage = None
        if chat and resp.status == 200:
            try:
                parsed = json.loads(data)
                for choice in parsed.get("choices") or []:
                    fix_message(choice.get("message"))
                usage = parsed.get("usage") or (parsed.get("response") or {}).get("usage")
                data = json.dumps(parsed).encode()
            except ValueError:
                pass
        if chat:
            error = None
            if resp.status >= 400:
                error = data.decode("utf-8", "replace")
                if ARGS.debug and raw:
                    with open(ARGS.log + ".bad", "ab") as f:
                        f.write(raw + b"\n")
            record(tag, model, usage, time.time() - started, resp.status, error)
        self.send_response(resp.status)
        self.send_header("content-type", ctype or "application/json")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def stream(self, resp, tag, model, started):
        self.send_response(resp.status)
        self.send_header("content-type", "text/event-stream")
        self.send_header("cache-control", "no-cache")
        self.send_header("connection", "close")
        self.end_headers()
        self.close_connection = True
        usage = None
        try:
            while True:
                line = resp.readline()
                if not line:
                    break
                text = line.decode("utf-8", "replace")
                if ARGS.debug:
                    with open(ARGS.log + ".sse", "a") as f:
                        f.write(text)
                if text.startswith("data:") and text[5:].strip() not in ("", "[DONE]"):
                    try:
                        chunk = json.loads(text[5:])
                        for choice in chunk.get("choices") or []:
                            delta = choice.get("delta") or {}
                            if isinstance(delta.get("content"), list):
                                t, th = split_content(delta["content"])
                                delta["content"] = t
                                if th:
                                    delta["reasoning_content"] = th
                        if chunk.get("usage"):
                            usage = chunk["usage"]
                        elif isinstance(chunk.get("response"), dict) and chunk["response"].get("usage"):
                            usage = chunk["response"]["usage"]
                        chunk.pop("p", None)
                        line = ("data: " + json.dumps(chunk) + "\n").encode()
                    except ValueError:
                        pass
                self.wfile.write(line)
                self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError):
            pass
        finally:
            record(tag, model, usage, time.time() - started, resp.status)


def main():
    global ARGS
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=18787)
    ap.add_argument("--bind", default="0.0.0.0")
    ap.add_argument("--log", required=True)
    ap.add_argument("--effort", default="")
    ap.add_argument("--debug", action="store_true", help="keep refused request bodies")
    ap.add_argument("--budget", type=float, default=15.0)
    ap.add_argument("--prices", default="0.15,0.03,0.50")
    ap.add_argument("--alias", action="append", default=[],
                    help="name=gateway-model, for a harness that wants its own model name")
    ARGS = ap.parse_args()
    ARGS.prices = [float(x) for x in ARGS.prices.split(",")]
    ARGS.upstream = os.environ["UPSTREAM"]
    ARGS.key = os.environ["UPSTREAM_KEY"]
    ARGS.model_alias = dict(a.split("=", 1) for a in ARGS.alias)
    if os.path.exists(ARGS.log):
        for line in open(ARGS.log):
            try:
                SPENT[0] = max(SPENT[0], json.loads(line).get("spent", 0.0))
            except ValueError:
                pass
    print(f"meter on :{ARGS.port}, spent so far ${SPENT[0]:.4f}, budget ${ARGS.budget}",
          file=sys.stderr, flush=True)
    http.server.ThreadingHTTPServer((ARGS.bind, ARGS.port), Handler).serve_forever()


if __name__ == "__main__":
    main()
