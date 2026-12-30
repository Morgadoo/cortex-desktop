"""The everyday suite, part `hands`: what a person does by keyboard, by declining and by editing.
One launch. run.sh makes the repository first (code_fixture.py).

    python3 suite_hands.py OUT"""
import json
import pathlib
import subprocess
import sys
import time

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

import code_fixture as world
from code_ui import CodeUI, isolates
from common import invoke, reply, text_of, until
from mock_model import RUN_REPLY, WORK, WORK_REPLY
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


def with_demo():
    """Code with its repository, added by the first case that needs it."""
    code = CodeUI(d)
    if not any(r["name"] == world.REPO.name for r in invoke(d, "chat_repo_list")):
        code.add_demo()
    return code


def keyboard_decline(case):
    code = with_demo()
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


def in_automatic(case, title):
    """A new task in the mode it starts in, and every card shown from here on."""
    code = with_demo()
    limits = invoke(d, "chat_task_settings")
    limits["turnLimits"].update(maxSteps=40)
    invoke(d, "chat_task_set_settings", {"settings": limits})
    js("""window.asked = []; if (!window.listening) window.__TAURI__.event.listen('tool:approval_request',
          (e) => window.asked.push(e.payload)).then(() => { window.listening = true; });""")
    until(lambda: js("return window.listening"), "the listener", 10)
    code.new_task(title)
    mode = text_of(d, ".composer .mode-pill").strip()
    case.check(mode == "Automatic", "the new task to start in Automatic", mode)
    return code, pathlib.Path(code.task(title)["worktree"])


def asked():
    return js("return window.asked")


def automatic_no_card(case):
    if not isolates():
        print("skip  suite-hands: bubblewrap cannot run here, so work without a card was not checked", flush=True)
        return
    code, tree = in_automatic(case, "Add a sum")
    code.send("[mock:work] Add a sum script and try it.")
    reply(d, WORK_REPLY, 180)
    case.keep("cards", asked())
    case.keep("worktree-files", sorted(p.name for p in tree.iterdir()))
    case.check(asked() == [], f"{len(WORK)} reversible steps without a card", asked())
    case.check((tree / "sum.sh").is_file() and (tree / "ready.txt").is_file(), "the work done in the task's folder",
               sorted(p.name for p in tree.iterdir()))


def automatic_push_declined(case):
    code, _ = in_automatic(case, "Publish it")
    branches = lambda: subprocess.check_output(["git", "for-each-ref"], cwd=world.REMOTE, text=True)  # noqa: E731
    before = case.keep("remote-before", branches())
    code.send("[mock:run git push origin HEAD] Publish it.")
    until(lambda: js("return !!document.querySelector('.approval-card')"), "a card before publishing", 60)
    case.check(branches() == before, "nothing published while the card waits", branches())
    js("[...document.querySelectorAll('.approval-card button')].find((b) => b.textContent.trim() === 'Decline').click()")
    reply(d, RUN_REPLY)
    case.keep("cards", asked())
    case.check(case.keep("remote-after", branches()) == before, "nothing published after Decline", branches())
    case.check(len(asked()) == 1, "one card", asked())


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
part.case("automatic-no-card", automatic_no_card)
part.case("automatic-push-declined", automatic_push_declined)
# Last: it changes the mode.
part.case("keyboard-decline", keyboard_decline)
d.quit()
