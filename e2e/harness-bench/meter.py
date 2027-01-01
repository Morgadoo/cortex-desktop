#!/usr/bin/env python3
"""A metering proxy for benchmark runs, as the Harness Leaderboard's in-sandbox one.

Every harness under test talks to it as an OpenAI-compatible endpoint, at
http://<host>:<port>/t/<tag>/v1, where <tag> names the trial. It forwards each request to the
real gateway and:

- counts every request's tokens (input, cached, output) by tag, in --log (JSON lines), so cost
  is measured the same way for every harness, whatever the harness itself reports;
- sets the same reasoning effort on every call (--effort), as the leaderboard enforces it;
- refuses every call once the run's spend, at the leaderboard's prices, reaches --budget;
- keeps the gateway's key on this side: the containers get a token of this run (METER_TOKEN),
  as the key or in the address (`<tag>~<token>`), and a request without it
  is refused, so the meter can listen on an address other machines see;
- smooths three differences of the gateway from plain OpenAI that would break some harnesses and
  not others: replies whose `content` is a list with thinking parts become a text `content` plus
  `reasoning_content`, and `reasoning_content`/`reasoning` on earlier assistant messages, which
  the gateway refuses, are dropped before sending, as are request fields it refuses (`store`...).

Two settings decide what model the harnesses are measured on (found in `harness-uplift-1`):
- `--effort default` removes every effort field. On the gateway measured, any effort value
  (`low`, `high`, `max`) cut the model's thinking to a few dozen tokens a call, and no field
  left it unbounded (10,000+ tokens on the same prompt): `--effort high` measures a model that
  barely thinks, whatever the harness asked for;
- `--keep-reasoning` sends the earlier reasoning back as a thinking part, the one form the
  gateway takes, so the model sees what it thought on earlier steps.
`--debug` also writes `<log>.sent`: what each harness itself sent (effort, max tokens, how many
earlier messages carried reasoning), without content.

Standard library only. Usage:
  METER_TOKEN=$(openssl rand -hex 16) UPSTREAM=$OPENAI_BASE_URL UPSTREAM_KEY=$OPENAI_API_KEY \
    meter.py --port 18787 --log runs/meter.jsonl --effort default --keep-reasoning --budget 15 \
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


def size(content):
    """Characters of a message's content, as text or as a list of parts."""
    if isinstance(content, str):
        return len(content)
    if isinstance(content, list):
        return sum(len(p.get("text") or "") if isinstance(p, dict) and p.get("type") == "text"
                   else len(json.dumps(p)) for p in content)
    return 0


def parts(body):
    """Where a request's input goes, in characters: the system prompt, the tool schemas, tool
    results, the thinking carried from earlier steps, the model's earlier words, its earlier
    tool calls, and what the user (or the harness in the user's place) said."""
    p = {"system": 0, "schemas": 0, "results": 0, "thinking": 0, "said": 0, "calls": 0, "user": 0}
    p["schemas"] = len(json.dumps(body.get("tools"))) if body.get("tools") else 0
    for m in body.get("messages") or []:
        if not isinstance(m, dict):
            continue
        role, content = m.get("role"), m.get("content")
        if role in ("system", "developer"):
            p["system"] += size(content)
        elif role == "tool":
            p["results"] += size(content)
        elif role == "assistant":
            thought = len(m.get("reasoning_content") or m.get("reasoning") or "")
            if isinstance(content, list):
                text, inside = split_content(content)
                p["said"] += len(text)
                thought += len(inside)
            else:
                p["said"] += size(content)
            p["thinking"] += thought
            p["calls"] += len(json.dumps(m["tool_calls"])) if m.get("tool_calls") else 0
        else:
            p["user"] += size(content)
    return p


def shape(body):
    """What a request looks like, without its content: messages, tools, the system prompt's size."""
    if not isinstance(body, dict):
        return {}
    msgs = body.get("messages") or body.get("input") or []
    system = next((m.get("content") for m in msgs if isinstance(m, dict) and m.get("role") == "system"), "")
    return {"msgs": len(msgs) if isinstance(msgs, list) else 1, "tools": len(body.get("tools") or []),
            "system_chars": len(system) if isinstance(system, str) else 0, "parts": parts(body)}


def record(tag, model, usage, seconds, status, error=None, form=None):
    cost, prompt, cached, out = priced(usage or {})
    with LOCK:
        SPENT[0] += cost
        total = SPENT[0]
        with open(ARGS.log, "a") as f:
            f.write(json.dumps({
                "t": time.time(), "tag": tag, "model": model, "status": status,
                "input": prompt, "cached": cached, "output": out,
                "cost": round(cost, 8), "spent": round(total, 6), "s": round(seconds, 2),
                "reasoning": ((usage or {}).get("completion_tokens_details") or {}).get("reasoning_tokens"),
                **({"error": error[:2000]} if error else {}),
                **(form or {}),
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
    # What the harness itself sent, before anything is changed: its effort and how many of
    # its earlier assistant messages carry their reasoning.
    if ARGS.debug:
        ms = [m for m in body.get("messages", []) if isinstance(m, dict) and m.get("role") == "assistant"]
        carried = sum(1 for m in ms if m.get("reasoning_content") or m.get("reasoning") or m.get("thinking_blocks")
                      or (isinstance(m.get("content"), list)
                          and any(isinstance(p, dict) and p.get("type") == "thinking" for p in m["content"])))
        def thought(m):
            parts = m["content"] if isinstance(m.get("content"), list) else []
            inside = sum(len(t.get("text") or "") for p in parts if isinstance(p, dict) and p.get("type") == "thinking"
                         for t in (p.get("thinking") if isinstance(p.get("thinking"), list) else [{"text": p.get("thinking")}])
                         if isinstance(t, dict))
            return inside + len(m.get("reasoning_content") or m.get("reasoning") or "")
        with open(ARGS.log + ".sent", "a") as f:
            f.write(json.dumps({"tools": len(body.get("tools") or []), "assistant": len(ms), "with_reasoning": carried,
                                "thinking_chars": sum(thought(m) for m in ms),
                                "effort": body.get("reasoning_effort"), "reasoning": body.get("reasoning"),
                                "thinking": body.get("thinking"), "max_tokens": body.get("max_tokens") or body.get("max_completion_tokens")}) + "\n")
    for name in REFUSED_FIELDS:
        body.pop(name, None)
    for m in body.get("messages", []):
        if m.get("role") == "assistant":
            thought = m.pop("reasoning_content", None) or m.pop("reasoning", None)
            m.pop("reasoning", None)
            m.pop("thinking_blocks", None)
            # The gateway refuses `reasoning_content` but takes its own form back: a list
            # content with a thinking part. Kept (--keep-reasoning), the model sees what it
            # thought on earlier steps, as with the leaderboard's provider.
            if ARGS.keep_reasoning and isinstance(thought, str) and thought.strip():
                text = m.get("content")
                if isinstance(text, str) or text is None:
                    parts = [{"type": "thinking", "thinking": [{"type": "text", "text": thought}]}]
                    if text:
                        parts.append({"type": "text", "text": text})
                    m["content"] = parts
            # An assistant turn with tool calls and an empty list content is refused too.
            if isinstance(m.get("content"), list) and not m["content"]:
                m["content"] = ""
    if ARGS.effort == "default":
        # The gateway's own default: no effort field at all (any value cuts its thinking).
        for name in ("reasoning_effort", "reasoning", "thinking"):
            body.pop(name, None)
    elif ARGS.effort:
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

    def allowed(self):
        token = os.environ.get("METER_TOKEN")
        if not token or self.headers.get("authorization", "") == f"Bearer {token}":
            return True
        # Or in the address, `/t/<tag>~<token>/v1`.
        if self.path.startswith("/t/") and self.path.split("/", 3)[2].partition("~")[2] == token:
            return True
        self.reply(401, {"error": {"message": "not this run's token", "type": "auth"}})
        return False

    def do_GET(self):
        if self.allowed():
            self.forward(None)

    def do_POST(self):
        n = int(self.headers.get("content-length") or 0)
        raw = self.rfile.read(n)
        if self.allowed():
            self.forward(raw)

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
            tag = tag.partition("~")[0]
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
            if ARGS.debug and not body.get("tools"):
                with open(ARGS.log + ".notools", "ab") as f:
                    f.write(raw[:4000] + b"\n")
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
        if chat and isinstance(body, dict) and body.get("stream"):
            self.early_stream(conn_cls, up, path, raw, headers, tag, model, started, shape(body))
            return
        try:
            conn.request(self.command, up.path.rstrip("/") + path, body=raw, headers=headers)
            resp = conn.getresponse()
        except Exception as e:  # noqa: BLE001 - any upstream failure is a 502 to the harness
            self.reply(502, {"error": {"message": f"upstream: {e}"}})
            return
        ctype = resp.getheader("content-type", "")
        if "text/event-stream" in ctype:
            self.stream(resp, tag, model, started, shape(body))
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
            record(tag, model, usage, time.time() - started, resp.status, error, shape(body))
        self.send_response(resp.status)
        self.send_header("content-type", ctype or "application/json")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def early_stream(self, conn_cls, up, path, raw, headers, tag, model, started, form):
        """A streamed call: the harness gets its headers at once and an SSE comment every 10 s
        until the gateway answers, so a slow first token (a queued model) never leaves the
        connection silent for a proxy or client to drop. The gateway's own failures (5xx, a rate
        limit, a dropped connection) are tried again here, up to 8 times, before the harness hears of one."""
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("cache-control", "no-cache")
        self.send_header("connection", "close")
        self.end_headers()
        self.close_connection = True
        waiting = threading.Event()
        gone = threading.Event()

        def beat():
            while not waiting.wait(10):
                try:
                    self.wfile.write(b": waiting for the model\n\n")
                    self.wfile.flush()
                except OSError:
                    gone.set()
                    return

        beater = threading.Thread(target=beat, daemon=True)
        beater.start()
        resp, error = None, None
        for attempt in range(8):
            if gone.is_set():
                break
            try:
                conn = conn_cls(up.netloc, timeout=900)
                conn.request("POST", up.path.rstrip("/") + path, body=raw, headers=headers)
                resp = conn.getresponse()
                if resp.status < 500 and resp.status != 429:
                    break
                error = resp.read().decode("utf-8", "replace")
            except Exception as e:  # noqa: BLE001 - tried again, then reported in the stream
                error = f"upstream: {e}"
            resp = None
            time.sleep(min(60, 5 * (attempt + 1)))
        waiting.set()
        beater.join()
        if gone.is_set():
            record(tag, model, None, time.time() - started, 499, "the harness hung up", form)
            return
        if resp is None or resp.status != 200:
            status = resp.status if resp is not None else 502
            error = resp.read().decode("utf-8", "replace") if resp is not None else error
            record(tag, model, None, time.time() - started, status, error, form)
            try:
                self.wfile.write(("data: " + json.dumps({"error": {"message": (error or "")[:2000],
                                                                   "code": status}}) + "\n\n").encode())
                self.wfile.flush()
            except OSError:
                pass
            return
        self.relay(resp, tag, model, started, form)

    def stream(self, resp, tag, model, started, form):
        self.send_response(resp.status)
        self.send_header("content-type", "text/event-stream")
        self.send_header("cache-control", "no-cache")
        self.send_header("connection", "close")
        self.end_headers()
        self.close_connection = True
        self.relay(resp, tag, model, started, form)

    def relay(self, resp, tag, model, started, form):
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
            record(tag, model, usage, time.time() - started, resp.status, form=form)


def main():
    global ARGS
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=18787)
    ap.add_argument("--bind", default="0.0.0.0")
    ap.add_argument("--log", required=True)
    ap.add_argument("--effort", default="")
    ap.add_argument("--keep-reasoning", action="store_true")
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
