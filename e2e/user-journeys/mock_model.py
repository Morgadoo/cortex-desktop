"""A stand-in for a cloud model service, for the journeys that run in CI: an OpenAI-compatible
server on 127.0.0.1 that answers every request the same way, with no network and no cost.

    python3 mock_model.py PORT_FILE

It listens on a free port and writes that port to PORT_FILE once it accepts connections. The app
reaches it as the "OpenAI" service with a base URL pointing here (run.sh writes it into the test
profile), so the welcome's key check, the chat, the title and every other model call land here.

What it answers, decided by markers in the conversation so a journey can ask for a case:
- by default, a short streamed reply, REPLY below;
- `[mock:document]` in the last user message: a `canvas` tool call that writes a document, then,
  once the tool's result comes back, a one-line reply;
- `[mock:chart]` in the conversation: a `canvas` call with a one-file app, again and again until
  one is saved, like a model that repeats a failed save; then a one-line reply;
- `[mock:empty-chart]` in the last user message: a `canvas` call with the document in its title
  and no content, however often it is told;
- `[mock:game]` in the last user message: a `canvas` call with an app that captures the mouse
  after a click, then, once the tool's result comes back, a one-line reply;
- `[mock:repair]` in the last user message: a `canvas` call with an app that fails as it opens and a
  one-line reply; when the app says what is wrong with it, a call that repairs it and another line.
  `[mock:spoil]`: an app that opens, a change that breaks it when the app shows it, and nothing more;
- `[mock:try]` in the last user message: a `canvas` call with a small game, one that tries it with
  TRY_STEPS, and a one-line reply;
- `[mock:long]` in the last user message: a `canvas` call with a page of LONG_LINES lines, streamed
  over a few seconds, then a one-line reply;
- `[mock:script]` in the last user message: a script of SCRIPT_LINES lines in a code block of the
  message, with a line before and after it;
- `[mock:page]` in the last user message: a whole page in a code block of the message;
  `[mock:page-file]`: a `run_code` call that writes that page to the work folder, then a line that
  names the file. Either way, a one-line reply once the app says it kept the page;
- `[mock:export]` in the last user message: a `canvas` call with an app that gives files through
  download links, then a one-line reply.
- `[mock:save]` in the last user message: a `canvas` call with an app that counts in
  `localStorage` (with `[mock:other]`, a second app under another title), then a one-line reply;
  `[mock:change-save]` saves a new version of the last one;
- `[mock:sheet]` in the last user message: a `canvas` call with a budget whose total is a function
  that does not exist, one that corrects the cell when the result names it, and a one-line reply;
- `[mock:figures]` in the last user message: an answer with a wrong total. When the app has it checked,
  a program that adds it up, and then the correction that the program's words show;
- `[mock:diagram]` in the last user message: a reply with a two-step Mermaid diagram;
- `[mock:library]` in the last user message: a `search_library` call asking for that message, or for
  WORDS with `[mock:library WORDS]`, then, once the tool's result comes back, a one-line reply;
- `[mock:widget]` in the last user message: a `show` call with a bar chart (an answer widget),
  then, once the tool's result comes back, a one-line reply;
- `[mock:change-game]` in the last user message: the game of the last call changed, as its next
  version;
- `[mock:animation]` in the last user message: a `make_animation` call with a page, then, once the
  tool's result comes back, a one-line reply;
- `[mock:code]` in the last user message: a `run_code` call whose Python writes a file and a picture
  and prints what the run finds, then a one-line reply;
- `[mock:image]` asks for two images. With `[mock:reword]` it deliberately asks again with
  a different description after the first result, even if the app withdrew the tool;
- `[mock:fail]` anywhere in the request: HTTP 400 with an OpenAI-shaped error, which no client
  retries, so a routine's run fails at once;
- `[mock:spent MODEL]` in the last user message: that same 403, only for calls to MODEL, so
  another model answers the same message;
- `[mock:no-balance]` in the last user message: HTTP 403 "Insufficient account balance", as a
  gateway answers for an empty account;
- `[mock:drop N]` in the last user message: the first N streamed calls lose their connection with no
  answer, the next one answers after a silence of eight seconds. `[mock:busy N]`: the same with
  HTTP 429, so a journey can watch what the app says while it tries again. A second number is the
  silence in seconds, for a reply that must still be going later; each refusal after the first
  comes after it too, so there is time to act before the reply fails;
- `[mock:matrix]` in the last user message: a Mermaid flowchart whose nodes hold a matrix and a
  nested index, unquoted, as models write them;
- `[mock:later N]` in the last user message: the first streamed call is refused with HTTP 429 and
  `Retry-After: N`, the next one answers;
- `[mock:away N]` in the last user message: a plan with a finished step, then N calls whose connection
  is lost, then a one-line reply: a service that goes away while there is work done;
- `[mock:cut N]` in the last user message: the same plan, then N calls whose connection is lost
  after the first words of the reply, then the whole reply; `[mock:cut N S]`: with S seconds of
  silence between those words and the loss;
- `[mock:refuse N S]` in the last user message: the same plan, then N calls refused for good (HTTP
  400), then the reply, with S seconds of silence after its first words;
- `[mock:cost]`: an update_plan call reporting enough input tokens to stop a $1 turn, then
  a short text answer when the app includes the budget stop in the resumed conversation;
- `[mock:command]` in the last user message: a call to the offered tool that runs a shell
  command that writes a file (`echo ready > ready.txt`; a read-only one would run without asking), which asks for approval in "Asks before editing", then a one-line reply;
- `[mock:files WORD]` in the last user message: four `fs_write` calls, one per step, the last two to
  files with the same name in two folders, each saying WORD; then a one-line reply;
- `[mock:run COMMAND]` in the last user message: a call that runs COMMAND, then a one-line reply;
  with `[mock:fix COMMAND]` too, that one when the app says its check of the tests failed;
  `[mock:run on-computer: COMMAND]` asks for it to run on this computer;
- `[mock:each COMMAND ;; COMMAND]` in the last user message: one call for each command, in order,
  then the same reply;
- `[mock:change FOLDER ;; COMMAND ;; COMMAND]` in the last user message: a `request_capability` call
  for FOLDER, then one call for each command, then the same reply;
- `[mock:list]` in the last user message: a list with boxes to tick;
- `[mock:ask]` in the last user message: an `ask_user` call with two options, then a one-line reply;
- `[mock:delete FOLDER NAME...]` in the last user message: one `fs_delete` call for those files of
  FOLDER, then the same reply;
- `[mock:rename FOLDER N]` in the last user message: a `request_capability` call for FOLDER, one
  `fs_move` call that gives N files `i.txt` the name `sorted/i.md`, then the same reply;
- `[mock:work]` in the last user message: the twenty ordinary steps of WORK, one call each, then a
  one-line reply;
- `[mock:website URL]` in the last user message: a `browser_act` call with one click at URL, then a
  one-line reply;
- `[mock:letter]` in the last user message: a call that sends the email of LETTER, then a one-line
  reply; `[mock:letter after WORDS]` looks for WORDS in the library first;
- `[mock:open URL after WORDS]` in the last user message: looks for WORDS in the library, opens URL,
  then a one-line reply;
- `[mock:agent NAME]` in the last user message: a `message_agent` call that writes to the agent NAME,
  then a one-line reply;
- `[mock:half]` in the last user message: a sentence streamed at once and then silence, as when a
  model writes a line and then takes minutes over its next step.
- `[mock:slow]` in the last user message: a longer reply streamed over about forty-five seconds, so
  a journey sees a task working while another waits, or watches a run while it works (`live_runs.py`).

It serves the chat-completions route and the Responses route, since which one the client picks
depends on the model's catalog row, and an embeddings route of zero vectors. A local server whose address starts
with `/slow` answers its model list late. `GET /__mock/requests` lists what it was asked (path, model,
the last user message's first 200 characters and everything the request told the model), so a journey
can check what was sent, and that nothing was while Privado was on. Everything is in memory; it stops with its process."""
import hashlib
import json
import os
import re
import socket
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

REPLY = "Hello from the test model. This reply never left the test machine."
DOCUMENT_TITLE = "Packing list"
DOCUMENT = "# Packing list\n\n- Passport\n- Tickets\n- Charger\n"
DOCUMENT_REPLY = "I wrote the packing list as a document."
CHART = "<!doctype html><html><body><h1>Rainfall by month</h1></body></html>"
CHART_REPLY = "The rainfall chart is ready."
GAME_TITLE = "Look around"
# The smallest first-person game there is: a click captures the mouse, moving it turns, and the
# page says what it sees of both. It also tries what a hostile page would: a capture with no
# click, at once and again right after the Esc that released the mouse.
GAME = """<!doctype html><html><body style="margin:0;overflow:hidden;background:#123;color:#fff;font:16px system-ui;text-align:center">
<button id="play" style="display:block;margin:24px auto;width:220px;height:64px;font:inherit">Click to play</button>
<p id="state">free</p><p id="turn">turned 0</p><p id="refused">refused 0</p>
<script>
let turned = 0, refusals = 0;
const take = () => play.requestPointerLock().catch(() => {});
play.onclick = () => { play.blur(); take(); };
document.addEventListener('pointerlockchange', () => state.textContent = document.pointerLockElement ? 'captured' : 'free');
document.addEventListener('pointerlockerror', () => refused.textContent = 'refused ' + ++refusals);
document.addEventListener('mousemove', (e) => { if (document.pointerLockElement) turn.textContent = 'turned ' + (turned += Math.abs(e.movementX)); });
document.addEventListener('keydown', (e) => { if (e.code === 'Escape') setTimeout(take, 200); });
take();
</script></body></html>"""
GAME_REPLY = "The game is ready."
# What a model says once the app has shown it what it made, and it changes nothing.
LOOKED_REPLY = "I tried it and it is as you asked."
COUNTER = """<!doctype html><html><body><h1 id="count">Counter</h1><p>Clicks since it opened</p>
<button onclick="count.textContent = ++n">Add one</button><script>let n = 0; START</script></body></html>"""
STARTS, FAILS = "count.textContent = n;", "begin();"
COUNTER_REPLY = "The counter is ready."
REPAIRED_REPLY = "It failed as it opened, and I corrected it."
SPOILED_REPLY = "I changed how it starts."
STARS = """<!doctype html><html><head><style>
body { margin: 0; font: 20px sans-serif; background: #10243f; color: #fff; height: 1600px }
header { display: flex; gap: 24px; align-items: center; padding: 24px 32px; background: #1b3a63 }
h1 { margin: 0; flex: 1 } button { font: inherit; padding: 14px 28px; border: 0; border-radius: 10px; background: #ffc83d; color: #10243f }
#ship { position: absolute; top: 560px; left: 200px; width: 90px; height: 90px; border-radius: 20px; background: #57d9a3 }
#rules { position: absolute; top: 1400px; left: 32px }
</style></head><body><header><h1>Catch the stars</h1><label>Name <input id="name" style="font: inherit; padding: 10px"></label><span id="said">Ready</span><button id="start">Start</button></header>
<div id="ship"></div><button id="rules">Rules</button><script>
let x = 200, held = 0, points = 0;
start.onclick = () => { said.textContent = 'Playing'; start.textContent = 'Stop'; };
addEventListener('keydown', (e) => { if (e.key === 'd') held = 6; });
addEventListener('keyup', () => held = 0);
setInterval(() => { x = Math.min(1000, x + held); ship.style.left = x + 'px'; }, 16);
</script></body></html>"""
TRY_STEPS = [{"click": "Start"}, {"type": "Ana", "into": "Name"}, {"key": "d", "seconds": 2}, {"run": "return points"},
             {"click": "Rules"}, {"click": "Pause"}, {"press": "left"}, {"wait": 1}]
TRIED_REPLY = "The game starts and the ship moves."
LONG_LINES = 400
LONG = "\n".join(["<!doctype html><html><body><h1>Songs</h1><ol>"] + [f"<li>Song {n}</li>" for n in range(LONG_LINES - 2)] + ["</ol></body></html>"])
LONG_REPLY = "The list of songs is ready."
SCRIPT_LINES = 300
SCRIPT_REPLY = "Run it from the folder of the songs."
SCRIPT_TEXT = "Here is the script:\n\n```python\n" + "\n".join(f"play({n})  # song {n}" for n in range(1, SCRIPT_LINES + 1)) + f"\n```\n\n{SCRIPT_REPLY}"
# How the app begins when it has an answer checked (`steps/proof/question.txt`).
CHECK = "Before the answer below is handed over, question it."
FIGURES_WRONG = "The week cost 345 euros"
FIGURES_RIGHT = "The week cost 355 euros"
FIGURES_PRINTED = "all the days together: 355 euros"
FIGURES_REPLY = f"""| Day | Cost |
|---|---|
| Monday | 42 |
| Tuesday | 58 |
| Wednesday | 37 |
| Thursday | 61 |
| Friday | 49 |
| Saturday | 73 |
| Sunday | 35 |

{FIGURES_WRONG}."""
FIGURES_PROGRAM = "print('all the days together:', sum([42, 58, 37, 61, 49, 73, 35]), 'euros')"
PAGE_TITLE = "Trip costs"
# A small app of the size a person gets when a model writes it as text to copy.
PAGE = """<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Trip costs</title><style>
body { margin: 0; padding: 20px; font: 15px system-ui, sans-serif; color: #1c2430; background: #f6f7f9 }
table { border-collapse: collapse; width: 100%; background: #fff } td, th { padding: 6px 10px; border-bottom: 1px solid #e3e7ec; text-align: left }
input { width: 80px; font: inherit } output { display: block; margin: 14px 0; font-size: 22px; font-weight: 600 }
</style></head><body><h1>Trip costs</h1><output id="total">Total 0</output><table><tbody>
""" + "".join(f'<tr><td>Day {n}</td><td><label>Spent <input type="number" min="0" value="0" aria-label="Spent on day {n}"></label></td></tr>\n' for n in range(1, 25)) + """</tbody></table><script>
const inputs = [...document.querySelectorAll('input')];
const sum = () => { total.textContent = 'Total ' + inputs.reduce((all, one) => all + Number(one.value), 0); };
inputs.forEach((one) => one.addEventListener('input', sum));
</script></body></html>"""
PAGE_TEXT = f"Here is the page:\n\n```html\n{PAGE}\n```\n\nCopy it to a file and open it in a browser."
PAGE_FILE_REPLY = "The page is in trip.html."
# How a note of the app itself begins (`cortex_kernel::finish::NOTE`).
NOTE = "[Note from Cortex, the app you work in, not from the user]"
PAGE_KEPT = f"{NOTE} The page you "
PAGE_REPLY = "Write what each day cost and read the total at the top."
# An everyday app as models write it: `localStorage` with no guard around it.
SAVER_TITLE = "Counter"
SAVER = """<!doctype html><html><head><title>Counter</title></head><body style="font:16px system-ui;text-align:center">
<button id="add" style="margin:24px;width:220px;height:64px;font:inherit">Add one</button><p id="count"></p>
<script>
const count = () => Number(localStorage.getItem('count') || 0)
const show = () => { document.getElementById('count').textContent = 'count ' + count() }
document.getElementById('add').onclick = () => { localStorage.setItem('count', count() + 1); show() }
show()
</script></body></html>"""
SAVER_REPLY = "The counter is ready."
DIAGRAM_REPLY = "Here is the way."
DIAGRAM = DIAGRAM_REPLY + "\n\n```mermaid\nflowchart LR\n  A[Leave] --> B[Arrive]\n```\n"
# An app that gives the person files the way models write it (change `app-downloads`). It also
# tries on its own, with the focus pulled to itself, which must open nothing.
EXPORTER = r"""<!doctype html><html><head><title>Expenses</title></head><body style="font:16px system-ui;text-align:center">
<button id="export" style="margin:24px;width:220px;height:64px;font:inherit">Export CSV</button>
<p><a id="launcher" download="run.sh" href="data:text/plain,echo%20hello" style="display:inline-block;padding:20px">Get the script</a></p>
<script>
const button = document.getElementById('export')
function save() {
  const url = URL.createObjectURL(new Blob(['\uFEFFdate;amount\n2026-12-23;12.50\n'], { type: 'text/csv;charset=utf-8' }))
  const link = document.createElement('a')
  link.href = url
  link.download = 'expenses.csv'
  link.click()
  URL.revokeObjectURL(url)
}
button.addEventListener('click', save)
window.focus(); button.focus(); setTimeout(save, 300); setTimeout(save, 1500)
</script></body></html>"""
EXPORTER_REPLY = "The expenses app is ready."
SHEET = "Item,Cost\nTiles,€1200\nPaint,350\nTotal,=SOMA(B2:B3)\nBudget,\"=IF(B4>1500,\"\"Over\"\",\"\"Within\"\")\""
SHEET_REPLY = "The budget is ready."
COMMAND_REPLY = "The command ran."
RUN_REPLY = "I changed the files as asked."
ON_COMPUTER = "on-computer: "
COST_REPLY = "No changes needed: the request was for a review only."
COST_FOLLOW_UP = "What should I check before travelling?"
COST_TOOL = ("update_plan", {"steps": ["Review the request"]})
WIDGET = {"kind": "chart", "params": {"type": "bar", "title": "Sales", "labels": ["Jan", "Feb", "Mar"], "series": [{"name": "2026", "values": [10, 14, 9]}]}}
WIDGET_REPLY = "February sold the most."
LIBRARY_REPLY = "I looked in the library."
WEBSITE_REPLY = "I tried that on the website."
LETTER = {"to": "ana@example.org", "subject": "Garden hours", "body": "The garden opens at nine."}
LETTER_REPLY = "That is all for the letter."
OPEN_REPLY = "That is all about the page."
AGENT_REPLY = "I heard back from the other agent."
ANIMATION = {
    "engine": "html",
    "name": "Title",
    "source": """<!doctype html>
<style>h1 { font: 600 72px Inter; text-align: center; margin-top: 300px }</style>
<div id="root" data-composition-id="main" data-start="0" data-duration="2" data-width="1280" data-height="720" data-no-timeline>
  <h1 id="title" class="clip" data-start="0" data-duration="2" data-track-index="0">Rainfall by month</h1>
</div>
<script>
  document.getElementById('title').animate([{ opacity: 0 }, { opacity: 1 }], { duration: 1000, fill: 'both' }).pause();
</script>
""",
}
CODE = """import csv, os, sqlite3, ssl
print("total", sqlite3.connect(":memory:").execute("select 10 + 14").fetchone()[0])
print("folders", *sorted(os.listdir("/")))
print("run", *sorted(os.listdir("/run")))
csv.writer(open("sales.csv", "w")).writerows([["month", "total"], ["Jan", 10], ["Feb", 14]])
open("sales.svg", "w").write('<svg xmlns="http://www.w3.org/2000/svg" width="240" height="120">'
    '<rect x="40" y="50" width="60" height="50" fill="#5b8def"/><rect x="140" y="30" width="60" height="70" fill="#5b8def"/></svg>')
"""
CODE_REPLY = "The sales are in a file and a picture."
ANIMATION_REPLY = "The animation was not made."
FILES = ["beds.md", "tools.md", "north/notes.md", "south/notes.md"]
FILES_REPLY = "The garden notes are ready."
# Twenty steps of a small piece of work in a code task: read, write, try it, delete what was made on
# the way and commit. A name of None is the offered tool that runs a command.
WORK = [
    ("filesystem__fs_read", {"path": "notes.txt"}),
    (None, {"command": "ls"}),
    ("filesystem__fs_write", {"path": "sum.sh", "content": "echo $(( $1 + $2 ))\n"}),
    ("filesystem__fs_read", {"path": "sum.sh"}),
    ("filesystem__fs_write", {"path": "check.sh", "content": 'test "$(sh sum.sh 2 2)" = 4 && echo passed\n'}),
    (None, {"command": "sh check.sh"}),
    (None, {"command": "mkdir -p build"}),
    ("filesystem__fs_write", {"path": "build/out.txt", "content": "built\n"}),
    (None, {"command": "cat build/out.txt"}),
    ("run_code", {"language": "bash", "code": "sh sum.sh 3 4"}),
    ("filesystem__fs_write", {"path": "notes.txt", "content": "one\ntwo\nthree\nfour\n"}),
    (None, {"command": "grep -c four notes.txt"}),
    (None, {"command": "cp notes.txt copy.txt"}),
    ("terminal_start", {"command": "echo ready > ready.txt"}),
    (None, {"command": "rm -rf build"}),
    (None, {"command": "rm copy.txt"}),
    (None, {"command": "sh check.sh | tail -1"}),
    ("filesystem__fs_write", {"path": "sum.md", "content": "How to add two numbers.\n"}),
    ("filesystem__fs_read", {"path": "sum.md"}),
    (None, {"command": "git add sum.sh check.sh sum.md && git commit -qm 'Add a sum script'"}),
]
WORK_REPLY = "The sum script is ready and its check passes."
MODELS = ["test-model"]
# Between streamed pieces, so a reply is seen arriving rather than all at once.
PIECE_DELAY = 0.02
# 69 words, about forty-five seconds: a task works while another waits, and a run can be watched.
SLOW_REPLY = " ".join(["Counting slowly so you can watch this run from the app:"] + [f"step {n}." for n in range(1, 31)])
SLOW_DELAY = 0.65
HALF_REPLY = "Here is the plan. First we pitch the tent"
HALF_SILENCE = 120
# A shared thought: a wait before its first words, then slow enough to be read as it arrives.
THOUGHT = "First compare the dates. Then check the weather. Finally pick the quieter week."
THINK_REPLY = "The second week is the quieter one."
THINK_WAIT, THINK_DELAY = 6, 0.5
MATRIX_REPLY = "The steps:\n\n```mermaid\nflowchart LR\n  A[[0,1],[2,3]] --> B[m[i][j]]\n  B --> C{i < len(m)}\n```\n\nThat is all."
# `[mock:drop N]`: the first N calls for that message lose their connection without an answer, as
# when the service cannot be reached; `[mock:busy N]`: they are refused for asking too often. The
# next call is answered as usual, after a silence long enough to look at the page.
UNSTEADY = re.compile(r"\[mock:(drop|busy|later|away|cut|refuse) (\d+)(?: (\d+))?\]")
# How much of a reply `[mock:cut N]` and `[mock:refuse N S]` send at once: enough for its first words on either OpenAI route.
CUT_EVENTS = 5
UNSTEADY_SILENCE = 8
AWAY_TOOL = ("update_plan", {"steps": [{"text": "Sketch the garden", "status": "done"}, {"text": "Write the list of plants", "status": "in_progress"}]})
AWAY_REPLY = "The list of plants is ready."

requests_seen = []
lock = threading.Lock()
unsteady_calls = {}


def text_of(content):
    """A message's text, whether a string or a list of parts."""
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        return " ".join(text_of(p.get("text") or p.get("content") or "") if isinstance(p, dict) else str(p) for p in content)
    return ""


def last_user(body):
    """The last user message, in the chat-completions or the Responses shape."""
    items = body.get("messages") or body.get("input") or []
    if isinstance(items, str):
        return items
    for m in reversed(items):
        if isinstance(m, dict) and m.get("role") == "user" and not goes_on(m):
            return text_of(m.get("content"))
    return ""


def sent_text(body):
    """Everything a request told the model: instructions and messages, without the tools' schemas."""
    said = [body.get(k) for k in ("instructions", "system", "messages", "input")]
    return json.dumps([v for v in said if v], ensure_ascii=False)


def goes_on(message):
    """Whether this is what Continue asks for, not something the person wrote."""
    return text_of(message.get("content")) == "Continue."


def without_note(body):
    """The request without the app's own notes, with the one at its end apart, under `note`: this
    model answers the person. A note stays where it was given while a turn goes on."""
    items = body.get("messages") or body.get("input")
    if not isinstance(items, list) or not items:
        return body
    last = items[-1]
    for item in [m for m in items if isinstance(m, dict) and m.get("role") == "user"]:
        parts = item.get("content")
        parts = [{"type": "text", "text": parts}] if isinstance(parts, str) else parts or []
        notes = [p for p in parts if text_of([p]).startswith(NOTE)]
        if not notes:
            continue
        if item is last:
            body["note"] = text_of(notes)[len(NOTE):].strip()
        item["content"] = [p for p in parts if p not in notes]
        if not item["content"]:
            items.remove(item)
    return body


def image_digests(body):
    """Compare a preview to the submitted data URL without retaining its contents."""
    items = body.get('messages') or body.get('input') or []
    for item in reversed(items if isinstance(items, list) else []):
        if not isinstance(item, dict) or item.get('role') != 'user':
            continue
        for part in item.get('content') or []:
            if not isinstance(part, dict):
                continue
            image = part.get('image_url')
            url = image.get('url') if isinstance(image, dict) else image
            if isinstance(url, str) and url.startswith('data:image/'):
                yield hashlib.sha256(url.encode()).hexdigest()
        break


def tool_answered(body, call_id=None):
    """Whether the request carries a tool's result after the last user message."""
    items = body.get("messages") or body.get("input") or []
    if not isinstance(items, list):
        return False
    for m in reversed(items):
        if not isinstance(m, dict):
            continue
        if m.get("role") == "tool" or m.get("type") == "function_call_output":
            if call_id is None or (m.get("tool_call_id") or m.get("call_id")) == call_id:
                return True
        if m.get("role") == "user" and not goes_on(m):
            return False
    return False


def canvas_results(body):
    """The canvas calls the request carries a result for, and whether one of them was saved."""
    items = body.get("messages") or body.get("input") or []
    results = [text_of(m.get("content") or m.get("output") or "") for m in (items if isinstance(items, list) else [])
               if isinstance(m, dict) and str(m.get("tool_call_id") or m.get("call_id") or "").startswith("call_mock_canvas")
               and (m.get("role") == "tool" or m.get("type") == "function_call_output")]
    return len(results), any('"version"' in r for r in results)


def call_id_of(name, body):
    """The id of the tool call being answered with, new each time a case calls more than once."""
    if name == "canvas":
        return f"call_mock_canvas_{canvas_results(body)[0] + 1}"
    return "call_mock_reword" if name == "generate_image" and tool_answered(body) else "call_mock_1"


def answers(body):
    """How many tool results follow the last user message."""
    count = 0
    for m in reversed(body.get("messages") or body.get("input") or []):
        if m.get("role") == "user":
            break
        count += m.get("role") == "tool" or m.get("type") == "function_call_output"
    return count


def offers(body, name):
    for t in body.get("tools") or []:
        if t.get("name") == name or (t.get("function") or {}).get("name") == name:
            return True
    return False


def tool_params(t):
    """A tool's name and parameter names, in the chat-completions or the Responses shape."""
    fn = t.get("function") or t
    props = ((fn.get("parameters") or {}).get("properties") or {})
    return fn.get("name") or "", set(props)


def shell_tool(body):
    """The offered tool that runs one shell command and waits for it: it takes a `command`, and is
    not the one for background commands."""
    found = [name for name, params in map(tool_params, body.get("tools") or []) if "command" in params]
    found.sort(key=lambda n: ("start" in n or "background" in n, len(n)))
    return found[0] if found else None


def canvas_id(body):
    """The id of the artifact the last saved canvas call answered with."""
    items = body.get("messages") or body.get("input") or []
    found = [re.search(r'"id":\s*"([^"]+)"', text_of(m.get("content") or m.get("output") or "")) for m in items
             if isinstance(m, dict) and (m.get("role") == "tool" or m.get("type") == "function_call_output")]
    return next((m[1] for m in reversed(found) if m), "")


def counter(body, spoil):
    """The next step of `[mock:repair]` or `[mock:spoil]`, by the results since the person asked."""
    good, bad = STARTS, FAILS
    first, then = (good, bad) if spoil else (bad, good)
    step, shown = answers(body), body.get("note")
    if step == 0:
        return "tool", ("canvas", {"kind": "app", "title": "Counter", "content": COUNTER.replace("START", first)})
    if step == 1:
        return "text", COUNTER_REPLY
    if step == 2 and shown:
        return "tool", ("canvas", {"id": canvas_id(body), "edits": [{"op": "replace", "find": first, "with": then}]})
    if step == 3:
        return "text", SPOILED_REPLY if spoil else REPAIRED_REPLY
    return "text", LOOKED_REPLY


def scripted(body, raw):
    """The command of a `[mock:run …]` conversation to call now, or None. The app's note about a
    failed check goes with one request only, so the fix is called once."""
    asked = [m for m in map(text_of_user, body.get("messages") or body.get("input") or []) if "[mock:run " in m]
    if not asked or not body.get("stream"):
        return None
    command = lambda kind: (re.search(r"\[mock:" + kind + r" (.*?)\](?= \[mock:|\s|$)", asked[-1], re.S) or [None, None])[1]
    if f"{NOTE} The app ran the project's tests" in raw:
        return command("fix")
    return command("run") if asked[-1] == last_user(body) and not tool_answered(body) else None


def text_of_user(message):
    return text_of(message.get("content")) if isinstance(message, dict) and message.get("role") == "user" else ""


def checked(body):
    """What to answer when the app has an answer checked (`steps/proof.rs`): the request it quotes is
    not asked again."""
    if "[mock:figures]" not in last_user(body):
        return "text", '{"changes":[]}'
    if not tool_answered(body):
        return "tool", ("run_code", {"language": "python", "code": FIGURES_PROGRAM})
    change = {"find": FIGURES_WRONG, "with": FIGURES_RIGHT, "evidence": FIGURES_PRINTED}
    return "text", json.dumps({"changes": [change]})


def decide(body, raw):
    """What to answer: ("fail", None), ("tool", (name, args)) or ("text", reply)."""
    if last_user(body).startswith(CHECK):
        return checked(body)
    if "[mock:figures]" in last_user(body) and body.get("stream"):
        return "text", FIGURES_REPLY
    if body.get("stream") and "[mock:image]" in last_user(body):
        if tool_answered(body):
            if "[mock:reword]" in last_user(body):
                if tool_answered(body, "call_mock_reword"):
                    return "text", "Reworded image request finished."
                return "tool", ("generate_image", {"prompt": "A folded blue boat on a lake"})
            return "text", "Image request finished."
        if not offers(body, "generate_image"):
            return "text", "No image tool offered."
        return "tool", ("generate_image", {"prompt": "A blue paper boat", "count": 2})
    spent = re.search(r"\[mock:spent ([\w.-]+)\]", last_user(body))
    if spent and body.get("model") == spent[1]:
        return "no-balance", None
    if "[mock:no-balance]" in last_user(body):
        return "no-balance", None
    if "[mock:fail]" in raw:
        return "fail", None
    if "[mock:cost]" in raw and "budget ran out" in raw:
        if "Suggest three short follow-up messages" in last_user(body):
            return "text", COST_FOLLOW_UP
        return "text", COST_REPLY
    if "[mock:cost]" in last_user(body) and not tool_answered(body):
        return "tool", COST_TOOL
    if re.search(r"\[mock:(away|cut|refuse) ", last_user(body)) and body.get("stream"):
        return ("text", AWAY_REPLY) if tool_answered(body) else ("tool", AWAY_TOOL)
    if "[mock:command]" in last_user(body):
        name = shell_tool(body)
        if tool_answered(body) or not name:
            return "text", COMMAND_REPLY if name else "No command tool was offered."
        sys.stderr.write(f"mock-model: calling {name}\n")
        return "tool", (name, {"command": "echo ready > ready.txt"})
    if "[mock:matrix]" in last_user(body) and body.get("stream"):
        return "text", MATRIX_REPLY
    if "[mock:think]" in last_user(body) and body.get("stream"):
        return "think", THINK_REPLY
    files = re.search(r"\[mock:files (\w+)\]", last_user(body))
    if files and body.get("stream"):
        step = answers(body)
        if step == len(FILES):
            return "text", FILES_REPLY
        name = FILES[step]
        return "tool", ("filesystem__fs_write", {"path": name, "content": f"# {name}\n\nWritten by the {files[1]} run.\n"})
    # Before `[mock:run`, which is looked for in the whole chat.
    library = re.search(r"\[mock:library(?: (.*?))?\]", last_user(body))
    if library and body.get("stream"):
        words = library[1] or last_user(body).replace("[mock:library]", "").strip()
        return ("text", LIBRARY_REPLY) if tool_answered(body) else ("tool", ("search_library", {"query": words}))
    letter = re.search(r"\[mock:letter(?: after (.*?))?\]", last_user(body))
    if letter and body.get("stream"):
        steps = [("search_library", {"query": letter[1]})] if letter[1] else []
        steps.append(("mcp-post__send_email", LETTER))
        step = answers(body)
        return ("tool", steps[step]) if step < len(steps) else ("text", LETTER_REPLY)
    page = re.search(r"\[mock:open (\S+) after (.*?)\]", last_user(body))
    if page and body.get("stream"):
        steps = [("search_library", {"query": page[2]}), ("browser__fetch", {"url": page[1]})]
        step = answers(body)
        return ("tool", steps[step]) if step < len(steps) else ("text", OPEN_REPLY)
    agent = re.search(r"\[mock:agent (.+?)\]", last_user(body))
    if agent and body.get("stream"):
        call = ("message_agent", {"agent": agent[1], "message": "Which day suits you?"})
        return ("text", AGENT_REPLY) if tool_answered(body) else ("tool", call)
    website = re.search(r"\[mock:website (\S+?)\]", last_user(body))
    if website and body.get("stream"):
        call = ("browser_act", {"url": website[1], "steps": [{"click": "text=Save"}]})
        return ("text", WEBSITE_REPLY) if tool_answered(body) else ("tool", call)
    if "[mock:work]" in last_user(body) and body.get("stream"):
        step = answers(body)
        if step >= len(WORK):
            return "text", WORK_REPLY
        name, args = WORK[step]
        return "tool", (name or shell_tool(body), args)
    if "[mock:list]" in last_user(body) and body.get("stream"):
        return ("text", "A tua lista:\n\n- [ ] Leite\n- [x] Pão\n- [ ] Ovos")
    if "[mock:ask]" in last_user(body) and body.get("stream"):
        question = {"question": "Which week?", "options": ["This week", "Next week"]}
        return ("text", RUN_REPLY) if tool_answered(body) else ("tool", ("ask_user", question))
    delete = re.search(r"\[mock:delete (\S+) ([^\]]+)\]", last_user(body))
    if delete and body.get("stream"):
        paths = [f"{delete[1]}/{name}" for name in delete[2].split()]
        return ("tool", ("filesystem__fs_delete", {"paths": paths})) if answers(body) == 0 else ("text", RUN_REPLY)
    rename = re.search(r"\[mock:rename (\S+) (\d+)\]", last_user(body))
    if rename and body.get("stream"):
        folder, step = rename[1], answers(body)
        moves = [{"from": f"{folder}/{i}.txt", "to": f"{folder}/sorted/{i}.md"} for i in range(int(rename[2]))]
        steps = [("request_capability", {"folder": folder, "reason": "To sort the files you asked about."}), ("filesystem__fs_move", {"moves": moves})]
        return ("tool", steps[step]) if step < len(steps) else ("text", RUN_REPLY)
    change = re.search(r"\[mock:change (.*?)\]", last_user(body), re.S)
    if change and body.get("stream"):
        folder, *commands = [c.strip() for c in change[1].split(";;")]
        step = answers(body)
        if step == 0:
            return "tool", ("request_capability", {"folder": folder, "reason": "To tidy the files you asked about."})
        name = shell_tool(body)
        if step > len(commands):
            return "text", RUN_REPLY
        # Offered from the step after the yes.
        return ("tool", (name, {"command": commands[step - 1]})) if name else ("text", "No command tool was offered.")
    each = re.search(r"\[mock:each (.*?)\]", last_user(body), re.S)
    if each and body.get("stream"):
        commands = [c.strip() for c in each[1].split(";;")]
        step = answers(body)
        return ("tool", (shell_tool(body), {"command": commands[step]})) if step < len(commands) else ("text", RUN_REPLY)
    if script := scripted(body, raw):
        name = shell_tool(body)
        here = script.removeprefix(ON_COMPUTER)
        args = {"command": here} | ({"on_computer": True} if here != script else {})
        return ("tool", (name, args)) if name else ("text", "No command tool was offered.")
    if "[mock:run " in raw and "[mock:slow]" not in last_user(body):
        return "text", RUN_REPLY
    # Only what the person asked for is slow: the app's own note after it gets a short answer.
    if "[mock:slow]" in last_user(body) and not body.get("note"):
        return "slow", SLOW_REPLY
    if body.get("stream") and "[mock:half]" in last_user(body):
        return "half", HALF_REPLY
    if "[mock:document]" in last_user(body):
        if tool_answered(body):
            return "text", DOCUMENT_REPLY
        # A call to a tool that waits to be loaded still runs (chat/turn/deferred.rs), so the
        # canvas is called whether or not it went out with this request.
        args = {"kind": "document", "title": DOCUMENT_TITLE, "content": DOCUMENT}
        return "tool", ("canvas", args)
    if body.get("stream") and body.get("tools"):
        if "[mock:empty-chart]" in last_user(body):
            return "tool", ("canvas", {"kind": "app", "title": CHART})
        if "[mock:chart]" in raw:
            if canvas_results(body)[1]:
                return "text", CHART_REPLY
            return "tool", ("canvas", {"kind": "app", "title": "Rainfall", "content": CHART})
    if "[mock:code]" in last_user(body) and body.get("stream"):
        return ("text", CODE_REPLY) if tool_answered(body) else ("tool", ("run_code", {"language": "python", "code": CODE}))
    marker = re.search(r"\[mock:(repair|spoil)\]", last_user(body))
    if marker and body.get("stream"):
        return counter(body, marker[1] == "spoil")
    if "[mock:try]" in last_user(body) and body.get("stream"):
        if (step := answers(body)) == 0:
            return "tool", ("canvas", {"kind": "app", "title": "Catch the stars", "content": STARS})
        return ("tool", ("canvas", {"id": canvas_id(body), "try": TRY_STEPS})) if step == 1 else ("text", TRIED_REPLY)
    if "[mock:long]" in last_user(body) and body.get("stream"):
        return ("text", LONG_REPLY) if tool_answered(body) else ("tool", ("canvas", {"kind": "app", "title": "Songs", "content": LONG}))
    if "[mock:game]" in last_user(body) and body.get("stream"):
        return ("text", GAME_REPLY) if tool_answered(body) else ("tool", ("canvas", {"kind": "app", "title": GAME_TITLE, "content": GAME}))
    if "[mock:script]" in last_user(body):
        return "text", SCRIPT_TEXT
    if "[mock:page" in last_user(body) and PAGE_KEPT in raw:
        return "text", PAGE_REPLY
    if "[mock:page]" in last_user(body) and body.get("stream"):
        # Kept already: the app shows it what it made, and it changes nothing.
        return "text", LOOKED_REPLY if tool_answered(body) else PAGE_TEXT
    if "[mock:page-file]" in last_user(body) and body.get("stream"):
        code = f"open('trip.html', 'w').write({PAGE!r})"
        return ("text", PAGE_FILE_REPLY) if tool_answered(body) else ("tool", ("run_code", {"language": "python", "code": code}))
    if "[mock:change-game]" in last_user(body) and body.get("stream"):
        if tool_answered(body):
            return "text", GAME_REPLY
        # The canvas the last call saved, as its result names it. Only `id` and `content`, as
        # models often send a rewrite.
        saved = re.findall(r'\\?"id\\?":\s*\\?"([0-9a-f-]{36})', json.dumps([m for m in body.get("messages") or body.get("input") or [] if m.get("role") == "tool" or m.get("type") == "function_call_output"]))
        return "tool", ("canvas", {"id": saved[-1], "content": GAME.replace("Click to play", "Play again")})
    if "[mock:change-save]" in last_user(body) and body.get("stream"):
        if tool_answered(body):
            return "text", SAVER_REPLY
        saved = re.findall(r'\\?"id\\?":\s*\\?"([0-9a-f-]{36})', json.dumps([m for m in body.get("messages") or body.get("input") or [] if m.get("role") == "tool" or m.get("type") == "function_call_output"]))
        return "tool", ("canvas", {"id": saved[-1], "content": SAVER.replace("Add one", "Add 1")})
    if "[mock:sheet]" in last_user(body) and body.get("stream"):
        if not tool_answered(body):
            return "tool", ("canvas", {"kind": "sheet", "title": "Kitchen budget", "content": SHEET})
        results = json.dumps([m for m in body.get("messages") or body.get("input") or [] if m.get("role") == "tool" or m.get("type") == "function_call_output"])
        if answers(body) == 1 and "errors" in results:
            saved = re.findall(r'\\?"id\\?":\s*\\?"([0-9a-f-]{36})', results)
            return "tool", ("canvas", {"id": saved[-1], "edits": [{"op": "set_cells", "range": "B4", "values": [["=SUM(B2:B3)"]]}]})
        return "text", SHEET_REPLY
    if "[mock:diagram]" in last_user(body) and body.get("stream"):
        return "text", DIAGRAM
    if "[mock:export]" in last_user(body) and body.get("stream"):
        return ("text", EXPORTER_REPLY) if tool_answered(body) else ("tool", ("canvas", {"kind": "app", "title": "Expenses", "content": EXPORTER}))
    if "[mock:save]" in last_user(body) and body.get("stream"):
        title = "Other counter" if "[mock:other]" in last_user(body) else SAVER_TITLE
        return ("text", SAVER_REPLY) if tool_answered(body) else ("tool", ("canvas", {"kind": "app", "title": title, "content": SAVER}))
    if "[mock:animation]" in last_user(body) and body.get("stream"):
        return ("text", ANIMATION_REPLY) if tool_answered(body) else ("tool", ("make_animation", ANIMATION))
    if "[mock:widget]" in last_user(body):
        return ("text", WIDGET_REPLY) if tool_answered(body) else ("tool", ("show", WIDGET))
    return "text", REPLY


def pieces(text):
    words = text.split(" ")
    return [w + (" " if i < len(words) - 1 else "") for i, w in enumerate(words)]


def argument_pieces(arguments):
    """The arguments of a call as they arrive: a long call takes a few seconds, a short one comes whole."""
    size = max(len(arguments) // 40, 200)
    parts = [arguments[at:at + size] for at in range(0, len(arguments), size)] if len(arguments) > 5_000 else [arguments]
    for n, part in enumerate(parts):
        if n:
            time.sleep(0.1)
        yield part


def input_tokens(kind, value):
    # Only the cost fixture gets the large usage, on either OpenAI route.
    return 100_000 if kind == "tool" and value == COST_TOOL else 10


class Cut(Exception):
    """The connection of a `[mock:cut N]` reply is lost here."""


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    # The events left before the reply goes silent, for how long, and whether the connection is lost
    # then, for a `[mock:cut N]` or `[mock:refuse N S]` reply.
    left, silence, cut = None, 0, False

    def log_message(self, fmt, *args):  # noqa: N802 — the server's own name
        sys.stderr.write("mock-model: " + (fmt % args) + "\n")

    def send_json(self, status, value, headers=None):
        data = json.dumps(value).encode()
        self.send_response(status)
        for name, header in (headers or {}).items():
            self.send_header(name, header)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):  # noqa: N802
        path = self.path.split("?")[0].rstrip("/")
        if path == "/__mock/requests":
            with lock:
                return self.send_json(200, list(requests_seen))
        self.record("GET", path, {}, "")
        # A server under `/slow` takes its time to say what it serves, inside the app's two seconds.
        if path.startswith("/slow"):
            time.sleep(1.8)
        # A gateway's mixed list, with what cannot hold a chat among the rest.
        if path == "/many/v1/models":
            names = ["lab/zeta-chat", "lab/voxtral-mini", "whisper-1", "lab/text-embedding-small", "lab/gpt-5-mini",
                     "gpt-image-1", "lab/alpha-chat", "lab/transcribe-large"]
            return self.send_json(200, {"object": "list", "data": [{"id": m, "object": "model", "created": 0} for m in names]})
        if path.endswith("/models") or path.endswith("/api/tags"):
            return self.send_json(200, {"object": "list", "data": [{"id": m, "object": "model", "created": 0, "owned_by": "mock"} for m in MODELS]})
        return self.send_json(404, {"error": {"message": f"no route {path}", "type": "invalid_request_error"}})

    def do_POST(self):  # noqa: N802
        path = self.path.split("?")[0].rstrip("/")
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length).decode("utf-8", "replace")
        try:
            body = without_note(json.loads(raw)) if raw else {}
        except json.JSONDecodeError:
            body = {}
        self.record("POST", path, body, raw)
        if path.endswith("/images/generations"):
            if body.get("model") == "boat":
                pixel = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
                return self.send_json(200, {"created": 1, "data": [{"b64_json": pixel}]})
            status = 405 if body.get("model") == "disabled" else 404
            return self.send_json(status, {"error": {"message": "File Not Found", "type": "invalid_request_error"}})
        if path.endswith(("/chat/completions", "/responses")):
            try:
                return self.chat_completions(body, raw) if path.endswith("/chat/completions") else self.responses_api(body, raw)
            except Cut:
                self.close_connection = True
                return self.connection.shutdown(socket.SHUT_RDWR)
        if path.endswith("/embeddings"):
            inputs = body.get("input") or []
            inputs = [inputs] if isinstance(inputs, str) else inputs
            return self.send_json(200, {"object": "list", "model": body.get("model", ""), "data": [{"object": "embedding", "index": i, "embedding": [0.0] * 8} for i in range(len(inputs))], "usage": {"prompt_tokens": 1, "total_tokens": 1}})
        return self.send_json(404, {"error": {"message": f"no route {path}", "type": "invalid_request_error"}})

    def record(self, method, path, body, raw):
        with lock:
            requests_seen.append({"method": method, "path": path, "model": body.get("model"), "stream": bool(body.get("stream")), "user": last_user(body)[:200], "note": body.get("note", "")[:300], "sent": sent_text(body), "images": list(image_digests(body)), "at": time.time()})

    def unsteady(self, body):
        """Whether this call was one of the message's failures, and is over."""
        asked = UNSTEADY.search(last_user(body))
        if not asked or not body.get("stream"):
            return False
        if asked[1] == "later":
            with lock:
                seen = unsteady_calls[last_user(body)] = unsteady_calls.get(last_user(body), 0) + 1
            if seen > 1:
                return False
            self.close_connection = True
            self.send_json(429, {"error": {"message": "Rate limit reached for test-model.", "type": "rate_limit_error", "code": "rate_limit_exceeded"}}, {"Retry-After": asked[2]})
            return True
        planned = asked[1] in ("away", "cut", "refuse")
        if planned and not tool_answered(body):
            return False
        with lock:
            seen = unsteady_calls[last_user(body)] = unsteady_calls.get(last_user(body), 0) + 1
        if asked[1] in ("cut", "refuse"):
            fails = seen <= int(asked[2])
            if fails and asked[1] == "refuse":
                self.fail()
                return True
            if fails or asked[1] == "refuse":
                self.left, self.silence, self.cut = CUT_EVENTS, float(asked[3] or 0), fails
            return False
        if seen == int(asked[2]) + 1:
            time.sleep(float(asked[3] or (0 if planned else UNSTEADY_SILENCE)))
        elif 1 < seen <= int(asked[2]):
            time.sleep(float(asked[3] or 0))
        if seen > int(asked[2]):
            return False
        self.close_connection = True
        if asked[1] == "busy":
            self.send_json(429, {"error": {"message": "Rate limit reached for test-model.", "type": "rate_limit_error", "code": "rate_limit_exceeded"}})
        else:
            self.connection.shutdown(socket.SHUT_RDWR)
        return True

    def fail(self):
        self.send_json(400, {"error": {"message": "The test model refused this request on purpose.", "type": "invalid_request_error", "code": "mock_failure"}})

    # --- chat completions -------------------------------------------------------------------

    def chat_completions(self, body, raw):
        if self.unsteady(body):
            return None
        kind, value = decide(body, raw)
        if kind == "fail":
            return self.fail()
        if kind == "no-balance":
            return self.send_json(403, {"error": {"message": "Insufficient account balance", "type": "insufficient_balance"}})
        delay = SLOW_DELAY if kind == "slow" else PIECE_DELAY
        silence = HALF_SILENCE if kind == "half" else 0
        kind = "text" if kind in ("slow", "half") else kind
        model = body.get("model") or MODELS[0]
        tokens = input_tokens(kind, value)
        usage = {"prompt_tokens": tokens, "completion_tokens": 10, "total_tokens": tokens + 10}
        if not body.get("stream"):
            if kind == "tool":
                message = {"role": "assistant", "content": None, "tool_calls": [{"id": "call_mock_1", "type": "function", "function": {"name": value[0], "arguments": json.dumps(value[1])}}]}
                finish = "tool_calls"
            else:
                message = {"role": "assistant", "content": value}
                finish = "stop"
            return self.send_json(200, {"id": "chatcmpl-mock", "object": "chat.completion", "created": int(time.time()), "model": model, "choices": [{"index": 0, "message": message, "finish_reason": finish}], "usage": usage})
        self.start_stream()
        chunk = lambda delta, finish=None: {"id": "chatcmpl-mock", "object": "chat.completion.chunk", "created": int(time.time()), "model": model, "choices": [{"index": 0, "delta": delta, "finish_reason": finish}]}
        self.event(chunk({"role": "assistant", "content": ""}))
        if kind == "think":
            time.sleep(THINK_WAIT)
            for piece in pieces(THOUGHT):
                self.event(chunk({"reasoning_content": piece}))
                time.sleep(THINK_DELAY)
            kind = "text"
        if kind == "tool":
            name, args = value
            call_id = call_id_of(name, body)
            self.event(chunk({"tool_calls": [{"index": 0, "id": call_id, "type": "function", "function": {"name": name, "arguments": ""}}]}))
            for piece in argument_pieces(json.dumps(args)):
                self.event(chunk({"tool_calls": [{"index": 0, "function": {"arguments": piece}}]}))
            self.event(chunk({}, "tool_calls"))
        else:
            for piece in pieces(value):
                self.event(chunk({"content": piece}))
                time.sleep(delay)
            time.sleep(silence)
            self.event(chunk({}, "stop"))
        self.event({"id": "chatcmpl-mock", "object": "chat.completion.chunk", "created": int(time.time()), "model": model, "choices": [], "usage": usage})
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()
        self.close_connection = True

    # --- Responses ----------------------------------------------------------------------------

    def responses_api(self, body, raw):
        if self.unsteady(body):
            return None
        kind, value = decide(body, raw)
        if kind == "fail":
            return self.fail()
        if kind == "no-balance":
            return self.send_json(403, {"error": {"message": "Insufficient account balance", "type": "insufficient_balance"}})
        delay = SLOW_DELAY if kind == "slow" else PIECE_DELAY
        silence = HALF_SILENCE if kind == "half" else 0
        kind = "text" if kind in ("slow", "half") else kind
        model = body.get("model") or MODELS[0]
        if kind == "tool":
            name, args = value
            call_id = call_id_of(name, body)
            item = {"type": "function_call", "id": call_id.replace("call_", "fc_", 1), "call_id": call_id, "name": name, "arguments": json.dumps(args), "status": "completed"}
        else:
            item = {"type": "message", "id": "msg_mock_1", "status": "completed", "role": "assistant", "content": [{"type": "output_text", "text": value, "annotations": []}]}
        tokens = input_tokens(kind, value)
        usage = {"input_tokens": tokens, "input_tokens_details": {"cached_tokens": 0}, "output_tokens": 10, "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": tokens + 10}
        response = lambda status, output: {"id": "resp_mock", "object": "response", "created_at": int(time.time()), "status": status, "model": model, "output": output, "usage": usage if status == "completed" else None, "error": None, "incomplete_details": None, "instructions": None, "tools": [], "parallel_tool_calls": True, "tool_choice": "auto", "metadata": {}}
        if not body.get("stream"):
            return self.send_json(200, response("completed", [item]))
        self.start_stream()
        seq = iter(range(1_000_000))
        send = lambda kind_, extra: self.event({"type": kind_, "sequence_number": next(seq), **extra}, kind_)
        send("response.created", {"response": response("in_progress", [])})
        if kind == "think":
            time.sleep(THINK_WAIT)
            for piece in pieces(THOUGHT):
                send("response.reasoning_summary_text.delta", {"item_id": "rs_mock_1", "output_index": 0, "summary_index": 0, "delta": piece})
                time.sleep(THINK_DELAY)
            kind = "text"
        if kind == "tool":
            send("response.output_item.added", {"output_index": 0, "item": {**item, "arguments": "", "status": "in_progress"}})
            for piece in argument_pieces(item["arguments"]):
                send("response.function_call_arguments.delta", {"item_id": item["id"], "output_index": 0, "delta": piece})
            send("response.function_call_arguments.done", {"item_id": item["id"], "output_index": 0, "arguments": item["arguments"]})
            send("response.output_item.done", {"output_index": 0, "item": item})
        else:
            send("response.output_item.added", {"output_index": 0, "item": {**item, "status": "in_progress", "content": []}})
            send("response.content_part.added", {"item_id": item["id"], "output_index": 0, "content_index": 0, "part": {"type": "output_text", "text": "", "annotations": []}})
            for piece in pieces(value):
                send("response.output_text.delta", {"item_id": item["id"], "output_index": 0, "content_index": 0, "delta": piece})
                time.sleep(delay)
            time.sleep(silence)
            send("response.output_text.done", {"item_id": item["id"], "output_index": 0, "content_index": 0, "text": value})
            send("response.content_part.done", {"item_id": item["id"], "output_index": 0, "content_index": 0, "part": item["content"][0]})
            send("response.output_item.done", {"output_index": 0, "item": item})
        send("response.completed", {"response": response("completed", [item])})
        self.wfile.flush()
        self.close_connection = True

    # --- server-sent events -----------------------------------------------------------------

    def start_stream(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-cache")
        self.send_header("Connection", "close")
        if self.cut:
            # In chunks, so that a lost connection does not read as the end of the reply.
            self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()

    def event(self, value, name=None):
        head = f"event: {name}\n" if name else ""
        data = f"{head}data: {json.dumps(value)}\n\n".encode()
        if self.left == 0:
            self.left = None
            time.sleep(self.silence)
            if self.cut:
                raise Cut
        elif self.left:
            self.left -= 1
        if self.cut:
            data = b"%x\r\n%s\r\n" % (len(data), data)
        self.wfile.write(data)
        self.wfile.flush()


def main():
    port_file = sys.argv[1]
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.daemon_threads = True
    port = server.server_address[1]
    # The socket listens once the server is made; the port is written whole, so a reader that
    # finds the file can connect.
    with open(port_file + ".tmp", "w") as f:
        f.write(str(port))
    os.replace(port_file + ".tmp", port_file)
    server.serve_forever()


if __name__ == "__main__":
    main()
