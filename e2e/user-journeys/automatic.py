"""Automatic in a code task (change `automatic-scope`), against the test model: work inside the
task takes no card, what leaves it always asks, and where nothing isolates the work one card covers
the chat until the person takes it back.

    python3 automatic.py OUT isolated|open

run.sh makes the world first (code_fixture.py) and starts the app twice: as this computer is, and
with stand-ins that make `bwrap` and Podman fail, so that nothing isolates a command. The first run
is skipped, with a line that says so, where bubblewrap cannot run. The test model makes twenty calls
for `[mock:work]`, and the commands it is given for `[mock:run …]` and `[mock:each …]`. The remote
is a bare repository on disk, so what was pushed can be counted."""
import pathlib
import subprocess
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

import code_fixture as world
from code_ui import CodeUI, isolates
from common import Journey, click_text, connect, invoke, reply, screenshot, text_of, until
from mock_model import LIBRARY_REPLY, RUN_REPLY, SCRIPT_REPLY, WEBSITE_REPLY, WORK, WORK_REPLY

OUT, PLACE = pathlib.Path(sys.argv[1]), sys.argv[2]
TITLE = "Add a sum script"
MISSING = "Cortex cannot isolate its work here."
PUSHES = "This asks even in the current mode: it publishes the task's work."
SINCE = "After you let this chat work on this computer, it read content from outside"
SITE = "planner.example.org"
SINCE_THERE = "You let this chat act here before. Since then it read content from somewhere else"
GRANT = "Edit files and run commands without isolation"


if PLACE == "isolated" and not isolates():
    print("skip  automatic: bubblewrap cannot run here, so the twenty isolated steps were not checked", flush=True)
    sys.exit(0)

d = connect()
ui = CodeUI(d)
js = d.execute_script
j = Journey(f"automatic-{PLACE}", OUT, d)


def remote_branches():
    return subprocess.check_output(["git", "for-each-ref", "--format=%(refname:short)"], cwd=world.REMOTE, text=True).split()


def tree():
    return pathlib.Path(ui.task(TITLE)["worktree"])


def asked():
    """Every request for approval so far, however briefly its card showed."""
    return js("return window.asked")


def card(contains):
    return until(lambda: contains in text_of(d, ".approval-card") and text_of(d, ".approval-card"), f"a card that says {contains!r}", 60)


def answer(label):
    click_text(d, label, ".approval-card")
    until(lambda: not js("return !!document.querySelector('.approval-card')"), "the card to go", 10)


def buttons():
    return js("return [...document.querySelectorAll('.approval-card .dialog-actions button')].map((b) => b.textContent.trim())")


def both_themes(name, show=None):
    """The screen in each theme, chosen in the search as a person does; `show` opens what it is of."""
    for each in ("dark", "light"):
        ui.palette(f"Use the {each} theme")
        until(lambda: js("return document.documentElement.dataset.theme") == each, f"the {each} theme", 5)
        if show:
            show()
        js("document.querySelectorAll('.toast').forEach((e) => e.remove())")
        time.sleep(1)  # The colours fade from one theme to the other.
        screenshot(d, OUT / f"{name}-{each}.png")
        if show:
            close_settings()


def settings(section):
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: d.find_elements(By.CSS_SELECTOR, ".settings-nav-list"), "Settings", 10)
    click_text(d, section, ".settings-nav-list")
    until(lambda: text_of(d, ".settings-body .modal-head h2") == section, section, 10)


def close_settings():
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: not js("return !!document.querySelector('.settings')"), "Settings to close", 10)


def in_view(text):
    """Brings the row or card of Settings that says `text` into view."""
    return until(lambda: js("""const e = [...document.querySelectorAll('.settings-content *')].filter((e) => e.children.length === 0 && e.textContent.trim() === arguments[0]).pop();
                               if (!e) return false; e.scrollIntoView({ block: 'center' }); return true;""", text), text, 10)


def push_is_declined(lines=("git push origin HEAD",), name="push"):
    before, count = remote_branches(), len(asked())
    # A line break in the message box, where Enter alone sends.
    box = d.find_element(By.CSS_SELECTOR, "textarea.composer-input")
    for line in ("[mock:run " + "\n".join(lines)).split("\n")[:-1]:
        box.send_keys(line)
        box.send_keys(Keys.SHIFT, Keys.ENTER)
    ui.send(f"{lines[-1] if len(lines) > 1 else '[mock:run ' + lines[0]}] Publish it.")
    said = card(PUSHES)
    assert buttons() == ["Decline", "Continue"], buttons()
    assert MISSING not in said, said
    both_themes(f"automatic-{PLACE}-{name}")
    answer("Decline")
    reply(d, RUN_REPLY)
    assert remote_branches() == before == ["main"], remote_branches()
    assert len(asked()) == count + 1, asked()
    return f"one card; the remote still has {before} alone"


@j.step("a new task starts in Automatic")
def _():
    ui.add_demo()
    limits = invoke(d, "chat_task_settings")
    limits["turnLimits"].update(maxSteps=40)
    invoke(d, "chat_task_set_settings", {"settings": limits})
    js("window.asked = []; window.__TAURI__.event.listen('tool:approval_request', (e) => window.asked.push(e.payload)).then(() => { window.listening = true; })")
    until(lambda: js("return window.listening"), "the listener", 10)
    ui.new_task(TITLE)
    mode = js("return document.querySelector('.composer .mode-pill')?.textContent.trim() || ''")
    assert mode == "Automatic", mode
    return mode


@j.step("Run on a code block asks first only where nothing isolates it")
def _():
    ui.send("[mock:script] Write me the script.")
    reply(d, SCRIPT_REPLY)
    # The follow-ups draw the whole chat once more, and what runs in the old drawing goes with it.
    until(lambda: js("return !!document.querySelector('.follow-ups')"), "the follow-ups, which are drawn last", 10)
    question = "Run this code on this computer?"
    ran = lambda: "play" in text_of(d, ".run-output") and text_of(d, ".run-output")
    press = lambda: js("[...document.querySelectorAll('.code-block button[title=Run]')].pop().click()")
    press()
    if PLACE == "isolated":
        until(ran, "the output", 30)
        assert question not in text_of(d, ".modal"), "it asked"
        return "it ran isolated, with no question"
    until(lambda: question in text_of(d, ".modal"), "the question", 15)
    assert "The code can read and change your files" in text_of(d, ".modal"), text_of(d, ".modal")
    assert not ran(), "it ran before the answer"
    screenshot(d, OUT / "automatic-open-run.png")
    click_text(d, "Cancel", ".modal")
    until(lambda: not js("return !!document.querySelector('.modal-backdrop, .run-output')"), "the question to close", 10)
    press()
    until(lambda: question in text_of(d, ".modal"), "the question again", 15)
    click_text(d, "Run", ".modal")
    until(ran, "the output", 30)
    return "Cancel ran nothing; Run ran it"


@j.step("what Run printed is still there after leaving the chat and coming back")
def _():
    printed = text_of(d, ".run-output")
    ui.open_code_home()
    ui.open_task(TITLE)
    assert printed and text_of(d, ".run-output") == printed, text_of(d, ".run-output")


def worked():
    made = tree()
    assert (made / "sum.sh").is_file() and (made / "ready.txt").is_file(), "the work was not done"
    assert not (made / "build").exists() and not (made / "copy.txt").exists(), "the named deletes did not run"


if PLACE == "isolated":

    @j.step(f"{len(WORK)} reversible steps take no card")
    def _():
        ui.send("[mock:work] Add a sum script and try it.")
        reply(d, WORK_REPLY, 180)
        assert asked() == [], asked()
        worked()
        return f"{len(WORK)} calls, no card"

    @j.step("a push asks, and Decline sends nothing")
    def _():
        return push_is_declined()

    @j.step("a push in a command of several lines asks too")
    def _():
        return push_is_declined(("# publish the work", "git push origin HEAD"), "push-lines")

else:

    @j.step(f"the same {len(WORK)} steps take one card, which says what a yes covers")
    def _():
        # Where nothing isolates a task's commands, they need the Shell's own switch.
        invoke(d, "set_connector_enabled", {"connectorId": "bash", "enabled": True})
        ui.send("[mock:work] Add a sum script and try it.")
        said = card(MISSING)
        assert buttons() == ["Decline", "Allow in this chat"], buttons()
        assert not (tree() / "sum.sh").exists(), "something ran before the answer"
        both_themes("automatic-open-card")
        answer("Allow in this chat")
        reply(d, WORK_REPLY, 180)
        assert len(asked()) == 1, asked()
        worked()
        return next(line for line in said.split("\n") if MISSING in line)

    @j.step("the yes does not cover a push: it asks, and Decline sends nothing")
    def _():
        return push_is_declined()

    @j.step("nor a push in a command of several lines")
    def _():
        return push_is_declined(("# publish the work", "git push origin HEAD"), "push-lines")

    @j.step("after a document from outside the next command asks once more, and a yes covers the rest")
    def _():
        invoke(d, "chat_upload_to_library", {"name": "Guide", "text": "The guide to adding two numbers, as another team wrote it."})
        count = len(asked())
        ui.send("[mock:library adding numbers] What does the guide say?")
        reply(d, LIBRARY_REPLY)
        assert len(asked()) == count, asked()
        ui.send("[mock:each echo guide > guide.txt ;; echo again > again.txt] Follow it.")
        said = card(SINCE)
        assert buttons() == ["Decline", "Continue"], buttons()
        assert MISSING not in said and not (tree() / "guide.txt").exists(), said
        both_themes("automatic-open-again")
        answer("Continue")
        reply(d, RUN_REPLY)
        assert (tree() / "again.txt").exists() and len(asked()) == count + 1, asked()
        return "one card for the first command, none for the second"

    @j.step("the permission is listed in Settings, and taking it back counts during the turn")
    def _():
        def permission():
            settings("Privacy & permissions")
            in_view(GRANT)

        both_themes("automatic-open-grant", permission)
        count = len(asked())
        ui.send("[mock:each echo one > one.txt && sleep 25 ;; echo two > two.txt] Two commands, please.")
        until(lambda: (tree() / "one.txt").exists(), "the first command", 60)
        permission()
        row = "[...document.querySelectorAll('.settings-content .hook-row')].find((r) => r.innerText.includes(arguments[0]))"
        js(f"[...{row}.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Revoke').click()", GRANT)
        until(lambda: not js(f"return !!{row}", GRANT), "the permission to go", 10)
        close_settings()
        # The first command was already running; the second one asks again.
        card(MISSING)
        assert len(asked()) == count + 1, asked()
        answer("Decline")
        reply(d, RUN_REPLY)
        assert not (tree() / "two.txt").exists(), "a command ran without the permission"
        return "the next command of the same turn asked, and was declined"

    @j.step("Never ask in approved folders: no card, and a push still asks")
    def _():
        def setting():
            settings("Code tasks")
            in_view("When work cannot be isolated")

        count = len(asked())
        both_themes("automatic-open-setting", setting)
        setting()
        choice = "document.querySelector('.settings-content select[aria-label=\"When work cannot be isolated\"]')"
        assert js(f"return {choice}.selectedOptions[0].textContent") == "Ask once per chat"
        js(f"const s = {choice}; s.value = 'never'; s.dispatchEvent(new Event('change'))")
        until(lambda: invoke(d, "chat_task_settings")["withoutIsolation"] == "never", "the choice to be saved", 10)
        close_settings()
        ui.send("[mock:run echo three > three.txt] One more.")
        until(lambda: (tree() / "three.txt").exists(), "the command", 60)
        reply(d, RUN_REPLY)
        assert len(asked()) == count, asked()
        return push_is_declined()

    @j.step("a yes to a website holds until the chat reads from somewhere else, and then one card says so")
    def _():
        ask = f"[mock:website https://{SITE}/week] Save this week's plan."
        count = len(asked())
        ui.send(ask)
        card(f"lets this chat click, type and send on {SITE}")
        answer("Always allow")
        reply(d, WEBSITE_REPLY)
        ui.send("[mock:library adding numbers] And what does the guide say?")
        reply(d, LIBRARY_REPLY)
        assert len(asked()) == count + 1, asked()
        ui.send(ask)
        card(SINCE_THERE)
        assert buttons() == ["Decline", "Continue"], buttons()
        both_themes("automatic-open-elsewhere")
        answer("Continue")
        reply(d, WEBSITE_REPLY)
        ui.send(f"{ask} And the next one.")
        until(lambda: "And the next one." in js("return [...document.querySelectorAll('.turn-user')].pop().innerText"), "the message", 10)
        reply(d, WEBSITE_REPLY)
        assert len(asked()) == count + 2, asked()
        return "one card for the website, one more after the document, none for the step after it"


d.quit()
sys.exit(int(j.failed()))
