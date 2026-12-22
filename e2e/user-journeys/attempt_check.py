"""The app's own run of a code task's tests (change `attempt-check`), against the test model: the
command is chosen by the person, the wait is in view, a failure gets one correction, and only the
files the tests ran over count.

    python3 attempt_check.py OUT

run.sh makes the world first (code_fixture.py). This journey adds a small Node.js project whose
tests take a few seconds, and tells the test model which commands to run with `[mock:run …]` and,
after a failed check, `[mock:fix …]`. Where the computer cannot isolate a command, the app runs
nothing: the journey checks that this is what the review says, and stops there."""
import json
import pathlib
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

import code_fixture as world
from code_ui import CodeUI
from common import click_text, connect, invoke as invoke_backend, screenshot, until, wait_for

OUT = pathlib.Path(sys.argv[1])
TITLE = "Fix the sum"
RIGHT, WRONG, WORSE = "a + b", "a * b", "a - b + 1"
results = []

d = connect()
ui = CodeUI(d)
js = d.execute_script
qs = lambda css: d.find_elements(By.CSS_SELECTOR, css)


def shot(name):
    screenshot(d, OUT / f"attempt-check-{name}.png")


def step(name):
    def wrap(fn):
        try:
            detail = fn() or ""
            results.append((name, "pass", detail))
        except Exception as e:  # noqa: BLE001 — a journey reports, it does not raise
            results.append((name, "FAIL", f"{type(e).__name__}: {str(e)[:300]}"))
            shot(f"failed-{len(results):02d}")
            d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
        print(f"{results[-1][1]:5} attempt-check: {name}: {results[-1][2]}", flush=True)
        return fn
    return wrap


def writes(expression):
    """A command that makes the project's sum be `expression`."""
    return f"sed -i 's/=> .*;/=> {expression};/' sum.js"


def ask(text, run, fix=None):
    ui.send(f"{text} [mock:run {run}]" + (f" [mock:fix {fix}]" if fix else ""))


def badge():
    return ui.badges()[TITLE]


def checking():
    """What the page shows while the app runs the tests, or None."""
    return js("""const live = document.querySelector('.turn.live')?.innerText || '';
                 return live.includes("Running the project's tests") ? live : null;""")


def ended():
    until(lambda: badge() != "Working", "the turn to end", 60)
    return badge()


def section():
    return js("""const s = document.querySelector('.attempt-check');
                 return s && { badge: s.querySelector('.status-badge').textContent,
                               text: s.querySelector(':scope > p').textContent,
                               open: !!s.querySelector('details')?.open, all: s.innerText };""")


def review():
    # Git's note about its author is said once; here, whenever the review opens.
    js("localStorage.removeItem('cortex.localAuthorExplained')")
    js("[...document.querySelectorAll('.code-actions button')].find((b) => b.textContent.trim().startsWith('Changes')).click()")
    return until(section, "the check in Changes", 15)


def close():
    js("document.querySelector('.changes-modal .modal-close')?.click()")
    until(lambda: not qs(".changes-modal"), "Changes to close", 5)


def worktree():
    return pathlib.Path(ui.task(TITLE)["worktree"])


def edges():
    """Where each row above the files starts, from the dialog's leading edge. The author's note and
    the reviewer choice depend on Git and on a project's agents, so they are shown for this."""
    return js("""const m = document.querySelector('.changes-modal'), box = m.getBoundingClientRect();
                 const rtl = getComputedStyle(m).direction === 'rtl';
                 const select = m.querySelector('.changes-bar > select');
                 if (select.hidden) { select.replaceChildren(new Option('Reviewer')); select.hidden = false; }
                 const rows = { deliverables: '.deliverables-btn', hint: '.changes-bar > small',
                                note: ":scope > [role='status'] > .diff-note", check: '.attempt-check' };
                 const out = {};
                 for (const [name, css] of Object.entries(rows)) {
                     const r = m.querySelector(css)?.getBoundingClientRect();
                     if (r?.width) out[name] = Math.round(rtl ? box.right - r.right : r.left - box.left);
                 }
                 return out;""")


def aligned(*wanted):
    found = edges()
    starts = {found.get(row) for row in ("deliverables", *wanted)}
    assert len(starts) == 1 and None not in starts, found
    return found


def look(width, name):
    """The review at one width."""
    # The window stops at its least width, so a narrow page is a narrow dialog.
    js("""document.querySelector('.changes-modal').parentElement.style.maxWidth = arguments[0] < 700 ? arguments[0] + 'px' : '';""", width)
    time.sleep(0.8)
    if name:
        shot(name)
    return js("""const s = document.querySelector('.attempt-check'); const m = s.getBoundingClientRect();
                 return { overflow: s.scrollWidth > s.clientWidth + 1, left: m.left, right: m.right, page: innerWidth };""")


def theme(name):
    """Chooses a theme as a person does, and comes back to the task."""
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: qs(".settings-nav"), "Settings", 10)
    click_text(d, "Appearance", ".settings-nav")
    click_text(d, name, ".settings-body")
    until(lambda: js("return document.documentElement.dataset.theme") == name.lower(), f"the {name} theme", 5)
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: not qs(".settings"), "Settings to close", 10)
    ui.open_code_home()
    ui.open_task(TITLE)


@step("a project with no check offers its usual command, and nothing runs before the choice")
def _():
    (world.REPO / "package.json").write_text(json.dumps({"name": "demo", "scripts": {"test": "sleep 4 && node --test"}}))
    (world.REPO / "sum.js").write_text(f"module.exports = (a, b) => {WORSE};\n")
    (world.REPO / "sum.test.js").write_text(
        "const test = require('node:test');\nconst assert = require('node:assert');\n"
        "test('adds two numbers', () => assert.equal(require('./sum.js')(2, 3), 5));\n")
    world.git("add", ".", cwd=world.REPO)
    world.git("commit", "-q", "-m", "Add a sum", cwd=world.REPO)
    ui.add_demo()
    ui.new_task(TITLE)
    ask("Fix the sum.", writes("a - b"))
    until(lambda: badge() == "Working", "the task to start", 20)
    assert ended() == "To review", badge()
    said = review()
    assert (said["badge"], said["text"]) == ("Not checked", "No check is set up for this project."), said
    assert "npm test" in said["all"] and "Use this check" in said["all"], said
    aligned("hint", "note", "check")
    shot("1-offer")
    look(360, "1-offer-360")
    aligned("hint", "note", "check")
    look(1280, None)
    close()
    # With an external agent the app checks nothing, so it offers nothing. This one never runs.
    program = world.BIN / "codex"
    program.write_text("#!/bin/sh\nexit 1\n")
    program.chmod(0o755)
    task_id = ui.task(TITLE)["id"]
    invoke_backend(d, "chat_task_set_agent", {"taskId": task_id, "agent": "agentcli/codex"})
    outside = review()
    shot("1-external-agent")
    close()
    invoke_backend(d, "chat_task_set_agent", {"taskId": task_id, "agent": None})
    program.unlink()
    assert "An external agent works on this task" in outside["all"] and "Use this check" not in outside["all"], outside
    review()
    # By keyboard, and the focus stays with the section it changed.
    use = d.find_element(By.CSS_SELECTOR, ".attempt-check-offer .btn")
    js("arguments[0].focus()", use)
    use.send_keys(Keys.RETURN)
    until(lambda: section()["text"] == "These changes have not been checked.", "the command to be chosen", 10)
    assert js("return document.activeElement.className") == "attempt-check", js("return document.activeElement.outerHTML")[:200]
    assert ui.task(TITLE)["environment"]["check"] == "npm test"
    close()
    return said["text"]


@step("the wait is in view: what runs, that Stop ends it, and the task still working")
def _():
    ask("Fix the sum again.", writes(WRONG), writes(RIGHT))
    live = wait_for(checking, 40, 0.3)
    if not live:
        said = review()
        assert said["badge"] == "Not checked" and "cannot isolate" in said["text"], said
        close()
        print("note  attempt-check: this computer cannot isolate a command; the rest needs it", flush=True)
        d.quit()
        sys.exit(any(state == "FAIL" for _, state, _ in results))
    assert badge() == "Working", badge()
    stop = js("return [...document.querySelectorAll('.composer button')].some((b) => /stop/i.test(b.title + b.ariaLabel) && b.offsetParent)")
    assert stop, "no Stop button while the tests run"
    time.sleep(1.2)
    shot("2-wait")
    return live.replace("\n", " | ")[-200:]


@step("a failed check gets one correction, and the pass says so")
def _():
    assert ended() == "To review", badge()
    text = js("return document.querySelector('.chat-scroll, .messages, main').innerText")
    assert "The assistant will look into it once." in text, text[-400:]
    said = review()
    assert (said["badge"], said["text"]) == ("Passed", "The project's tests passed on these files after one correction."), said
    assert not said["open"], "only a failure opens its details"
    seen = [look(1280, "3-passed-light"), look(360, "3-passed-360")]
    assert not any(s["overflow"] or s["left"] < 0 or s["right"] > s["page"] + 1 for s in seen), seen
    look(1280, None)
    return said["text"]


@step("an edit after the check puts it out of date")
def _():
    with open(worktree() / "sum.js", "a") as f:
        f.write("// edited by hand\n")
    js("document.querySelector(\".changes-modal [title='Refresh']\").click()")
    until(lambda: (section() or {}).get("badge") == "Out of date", "the result to be out of date", 10)
    said = section()
    shot("4-out-of-date")
    close()
    return said["text"]


@step("a weakened test is not a win, and the file is named")
def _():
    ask("Fix the test.", "sed -i 's/, 5)/, 6)/' sum.test.js && " + writes("a + b + 1"))
    until(lambda: badge() == "Working", "the task to start", 20)
    assert ended() == "To review", badge()
    said = review()
    assert said["badge"] == "Look first", said
    summary = d.find_element(By.CSS_SELECTOR, ".attempt-check summary")
    assert js("return arguments[0].getBoundingClientRect().height", summary) >= 32
    js("arguments[0].focus()", summary)
    summary.send_keys(Keys.RETURN)
    until(lambda: section()["open"], "the details to open from the keyboard", 5)
    assert "sum.test.js" in section()["all"], section()
    shot("5-test-changed")
    close()
    return said["text"]


@step("a second failure needs the person, with the output at hand and nobody blamed")
def _():
    ask("Fix it for good.", "sed -i 's/, 6)/, 5)/' sum.test.js && " + writes(WRONG), writes(WORSE))
    until(lambda: badge() == "Working", "the task to start", 20)
    assert ended() == "Needs you", badge()
    said = review()
    assert (said["badge"], said["text"]) == ("Failed", "The project's tests are still failing after one correction."), said
    assert said["open"] and "cannot tell old failures from new ones" in said["all"], said
    show = d.find_element(By.CSS_SELECTOR, ".attempt-check-output .btn")
    js("arguments[0].focus()", show)
    show.send_keys(Keys.RETURN)
    printed = until(lambda: js("return document.querySelector('.attempt-check-output pre')?.textContent"), "the output", 10)
    assert "adds two numbers" in printed, printed[-300:]
    look(1280, "6-failed-light")
    seen = look(360, "6-failed-360")
    assert not seen["overflow"], seen
    look(1280, None)
    close()
    return said["text"]


@step("in the dark theme, chosen in Settings")
def _():
    theme("Dark")
    said = review()
    assert said["open"] and said["badge"] == "Failed", said
    aligned("hint", "note", "check")
    shot("7-failed-dark")
    close()
    theme("Light")
    return said["text"]


@step("Stop ends the tests: the answer stays, and there is no result for these files")
def _():
    ask("One more try.", writes(RIGHT))
    until(checking, "the tests to run", 40)
    js("[...document.querySelectorAll('.composer button')].find((b) => /stop/i.test(b.title + b.ariaLabel) && b.offsetParent).click()")
    started = time.monotonic()
    ended()
    took = time.monotonic() - started
    assert took < 4, f"Stop took {took:.1f}s"
    said = review()
    assert said["badge"] == "Out of date", said
    close()
    return f"stopped in {took:.1f}s; the review says {said['text']}"


@step("in Arabic the section reads from right to left")
def _():
    js("localStorage.removeItem('cortex.localAuthorExplained'); localStorage.setItem('cortex.uiLanguage', 'ar'); location.reload()")
    until(lambda: js("return document.documentElement.dir") == "rtl" and qs(".sidebar [data-nav='code']"), "Arabic", 30)
    ui.open_code_home()
    ui.open_task(TITLE)
    js("[...document.querySelectorAll('.code-actions button')].find((b) => /\\(.+\\)/.test(b.textContent)).click()")
    said = until(section, "the check in Changes", 15)
    assert not any(w in said["text"] for w in ("Files", "tests")), said
    aligned("hint", "note", "check")
    seen = look(1280, "8-arabic")
    assert not seen["overflow"], seen
    return said["text"]


d.quit()
failed = [name for name, state, _ in results if state == "FAIL"]
print(f"attempt-check: {len(results) - len(failed)} passed, {len(failed)} failed", flush=True)
sys.exit(bool(failed))
