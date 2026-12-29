"""The everyday suite, part `return`: what must still be so after Cortex was closed. Three launches
of one profile.

    python3 suite_return.py OUT before    what a person leaves behind
    python3 suite_return.py OUT after     what they find when they come back
    python3 suite_return.py OUT private   Private, turned on last so the runs above could be sent"""
import json
import sys
from datetime import datetime, timedelta, timezone

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from code_ui import CodeUI
from common import click_text, invoke, text_of, until
from mock_model import SAVER_REPLY
from suite import Part, Ui, chat_file, config_dir, requests_with, saved_chat, turn_request

PROJECT = {"id": "move", "name": "House move", "instructions": "", "tone": "", "icon": "",
           "libraryId": None, "shareChats": True}
REMINDER = "Ring the movers"
ROUTINES = {"bad": "Bills check", "good": "Weather note"}
tasks_file = config_dir() / "chat" / "tasks.json"

out, phase = sys.argv[1], sys.argv[2]


def overdue():
    """What the clock does while Cortex is closed: the routines' time passes."""
    if not tasks_file.exists():
        return
    saved = json.loads(tasks_file.read_text(encoding="utf-8"))
    past = (datetime.now(timezone.utc) - timedelta(minutes=10)).isoformat()
    for task in saved:
        task["nextRun"] = past
    tasks_file.write_text(json.dumps(saved), encoding="utf-8")


if phase == "after":
    overdue()
opened = datetime.now(timezone.utc)
part = Part("return", out)
d = part.start()
ui = Ui(d)
js = ui.js


# --- before closing -------------------------------------------------------------------------------

def attach(case):
    ui.new_chat()
    js("""const file = new File(['The boiler code is BOILER-2298.'], 'boiler.txt', {type: 'text/plain'});
          const event = new Event('drop', {bubbles: true, cancelable: true});
          Object.defineProperty(event, 'dataTransfer', {value: {types: ['Files'], files: [file]}});
          document.querySelector('.composer').dispatchEvent(event);""")
    until(lambda: "boiler.txt" in text_of(d, ".composer"), "the file on the message", 10)
    ui.send("Keep this for the move. ATTACH-1")
    chat_id, _ = saved_chat("ATTACH-1")
    sent = case.keep("sent-first", turn_request("ATTACH-1"))
    case.check("BOILER-2298" in sent, "the first request to carry the file", sent)
    invoke(d, "chat_set_conversation", {"update": {"id": chat_id, "title": "The boiler"}})
    return chat_id


def routines(case):
    for key, title in ROUTINES.items():
        marker = " [mock:fail]" if key == "bad" else ""
        invoke(d, "chat_save_task", {"task": {
            "id": key, "title": title, "prompt": f"Look at today. ROUTINE-{key}{marker}", "enabled": True,
            "frequency": {"kind": "daily", "time": "08:00"}, "createdAt": "2026-12-01T08:00:00Z"}})
    saved = case.keep("tasks-before", json.loads(tasks_file.read_text(encoding="utf-8")))
    case.check(len(saved) == 2 and all(not t.get("runs") for t in saved), "two routines that have not run", saved)


def reminder(case):
    invoke(d, "chat_save_project", {"project": PROJECT})
    due = datetime.now(timezone.utc) + timedelta(seconds=3)
    saved = invoke(d, "chat_add_task", {"projectId": PROJECT["id"], "title": REMINDER, "due": None,
                                        "remindAt": due.isoformat()})
    task = next(t for t in saved["tasks"] if t["title"] == REMINDER)
    case.check(task.get("remindAt") and not task.get("remindedAt"), "a reminder that has not fired", task)
    return task["id"]


# --- after opening again --------------------------------------------------------------------------

def attachment_after(case, chat_id):
    ui.open_chat("The boiler", "ATTACH-1")
    ui.send("What was the boiler code? ATTACH-2")
    case.keep("chat.json", chat_file(chat_id))
    sent = case.keep("sent-after", turn_request("ATTACH-2"))
    case.check("BOILER-2298" in sent, "the follow-up after reopening to carry the attached file", sent)
    kept = chat_file(chat_id).read_text(encoding="utf-8")
    case.check("boiler.txt" in kept and "BOILER-2298" in kept, "the chat's file to still hold the attachment", kept)


def reminder_after(case, task_id):
    def fired():
        saved = invoke(d, "chat_tasks", {"projectId": PROJECT["id"]})
        return next((t for t in saved["tasks"] if t["id"] == task_id and t.get("remindedAt")), None)

    task = until(fired, "the missed reminder to be recorded as shown", 25)
    case.keep("task", task)
    reminded = datetime.fromisoformat(task["remindedAt"].replace("Z", "+00:00"))
    case.check(task["status"] == "open" and reminded >= opened,
               f"the task still open, reminded after Cortex opened again ({opened:%H:%M:%S} UTC)", task)


def routines_after(case, _):
    def ended():
        saved = json.loads(tasks_file.read_text(encoding="utf-8"))
        done = [t for t in saved if t.get("runs") and t["runs"][-1]["status"] != "running"]
        return len(done) == 2 and saved

    saved = until(ended, "both overdue routines to run by themselves", 30)
    case.keep("tasks.json", tasks_file)
    by = {t["id"]: t for t in saved}
    bad, good = by["bad"]["runs"], by["good"]["runs"]
    case.check(len(bad) == 1 and bad[-1]["status"] == "failed" and by["bad"]["lastStatus"] == "failed",
               "the refused routine saved as failed, once", bad)
    case.check(bool(bad[-1].get("problem")), "the failed run to say why", bad[-1])
    case.check(len(good) == 1 and good[-1]["status"] == "ok", "the other routine saved as done, once", good)
    case.check(all(datetime.fromisoformat(t["nextRun"].replace("Z", "+00:00")) > datetime.now(timezone.utc)
                   for t in saved), "both to be planned again for later", [t.get("nextRun") for t in saved])
    why = chat_file(bad[-1]["conversationId"])
    case.keep("failed-run-chat.json", why)
    case.check(why.is_file() and "refused this request on purpose" in why.read_text(encoding="utf-8")
               or "refused this request on purpose" in json.dumps(bad[-1]),
               "the run or its chat to keep the service's reason", bad[-1])


def trash_and_back(case):
    ui.new_chat()
    ui.send("The paint is number 7016. TRASH-1")
    chat_id, _ = saved_chat("TRASH-1")
    invoke(d, "chat_set_conversation", {"update": {"id": chat_id, "title": "Paint colour"}})
    before = case.keep("before", json.loads(chat_file(chat_id).read_text(encoding="utf-8")))["messages"]
    ui.reload()
    ui.new_chat()
    until(lambda: js("""const row = [...document.querySelectorAll('.sidebar .conv-link')].find((e) => e.textContent.includes('Paint colour'));
              if (!row) return false;
              const menu = [...row.querySelectorAll('button'), ...row.parentElement.querySelectorAll('button')].find((b) => /more|actions|options/i.test(b.title + b.getAttribute('aria-label')));
              if (!menu) return false; menu.click(); return true;"""), "the chat's menu in the sidebar", 10)
    until(lambda: js("""const b = [...document.querySelectorAll('.menu-item')].find((e) => e.textContent.trim() === 'Delete');
                        if (!b) return false; b.click(); return true;"""), "Delete in the menu", 10)
    until(lambda: "Delete chat?" in text_of(d, ".modal"), "the confirmation", 10)
    js("[...document.querySelectorAll('.modal button')].find((b) => /^(Delete|OK|Confirm)/.test(b.textContent.trim())).click()")
    until(lambda: not chat_file(chat_id).exists(), "the chat's file gone", 10)
    trash = case.keep("trash", invoke(d, "chat_trash"))
    case.check(any(t["id"] == chat_id for t in trash), "the deleted chat in Recently deleted", trash)
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: js("return !!document.querySelector('.settings-nav-list')"), "Settings", 10)
    click_text(d, "Privacy & permissions", ".settings-nav-list")
    until(lambda: js("""const row = [...document.querySelectorAll('.data-row')].find((r) => r.textContent.includes('Paint colour'));
              if (!row) return false; [...row.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Restore').click(); return true;"""),
          "Restore beside the chat", 20)
    until(lambda: chat_file(chat_id).exists(), "the chat's file back", 10)
    ui.close_settings()
    after = case.keep("after", json.loads(chat_file(chat_id).read_text(encoding="utf-8")))["messages"]
    case.check(after == before, "the restored chat with the same messages", {"before": before, "after": after})


def counter(script):
    """Runs `script` inside the app's frame: sandboxed, so only reached by switching into it."""
    d.switch_to.frame(until(lambda: d.find_element(By.CSS_SELECTOR, ".app-stage iframe.app-frame"), "the app in the chat", 20))
    try:
        return d.execute_script(script)
    finally:
        d.switch_to.default_content()


def shows(n):
    until(lambda: counter("return document.getElementById('count')?.textContent") == f"count {n}", f"the app to show count {n}", 20)


def add():
    # By script: WebDriver's own click does not reach into the sandboxed frame.
    counter("document.getElementById('add').click()")


def app_before(case):
    ui.new_chat()
    ui.send("[mock:save] A counter. APP-1", SAVER_REPLY)
    chat_id, _ = saved_chat("APP-1")
    shows(0)
    add()
    add()
    shows(2)
    invoke(d, "chat_set_conversation", {"update": {"id": chat_id, "title": "The counter"}})


def app_after(case, _):
    ui.open_chat("The counter", "APP-1")
    shows(2)
    add()
    shows(3)


def pill():
    return text_of(d, ".composer .mode-pill").strip()


def modes(chat, code):
    """The mode on the pill of a new chat, on the Code home's and in Settings, against what is said."""
    # Code is one of the advanced options, which the other cases go without.
    code_shown = lambda: js("return !!document.querySelector(\".sidebar [data-nav='code']\")")  # noqa: E731
    # From a new chat: the keyboard may still be in an app that the case before used.
    ui.new_chat()
    CodeUI(d).palette("Show advanced options")
    until(code_shown, "Code in the sidebar", 10)
    seen = {"chat": pill()}
    ui.nav("code")
    until(lambda: js("return !!document.querySelector('.code-home-actions') && !!document.querySelector('.composer .mode-pill')"),
          "the Code home with its message box", 15)
    seen["code"] = pill()
    # Behind the advanced options, so it is looked for as a person does.
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    search = until(lambda: d.find_element(By.CSS_SELECTOR, "input.settings-search"), "Settings", 10)
    search.send_keys("When Cortex asks first")
    choice = "select[aria-label='When Cortex asks first']"
    until(lambda: js("""if (document.querySelector(arguments[0])) return true;
                        const hit = [...document.querySelectorAll('.settings button')].find((b) => b.textContent.includes('When Cortex asks first'));
                        if (hit) hit.click(); return false;""", choice), "the choice in Settings", 10)
    seen["settings"] = js("const s = document.querySelector(arguments[0]); return s.options[s.selectedIndex].textContent", choice)
    ui.close_settings()
    until(lambda: not js("return !!document.querySelector('.settings')"), "Settings to close", 10)
    ui.new_chat()
    CodeUI(d).palette("Hide advanced options")
    until(lambda: not code_shown(), "Code to leave the sidebar", 10)
    wanted = {"chat": chat, "code": code, "settings": chat}
    return seen, wanted


def mode_before(case):
    seen, wanted = modes("Automatic", "Automatic")
    case.keep("new-profile", seen)
    case.check(seen == wanted, f"a new profile in {wanted}", seen)
    ui.new_chat()
    # With something typed, the shortcut changes the mode of a chat.
    ui.box().send_keys("x")
    ui.box().send_keys(Keys.SHIFT, Keys.TAB)
    until(lambda: pill() == "Asks before editing", "the chosen mode on the pill", 10)
    ui.box().send_keys(Keys.BACKSPACE)


def mode_after(case, _):
    seen, wanted = modes("Asks before editing", "Automatic")
    case.keep("after-reopening", seen)
    case.check(seen == wanted, f"the choice kept for chats alone, {wanted}", seen)


def private_before(case):
    ui.new_chat()
    ui.private()
    profiles = case.keep("profiles", invoke(d, "chat_model_profiles"))
    case.check(profiles["settings"]["private"] is True, "Private saved as on", profiles["settings"])


def private_after(case, _):
    profiles = case.keep("profiles", invoke(d, "chat_model_profiles"))
    case.check(profiles["settings"]["private"] is True, "Private still on after reopening", profiles["settings"])
    ui.new_chat()
    ui.box().send_keys("Only on this computer. PRIVATE-7", Keys.RETURN)
    until(lambda: requests_with("PRIVATE-7") or text_of(d, ".private-card"), "Private's card or a request", 30)
    case.keep("sent", requests_with("PRIVATE-7"))
    case.check(not requests_with("PRIVATE-7"), "no request with the message", requests_with("PRIVATE-7"))
    chat_id, _record = saved_chat("PRIVATE-7")
    case.keep("chat.json", chat_file(chat_id))
    case.check(not requests_with("PRIVATE-7"), "still no request once the chat is saved", requests_with("PRIVATE-7"))


if phase == "before":
    # First: it says what a new profile shows.
    part.arrange("mode-kept", mode_before)
    part.arrange("attachment-after-restart", attach)
    part.arrange("app-keeps-progress", app_before)
    part.arrange("routine-missed-fails", routines)
    part.arrange("reminder-missed", reminder)
elif phase == "after":
    part.judge("reminder-missed", reminder_after)
    part.judge("routine-missed-fails", routines_after)
    part.judge("attachment-after-restart", attachment_after)
    part.judge("app-keeps-progress", app_after)
    part.judge("mode-kept", mode_after)
    part.case("trash-and-back", trash_and_back)
    part.arrange("private-after-restart", private_before)
else:
    part.judge("private-after-restart", private_after)
d.quit()
