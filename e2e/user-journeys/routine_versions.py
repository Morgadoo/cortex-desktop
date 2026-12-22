"""R6.20a: two invocations in one chat, two report versions, two app launches. P0.1: each tells its
webhook, a receiver on this computer that redirects, once and with its own answer only."""
import json
import sys
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer

from common import Journey, connect, invoke, text_of, until

phase = sys.argv[2]
posts = []


class Receiver(BaseHTTPRequestHandler):
    def do_POST(self):
        size = int(self.headers.get("Content-Length") or 0)
        posts.append((self.path, json.loads(self.rfile.read(size) or b"null")))
        self.send_response(307)
        self.send_header("Location", "/elsewhere")
        self.send_header("Content-Length", "0")
        self.end_headers()

    do_GET = do_POST

    def log_message(self, *_):
        pass


receiver = HTTPServer(("127.0.0.1", 0), Receiver)
threading.Thread(target=receiver.serve_forever, daemon=True).start()
d = connect()
j = Journey(f"routine-versions-{phase}", sys.argv[1], d)
record = j.out / "routine-versions.json"
title = "Garden journal"
agent = {"id": "garden", "name": "Scout", "createdAt": "2026-12-17T08:00:00Z"}
task = {"id": "journal", "title": title, "agentId": agent["id"], "enabled": False,
        "prompt": "Summarise the garden notes.", "frequency": {"kind": "daily", "time": "08:00"},
        "createdAt": agent["createdAt"], "webhook": f"http://127.0.0.1:{receiver.server_port}/hook"}


def lookup(run, expected=None):
    return invoke(d, "list_run_outputs", {"agent": agent["id"], "task": task["id"],
                                          "run": run, "expected": expected})


def run_once(previous=None):
    invoke(d, "chat_save_agent", {"agent": agent})
    invoke(d, "chat_save_task", {"task": task})
    invoke(d, "chat_run_task", {"id": task["id"]})

    def finished():
        current = next(t for t in invoke(d, "chat_list_tasks") if t["id"] == task["id"])
        recent = current.get("runs", [])
        return recent and recent[-1].get("runId") != previous and recent[-1]

    end = until(finished, "the routine's own result", 30)
    assert end["status"] == "ok", end["status"]
    run = end["runId"]
    until(lambda: lookup(run)["kind"] == "recorded", "the published report", 15)
    result = lookup(run)
    start = result["invocation"]
    assert start["chatId"] == end["conversationId"]
    assert start["agentRun"]["runId"] == run and start["agentRun"]["agentName"] == agent["name"]
    assert start["effort"] == ("think" if previous else "fast") and start["place"] == "computer"
    assert start["model"] == "llamacpp/test-model"
    assert len(result["outputs"]) == 1 and result["outputs"][0]["report"]
    return result


def told(statuses):
    """The webhook got one POST per run, in order, and its redirect was not followed."""
    until(lambda: len(posts) >= len(statuses), "the webhook's notice", 30)
    assert [path for path, _ in posts] == ["/hook"] * len(statuses), posts
    assert [body["status"] for _, body in posts] == statuses, posts
    for _, body in posts:
        assert "Summarise the garden notes." not in json.dumps(body), body
        if body["status"] == "ok":
            assert body["answer"] and body["text"] == f"{title}: {body['answer']}", body


def open_report(name):
    js = d.execute_script
    js("document.querySelector('.sidebar [data-nav=library]').click()")
    until(lambda: js("return !!document.querySelector('.library-tabs [data-tab=artifacts]')"), "Library")
    js("document.querySelector('.library-tabs [data-tab=artifacts]').click()")
    until(lambda: title in text_of(d, ".library-body"), "the journal")
    js("""const item = [...document.querySelectorAll('.library-body *')]
          .find(e => !e.children.length && e.textContent.trim() === arguments[0]);
          (item.closest('button,a,[role=button],.library-item,.card') || item).click()""", title)
    until(lambda: js("return document.body.innerText.includes(arguments[0]) && document.body.innerText.includes('Summarise the garden notes.')", name), "the saved report")


@j.step("two invocations share a chat and report, not a version" if phase == "run" else
        "both versions resolve after restart and crossed links are refused")
def _():
    if phase == "run":
        first = run_once()
        open_report("Scout")
        task["replyIn"] = first["invocation"]["chatId"]
        agent.update(name="Gardener", think=True)
        second = run_once(first["invocation"]["agentRun"]["runId"])
        assert second["invocation"]["chatId"] == task["replyIn"]
        a, b = first["outputs"][0], second["outputs"][0]
        assert a["artifactId"] == b["artifactId"] and a["versionId"] != b["versionId"]
        record.write_text(json.dumps([first, second]), encoding="utf-8")
        told(["ok", "ok"])
        # A failed run says only that it failed.
        broken = {**task, "id": "broken", "title": "Broken run", "prompt": "PROMPT-MARKER [mock:fail]"}
        del broken["agentId"], broken["replyIn"]
        invoke(d, "chat_save_task", {"task": broken})
        invoke(d, "chat_run_task", {"id": broken["id"]})
        told(["ok", "ok", "failed"])
        assert posts[2][1]["answer"] == "" and "MARKER" not in json.dumps(posts[2][1]), posts[2]
        assert posts[2][1]["text"] == "Broken run: Your routine could not finish.", posts[2]
        return "Scout → Gardener, fast → think; 3 notices, 1 without an answer"
    first, second = json.loads(record.read_text(encoding="utf-8"))
    for saved in (first, second):
        output = saved["outputs"][0]
        pair = [output["artifactId"], output["versionId"]]
        run = saved["invocation"]["agentRun"]["runId"]
        assert lookup(run, pair) == saved
        other = second if saved is first else first
        assert lookup(other["invocation"]["agentRun"]["runId"], pair) == {"kind": "unavailable"}
    open_report("Gardener")
    return "2 exact matches, 2 refusals"


d.quit()
sys.exit(int(j.failed()))
