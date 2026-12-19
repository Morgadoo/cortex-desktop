#!/usr/bin/env python3
"""A stand-in for llama.cpp's llama-server, for the sidecar's tests.

Takes the same --host and --port, reads the key from LLAMA_API_KEY, answers GET /health,
wants the key on /v1/*, and exits with status 3 on POST /crash. With a file named `oom` beside
its --model, it fails to start as llama.cpp does when the graphics card is full, unless it was
told to stay off the card (--device none). A chat completion answers with llama-server's
`timings`, faster on a card (`--device Vulkan0`) than on the processor (`--device none`);
`--device Broken0` fails to start, as a card whose driver cannot load the model. Streaming
requests get a fixed answer instead of probe timings. It writes its arguments and the
LLAMA_* variables it was given to record.jsonl next to its --model (one JSON object per
start), so each test reads its own.
"""

import json
import os
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer


def arg(name, default=None):
    args = sys.argv[1:]
    return args[args.index(name) + 1] if name in args else default


KEY = os.environ.get("LLAMA_API_KEY", "")
DEVICE = arg("--device")
model = arg("--model")
if model:
    with open(os.path.join(os.path.dirname(model), "record.jsonl"), "a", encoding="utf-8") as f:
        env = {k: v for k, v in os.environ.items() if k.startswith("LLAMA_")}
        f.write(json.dumps({"pid": os.getpid(), "args": sys.argv[1:], "env": env}) + "\n")
if DEVICE == "Broken0":
    print("ggml_vulkan: device lost while loading the model", flush=True)
    sys.exit(1)


if model and os.path.exists(os.path.join(os.path.dirname(model), "oom")) and arg("--device") != "none":
    print("ggml_vulkan: Device memory allocation of size 3221225472 failed.", file=sys.stderr)
    print("ggml_vulkan: vk::Device::allocateMemory: ErrorOutOfDeviceMemory", file=sys.stderr)
    sys.exit(1)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self, status, body):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def authorised(self):
        return self.headers.get("authorization") == f"Bearer {KEY}"

    def do_GET(self):
        if self.path == "/health":
            self.reply(200, {"status": "ok"})
        elif self.path.startswith("/v1/"):
            if self.authorised():
                self.reply(200, {"object": "list", "data": [{"id": arg("--alias", "model")}]})
            else:
                self.reply(401, {"error": {"message": "Invalid API Key"}})
        else:
            self.reply(404, {})

    def do_POST(self):
        if self.path == "/crash":
            os._exit(3)
        if self.path == "/v1/chat/completions":
            if not self.authorised():
                return self.reply(401, {"error": {"message": "Invalid API Key"}})
            body = self.rfile.read(int(self.headers.get("content-length", "0")))
            if json.loads(body or b"{}").get("stream"):
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.end_headers()
                answer = {"role": "assistant", "content": "local-answer"}
                for delta, finish in [(answer, None), ({}, "stop")]:
                    chunk = {
                        "id": "chatcmpl-test", "object": "chat.completion.chunk",
                        "created": 1, "model": arg("--alias", "model"),
                        "choices": [{"index": 0, "delta": delta, "finish_reason": finish}],
                    }
                    self.wfile.write(f"data: {json.dumps(chunk)}\n\n".encode())
                return self.wfile.write(b"data: [DONE]\n\n")
            speed = 8.0 if DEVICE == "none" else 40.0
            return self.reply(200, {
                "choices": [{"message": {"role": "assistant", "content": "ok"}}],
                "usage": {"prompt_tokens": 512, "completion_tokens": 64},
                "timings": {"predicted_per_second": speed, "prompt_per_second": speed * 10},
            })
        self.reply(404, {})


print(f"fake-llama-server: listening on {arg('--host')}:{arg('--port')}", flush=True)
HTTPServer((arg("--host", "127.0.0.1"), int(arg("--port", "0"))), Handler).serve_forever()
