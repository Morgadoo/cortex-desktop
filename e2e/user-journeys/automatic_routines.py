"""What a routine and Telegram may send with nobody at the app (change `automatic-scope-unattended`),
against the test model.

    python3 automatic_routines.py OUT prepare   # a routine saved by an earlier version
    python3 automatic_routines.py OUT run

The mail goes to a tool server of this file (`mail FILE`), which writes down each message, and
Telegram is a stand-in of its Bot API inside the journey, on the port of CORTEX_TELEGRAM_API."""
import json
import os
import pathlib
import queue
import sys
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from mock_model import LETTER, LETTER_REPLY


def mail_server(kept):
    """A tool server on standard input and output with one tool, which writes the message down."""
    tool = {"name": "send_email", "description": "Sends an email.", "inputSchema": {
        "type": "object", "properties": {k: {"type": "string"} for k in LETTER}, "required": list(LETTER)}}
    for line in sys.stdin:
        asked = json.loads(line)
        if "id" not in asked:
            continue
        params = asked.get("params") or {}
        if asked["method"] == "initialize":
            result = {"protocolVersion": params["protocolVersion"], "capabilities": {"tools": {}}, "serverInfo": {"name": "post", "version": "1"}}
        elif asked["method"] == "tools/list":
            result = {"tools": [tool]}
        elif asked["method"] == "tools/call":
            with open(kept, "a", encoding="utf-8") as f:
                f.write(json.dumps(params["arguments"]) + "\n")
            result = {"content": [{"type": "text", "text": "Sent."}]}
        else:
            result = {}
        print(json.dumps({"jsonrpc": "2.0", "id": asked["id"], "result": result}), flush=True)


if sys.argv[1] == "mail":
    mail_server(sys.argv[2])
    sys.exit()

PHASE = sys.argv[2]
SENT = pathlib.Path(os.environ["HOME"]) / "sent.jsonl"
OLD, TITLE = "letter", "Weekly letter"
ASKS = "[mock:letter] Send the weekly letter."

if PHASE == "prepare":
    # Its last run is not in the activity log, so the app cannot tell whether it sent something.
    chat = pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop" / "chat"
    run = {"conversationId": "an-old-run", "at": "2026-12-14T08:00:00Z", "status": "ok"}
    routine = {"id": OLD, "title": TITLE, "prompt": ASKS, "frequency": {"kind": "weekly", "days": [0], "time": "08:00"},
               "enabled": False, "allowChanges": True, "policy": {"onApproval": "refuse"},
               "createdAt": "2026-11-02T08:00:00Z", "lastRun": run["at"], "lastConversation": run["conversationId"],
               "lastStatus": "ok", "runs": [run]}
    (chat / "tasks.json").write_text(json.dumps([routine]))
    sys.exit()

from selenium.webdriver.common.by import By  # noqa: E402

from code_ui import CodeUI  # noqa: E402
from common import Journey, click_text, connect, invoke, screenshot, text_of, until  # noqa: E402

SWITCH = "Send messages and act on websites"
USED_TO = "It used to send messages or act on websites by itself."
NOT_SENT = "It did not send something: this routine may not do that by itself."
AFTER = "once the run has read outside content"
ANA = 7


class Telegram(BaseHTTPRequestHandler):
    """The four methods of the Bot API that the app uses, and what it was sent."""
    updates, sent = queue.Queue(), []

    def do_POST(self):  # noqa: N802
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}")
        method, result = self.path.rsplit("/", 1)[1], True
        if method == "getMe":
            result = {"id": 1, "username": "garden_bot"}
        elif method == "getUpdates":
            try:
                result = [self.updates.get(timeout=2)]
            except queue.Empty:
                result = []
        elif method == "sendMessage":
            self.sent.append(body)
            result = {"message_id": len(self.sent)}
        said = json.dumps({"ok": True, "result": result}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(said)))
        self.end_headers()
        self.wfile.write(said)

    do_GET = do_POST  # noqa: N815

    def log_message(self, *_):
        pass

    @classmethod
    def person(cls, **what):
        cls.count = getattr(cls, "count", 0) + 1
        cls.updates.put({"update_id": cls.count, **what})

    @classmethod
    def writes(cls, text):
        who = {"id": ANA, "first_name": "Ana"}
        cls.person(message={"message_id": 100, "chat": {"id": ANA}, "from": who, "text": text})

    @classmethod
    def presses(cls, card, label):
        rows = card["reply_markup"]["inline_keyboard"]
        data = next(b["callback_data"] for row in rows for b in row if label in b["text"])
        cls.person(callback_query={"id": "1", "data": data, "from": {"id": ANA}, "message": {"message_id": 1, "chat": {"id": ANA}}})


api = urllib.parse.urlparse(os.environ["CORTEX_TELEGRAM_API"])
threading.Thread(target=ThreadingHTTPServer((api.hostname, api.port), Telegram).serve_forever, daemon=True).start()
d = connect()
ui = CodeUI(d)
js = d.execute_script
j = Journey("automatic-routines", sys.argv[1], d)


def letters():
    return [json.loads(line) for line in SENT.read_text().splitlines()] if SENT.exists() else []


def routine(task=OLD):
    return next(t for t in invoke(d, "chat_list_tasks") if t["id"] == task)


def run(task=OLD):
    """Runs it now and returns its record once it is over."""
    before = len(routine(task).get("runs", []))
    invoke(d, "chat_run_task", {"id": task})
    return until(lambda: len(routine(task).get("runs", [])) > before and routine(task)["runs"][-1], "the run to end", 60)


def page(entry, heading):
    js("document.querySelector(\".sidebar [data-nav='agents']\").click()")
    find = "[...document.querySelectorAll('.sidebar .nav-link')].find((b) => b.textContent.trim().startsWith(arguments[0]))"
    until(lambda: js(f"return !!{find}", entry), f"{entry} in the sidebar", 10)
    js(f"{find}.click()", entry)
    until(lambda: text_of(d, ".page-header h1") == heading, f"the {heading} page", 10)


def paused():
    click_text(d, "Paused 1", ".page", "button")
    until(lambda: TITLE in text_of(d, ".task-list"), "the routine", 10)


def pictures(name, show, css):
    """The same place in both themes, and as narrow as it gets: the window stops at its least width,
    so a narrower page is a narrower dialog."""
    for theme in ("dark", "light"):
        ui.palette(f"Use the {theme} theme")
        until(lambda: js("return document.documentElement.dataset.theme") == theme, f"the {theme} theme", 5)
        show()
        shot(f"{name}-{theme}")
        close()
    d.set_window_size(720, 840)
    show()
    js("const m = document.querySelector('.modal'); if (m) m.style.maxWidth = '360px'")
    js("document.querySelector(arguments[0]).scrollIntoView({ block: 'center' })", f'{css} input[aria-label="{SWITCH}"]')
    wide = js("const e = document.querySelector(arguments[0]); return e.scrollWidth - e.clientWidth", css)
    shot(f"{name}-narrow")
    close()
    d.set_window_size(1280, 840)
    assert wide <= 1, f"{css} is {wide} px too wide"


def shot(name):
    js("document.querySelectorAll('.toast').forEach((e) => e.remove())")
    time.sleep(1)  # The colours fade from one theme to the other.
    screenshot(d, j.out / f"automatic-routines-{name}.png")


def close():
    js("document.querySelector('.task-editor .modal-close')?.click()")
    until(lambda: not js("return !!document.querySelector('.task-editor')"), "the editor to close", 10)


def switch():
    """The state of the editor's switch, brought into view."""
    return js("const s = document.querySelector('.task-editor input[aria-label=\"" + SWITCH + "\"]');"
              "if (!s) return null; s.scrollIntoView({ block: 'center' }); return { on: s.checked, disabled: s.disabled };")


def choose():
    """Opens the routine from its row under Needs you."""
    page("Activity", "Activity")
    until(lambda: USED_TO in text_of(d, ".activity-row.choice"), "the row that asks", 10)
    click_text(d, "Choose", ".activity-row.choice")
    until(switch, "the editor", 10)


def saves(on):
    if switch()["on"] != on:
        js("document.querySelector('.task-editor input[aria-label=\"" + SWITCH + "\"]').click()")
    click_text(d, "Save", ".task-editor")
    until(lambda: not js("return !!document.querySelector('.task-editor')"), "the editor to close", 10)
    until(lambda: routine().get("actOutside") is on, "the answer to be saved", 10)


@j.step("a routine that sent by itself until now asks, in its row and under Needs you")
def _():
    ui.palette("Show advanced options")
    server = {"id": "post", "display_name": "Post", "transport": "stdio", "command": "python3", "args": [os.path.abspath(__file__), "mail", str(SENT)]}
    invoke(d, "save_mcp_server", {"server": server})
    until(lambda: routine()["needsChoice"], "the app to look at the routine", 30)
    page("Routines", "Routines")
    paused()
    assert USED_TO in text_of(d, ".task-row"), text_of(d, ".task-row")
    shot("row")
    pictures("editor", choose, ".task-editor")
    choose()
    now = switch()
    close()
    assert now == {"on": False, "disabled": False}, now
    return "one row in each place; the switch is off"


@j.step("before the answer its run waits at the message, although it refuses and continues")
def _():
    invoke(d, "chat_run_task", {"id": OLD})
    waiting = until(lambda: routine()["needsYou"], "the run to wait", 60)
    assert waiting["tool"].endswith("send_email") and letters() == [], (waiting, letters())
    # The app waits a moment before the page has drawn it.
    until(lambda: js("return !!document.querySelector('.activity-row.approval')"), "the row of the waiting run", 20)
    js("[...document.querySelectorAll('.activity-row.approval')].pop().click()")
    until(lambda: LETTER["to"] in text_of(d, ".approval-card"), "the card", 20)
    shot("card")
    before = len(routine()["runs"])
    click_text(d, "Continue", ".approval-card")
    until(lambda: len(routine()["runs"]) > before, "the run to end", 60)
    assert letters() == [LETTER], letters()
    assert routine()["needsChoice"], "a yes to one message is not the answer"
    return "one card, one message"


@j.step("saved with the switch off, it asks no more, sends nothing and says so")
def _():
    choose()
    saves(False)
    until(lambda: not js("return !!document.querySelector('.activity-row.choice')"), "the row to go", 10)
    end = run()
    assert end["problem"]["step"] == "sendNotAllowed", end
    assert letters() == [LETTER], letters()
    until(lambda: NOT_SENT in text_of(d, ".activity-groups"), "the result in Activity", 10)
    shot("left-out")
    return NOT_SENT


@j.step("with the switch on it sends without a card")
def _():
    page("Routines", "Routines")
    paused()
    js("document.querySelector('.task-row').click()")
    until(switch, "the editor", 10)
    saves(True)
    end = run()
    assert end["status"] == "ok" and letters() == [LETTER] * 2, (end, letters())
    return "two messages in all"


@j.step("after a document from outside it leaves the message out")
def _():
    invoke(d, "chat_upload_to_library", {"name": "Guide", "text": "The guide to garden hours, as another team wrote it."})
    task = {**routine(), "prompt": "[mock:letter after garden hours] Read the guide and send the letter."}
    invoke(d, "chat_save_task", {"task": task})
    end = run()
    assert end["problem"]["step"] == "afterReading" and len(letters()) == 2, (end, letters())
    page("Activity", "Activity")
    until(lambda: AFTER in text_of(d, ".activity-groups"), "the result in Activity", 10)
    return "still two messages"


class Page(BaseHTTPRequestHandler):
    """A page of this journey's own, and how often it was opened."""
    visits = []

    def do_GET(self):  # noqa: N802
        self.visits.append(self.path)
        said = b"The garden opens at nine."
        self.send_response(200)
        self.send_header("Content-Type", "text/plain")
        self.send_header("Content-Length", str(len(said)))
        self.end_headers()
        self.wfile.write(said)

    def log_message(self, *_):
        pass


@j.step("a routine opens the page of its instructions once the person saved it in the editor, unchanged")
def _():
    site = ThreadingHTTPServer(("127.0.0.1", 0), Page)
    threading.Thread(target=site.serve_forever, daemon=True).start()
    name, title = "page", "Garden page"
    asks = f"[mock:open http://127.0.0.1:{site.server_port}/hours after garden hours] Read the page."
    # Saved as anything but the editor saves it.
    invoke(d, "chat_save_task", {"task": {
        "id": name, "title": title, "prompt": asks, "frequency": {"kind": "once", "date": "2099-01-01", "time": "08:00"},
        "enabled": True, "allowChanges": False, "policy": {"onApproval": "refuse"}, "createdAt": "2027-01-02T08:00:00Z"}})
    row = "[...document.querySelectorAll('.task-row')].find((r) => r.textContent.includes(arguments[0]))"
    end = run(name)
    assert end["problem"]["step"] == "pageNotSaved" and not Page.visits, (end, Page.visits)
    page("Activity", "Activity")
    until(lambda: "Open the routine, check its instructions and save it." in text_of(d, ".activity-groups"), "what to do, in Activity", 10)
    page("Routines", "Routines")
    until(lambda: js(f"return !!{row}", title), "the routine", 10)
    js(f"{row}.click()", title)
    until(lambda: js("return !!document.querySelector('.task-editor')"), "the editor", 10)
    click_text(d, "Save", ".task-editor")
    until(lambda: not js("return !!document.querySelector('.task-editor')"), "the editor to close", 10)
    until(lambda: routine(name).get("savedByPerson"), "the mark", 10)
    assert routine(name)["prompt"] == asks
    end = run(name)
    assert end["status"] == "ok" and not end.get("problem") and Page.visits == ["/hours"], (end, Page.visits)
    until(lambda: js(f"return !!{row}", title), "the routine", 10)
    js(f"{row}.querySelector('input.switch').click()", title)
    until(lambda: not routine(name)["enabled"], "the routine to pause", 10)
    assert routine(name).get("savedByPerson"), "pausing it took the mark away"
    invoke(d, "chat_delete_task", {"id": name})
    site.shutdown()
    page("Activity", "Activity")  # The next step opens the list anew.
    return "refused with what to do, then opened; the list's switch keeps the mark"


@j.step("Always ask before sending turns every such switch off, and keeps what was chosen")
def _():
    settings = invoke(d, "get_app_settings")
    invoke(d, "save_app_settings", {"settings": {**settings, "always_ask_to_send": True}})
    page("Routines", "Routines")
    paused()
    js("document.querySelector('.task-row').click()")
    until(lambda: (switch() or {}).get("disabled"), "the switch to be off", 10)
    assert not switch()["on"] and "Always ask before sending" in text_of(d, ".task-editor"), text_of(d, ".task-editor")
    shot("always-ask")
    click_text(d, "Save", ".task-editor")
    until(lambda: not js("return !!document.querySelector('.task-editor')"), "the editor to close", 10)
    assert routine()["actOutside"] is True
    invoke(d, "save_app_settings", {"settings": settings})
    return "off and greyed out; saving keeps the answer"


def telegram(**change):
    now = invoke(d, "chat_telegram")
    kept = {k: now[k] for k in ("enabled", "agentId", "allowChanges", "actOutside", "approvals", "approveIrreversible")}
    return invoke(d, "chat_save_telegram", {**kept, "openPairing": False, "unpair": None, **change})


def replies(count):
    """What the bot sent after the first `count` messages, once something came."""
    return until(lambda: Telegram.sent[count:], "an answer in Telegram", 60)


@j.step("from Telegram, a message is not sent and the reply names the switch")
def _():
    invoke(d, "chat_set_telegram_token", {"token": "1:test"})
    code = telegram(enabled=True, openPairing=True)["pairingCode"]
    Telegram.writes(f"/pair {code}")
    replies(0)
    count = len(Telegram.sent)
    Telegram.writes("[mock:letter] Write to Ana.")
    said = replies(count)[0]["text"]
    assert LETTER_REPLY in said and f"“{SWITCH}”" in said and "Connections" in said, said
    assert len(letters()) == 2, letters()
    return said.replace("\n", " ")


@j.step("the switch is in the messenger's card, with what still asks")
def _():
    def card():
        ui.palette("Messengers")
        # The messenger is a row; its "Settings" button opens the form that holds the switch.
        until(lambda: js("""const row = document.querySelector('.page details[data-connection="telegram"]');
                            if (row && !row.open) row.querySelector('summary button').click();
                            return !!row;"""), "Telegram's row", 10)
        until(lambda: SWITCH in text_of(d, ".page"), "the form", 10)
        js("[...document.querySelectorAll('.page .setting-row')].find((r) => r.innerText.includes(arguments[0])).scrollIntoView({ block: 'center' })", SWITCH)

    pictures("messenger", card, ".page")
    card()
    js("document.querySelector('.page input[aria-label=\"" + SWITCH + "\"]').click()")
    until(lambda: invoke(d, "chat_telegram")["actOutside"], "the switch to be saved", 10)
    count = len(Telegram.sent)
    Telegram.writes("[mock:letter] Write to Ana again.")
    said = replies(count)[0]["text"]
    assert said == LETTER_REPLY and len(letters()) == 3, (said, letters())
    return "sent, and the reply adds nothing"


@j.step("after reading, Telegram asks in the same chat, with the whole message, and sends it on Approve")
def _():
    telegram(approvals=True, approveIrreversible=True)
    for press, sent in (("Refuse", 3), ("Approve", 4)):
        count = len(Telegram.sent)
        Telegram.writes("[mock:letter after garden hours] Look it up and write to Ana.")
        card = replies(count)[0]
        assert all(value in card["text"] for value in LETTER.values()), card
        assert len(letters()) == 3, letters()
        Telegram.presses(card, press)
        said = until(lambda: Telegram.sent[count + 1:], "the reply", 60)[0]["text"]
        assert LETTER_REPLY in said and len(letters()) == sent, (said, letters())
        Telegram.writes("/new")
        until(lambda: len(Telegram.sent) > count + 2, "a new chat", 20)
    return "nothing on Refuse, one message on Approve"


@j.step("the editor and the row in Arabic")
def _():
    invoke(d, "chat_save_task", {"task": {**routine(), "prompt": ASKS}})
    js("localStorage.setItem('cortex.uiLanguage', 'ar'); window.before = true; location.reload()")
    until(lambda: js("return !window.before && document.documentElement.dir === 'rtl' && !!document.querySelector('.sidebar')"), "the app in Arabic", 30)
    js("document.querySelector(\".sidebar [data-nav='agents']\").click()")
    name = "الإجراءات الروتينية"
    until(lambda: js("const b = [...document.querySelectorAll('.sidebar .nav-link')].find((b) => b.textContent.trim().startsWith(arguments[0])); b?.click(); return !!b", name), "Routines", 10)
    until(lambda: js("return document.querySelectorAll('.tabs button').length > 1"), "the tabs", 10)
    js("document.querySelectorAll('.page .tabs button')[1].click()")
    until(lambda: d.find_elements(By.CSS_SELECTOR, ".task-row"), "the routine", 10)
    js("document.querySelector('.task-row').click()")
    label = "إرسال الرسائل والتصرف على المواقع"
    until(lambda: label in text_of(d, ".task-editor"), "the switch in Arabic", 10)
    js("[...document.querySelectorAll('.task-editor .setting-row')].pop().scrollIntoView({ block: 'center' })")
    shot("editor-ar")
    return label


d.quit()
sys.exit(int(j.failed()))
