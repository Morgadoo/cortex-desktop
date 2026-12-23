"""The everyday suite, part `hands`: what a person does by keyboard, by declining and by editing.
One launch. run.sh makes the repository first (code_fixture.py).

    python3 suite_hands.py OUT"""
import json
import pathlib
import sys
import time

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from code_ui import CodeUI
from common import invoke, text_of, until
from suite import Failed, Part, Ui, chat_file, saved_chat, turn_request

TASK = "Call the plumber KEYS-1"

part = Part("hands", sys.argv[1])
d = part.start()
ui = Ui(d)
js = ui.js


def press(*keys, pause=0.2):
    ActionChains(d).send_keys(*keys).perform()
    time.sleep(pause)


def focused(js_test):
    return js(f"const e = document.activeElement; return !!e && ({js_test});")


def tab_to(js_test, what, limit=60):
    """Tab until the focus is on what `js_test` accepts."""
    for _ in range(limit):
        if focused(js_test):
            return
        press(Keys.TAB, pause=0)
    raise Failed(f"Tab to reach {what}", f"it had not after {limit} times")


def palette(text):
    ActionChains(d).key_down(Keys.CONTROL).send_keys("k").key_up(Keys.CONTROL).perform()
    until(lambda: focused("e.closest('.modal, [role=dialog]') && e.tagName === 'INPUT'"), "the command palette", 10)
    d.switch_to.active_element.send_keys(text)


def chosen_row():
    return js("""const r = document.querySelector('.palette-row[aria-selected=true]'); return r ? r.innerText : '';""")


def own_tasks():
    return invoke(d, "chat_tasks", {"projectId": ""})["tasks"]


def keyboard_task(case):
    palette(TASK)
    until(lambda: "as a task" in js("return [...document.querySelectorAll('.palette-row')].map((r) => r.innerText).join('|')"),
          "the palette to offer a task", 10)
    for _ in range(12):
        if "as a task" in chosen_row():
            break
        press(Keys.ARROW_UP)
    press(Keys.RETURN)
    task = until(lambda: next((t for t in own_tasks() if t["title"] == TASK), None), "the task saved", 10)
    case.keep("added", task)
    case.check(task["status"] == "open", "the task saved as open", task)
    palette(TASK)
    until(lambda: TASK in chosen_row(), "the task in the palette", 10)
    press(Keys.RETURN)
    until(lambda: js("return [...document.querySelectorAll('.ptask-check')].some((c) => c.offsetParent)"), "the list open", 10)
    tab_to("e.classList.contains('ptask-check')", "the task's checkbox")
    press(Keys.SPACE)
    done = until(lambda: next((t for t in own_tasks() if t["title"] == TASK and t["status"] == "done"), None),
                 "the task saved as done", 10)
    case.keep("done", done)


def keyboard_decline(case):
    code = CodeUI(d)
    code.add_demo()
    code.new_task("Write the note")
    js("""const modes = ['Automatic', 'Does it all', 'Edits on its own', 'Asks before editing', 'Only plans'];
          [...document.querySelectorAll('.composer button')].find((b) => modes.includes(b.textContent.trim()))?.click()""")
    until(lambda: js("return !!document.querySelector('.menu')"), "the mode menu", 5)
    js("[...document.querySelectorAll('.menu button, .menu .menu-item')].find((b) => b.textContent.includes('Asks before editing'))?.click()")
    until(lambda: text_of(d, ".composer .mode-pill").strip() == "Asks before editing", "the mode", 10)
    code.send("[mock:command] Write the file. DECLINE-1")
    until(lambda: js("return !!document.querySelector('.approval-card')"), "the approval card", 30)
    worktree = pathlib.Path(code.task("Write the note")["worktree"])
    case.check(not (worktree / "ready.txt").exists(), "nothing written while the card waits", "ready.txt exists")
    # Sending left the focus in the empty box: one Shift+Tab goes to the card, onto Decline.
    until(lambda: focused("e.matches('textarea.composer-input')"), "the focus to stay in the message box", 5)
    ActionChains(d).key_down(Keys.SHIFT).send_keys(Keys.TAB).key_up(Keys.SHIFT).perform()
    case.check(focused("e.tagName === 'BUTTON' && e.textContent.trim() === 'Decline' && e.closest('.approval-card')"),
               "one Shift+Tab to reach Decline on the card", js("return document.activeElement.outerHTML.slice(0, 200)"))
    mode = text_of(d, ".composer .mode-pill").strip()
    case.check(mode == "Asks before editing", "the mode left as it was", mode)
    press(Keys.RETURN)
    until(lambda: focused("e.matches('textarea.composer-input')"), "the focus back in the message box", 10)
    until(lambda: not js("return !!document.querySelector('.approval-card, .send-btn.stop')"), "the turn to end", 30)
    chat_id, record = saved_chat("DECLINE-1")
    case.keep("chat.json", chat_file(chat_id))
    case.keep("worktree-files", sorted(p.name for p in worktree.iterdir()))
    case.check(not (worktree / "ready.txt").exists(), "no ready.txt in the task's folder", "the command ran")
    case.check("declined" in json.dumps(record["messages"]).lower(), "the chat to record the call as declined",
               record["messages"])


def edit_keeps_earlier(case):
    ui.new_chat()
    ui.send("We leave on Friday. EDIT-OLD")
    chat_id, _ = saved_chat("EDIT-OLD")
    js("document.querySelector('.turn-user button[title=Edit]').click()")
    area = until(lambda: d.find_element(By.CSS_SELECTOR, ".edit-area"), "the edit box", 10)
    area.send_keys(Keys.CONTROL, "a")
    area.send_keys("We leave on Sunday. EDIT-NEW", Keys.RETURN)
    sent = case.keep("sent", turn_request("EDIT-NEW"))
    case.check("EDIT-OLD" not in sent, "the edited message alone to be sent", sent)

    def saved():
        record = json.loads(chat_file(chat_id).read_text(encoding="utf-8"))
        return "EDIT-NEW" in json.dumps(record["messages"]) and len(record["messages"]) >= 2 and record

    record = until(saved, "the edited chat saved with its answer", 30)
    case.keep("chat.json", chat_file(chat_id))
    kept = json.dumps(record.get("branches"))
    case.check("EDIT-OLD" in kept and "Hello from the test model" in kept,
               "the earlier message and its answer kept as another version", record.get("branches"))


part.case("keyboard-task", keyboard_task)
part.case("edit-keeps-earlier", edit_keeps_earlier)
part.case("keyboard-decline", keyboard_decline)
d.quit()
