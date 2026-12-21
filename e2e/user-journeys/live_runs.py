"""Runs started outside the window, seen live in it (R6.25): with the app open, a routine runs in
the app while `cortex-desktop -p` and `cortex-desktop chat` run in other processes on the same
data folder. The terminal runs appear in Activity's Working group beside the app's own run, with its origin; it
opens with controls and streams there; when it ends it moves to Ended. The app opening while a `-p`
runs keeps that run's conversation (R6.24's fix), so the `-p` answers in full.

    python3 live_runs.py OUT [SHOTS]

Both runs talk to the test model, which streams `[mock:slow]` replies over about 45 seconds.
SHOTS, when given, also gets the screenshots of the two runs side by side and of the open run."""
import os
import pathlib
import subprocess
import sys

from selenium.webdriver.common.by import By

from common import APP, Journey, click_text, connect, invoke, screenshot, text_of, until

ROUTINE = "Morning count"
PROMPT = "Count to thirty for the live view [mock:slow]"
CHAT_PROMPT = "Count with me in the terminal chat [mock:slow]"

j = Journey("live-runs", sys.argv[1])
shots = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else None
d = connect()
j.d = d
js = d.execute_script
p_run = None
chat_run = None


def shot(name):
    if shots:
        shots.mkdir(parents=True, exist_ok=True)
        screenshot(d, shots / f"{name}.png")


def nav(entry):
    js("document.querySelector(arguments[0]).click()", f".sidebar [data-nav='{entry}']")


def open_sidebar_entry(label):
    nav("agents")
    until(lambda: js("return [...document.querySelectorAll('.sidebar .nav-link')].some((b) => b.textContent.trim().startsWith(arguments[0]))", label), f"{label} in the sidebar", 10)
    js("[...document.querySelectorAll('.sidebar .nav-link')].find((b) => b.textContent.trim().startsWith(arguments[0])).click()", label)


def working():
    return text_of(d, ".activity-group:nth-child(2)")


@j.step("a routine runs in the app")
def _():
    open_sidebar_entry("Routines")
    until(lambda: text_of(d, ".page-header h1") == "Routines", "the Routines page")
    click_text(d, "New routine", ".page-header")
    title = until(lambda: d.find_element(By.CSS_SELECTOR, ".task-editor input.input"), "the routine editor", 10)
    title.send_keys(ROUTINE)
    d.find_element(By.CSS_SELECTOR, ".task-editor textarea").send_keys("Count to thirty, slowly. [mock:slow]")
    click_text(d, "Create", ".task-editor .dialog-actions")
    until(lambda: ROUTINE in text_of(d, ".task-list"), "the routine in the list", 10)
    js("""const row = [...document.querySelectorAll('.task-row')].find((r) => r.textContent.includes(arguments[0]));
          [...row.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Run now').click();""", ROUTINE)
    open_sidebar_entry("Activity")
    until(lambda: ROUTINE in working(), "the routine in Working", 30)
    js("""window.routineRow = [...document.querySelectorAll('.activity-row')].find(r => r.textContent.includes(arguments[0]));
          window.routineRow.querySelector('button').focus();""", ROUTINE)
    return working().replace("\n", " · ")[:160]


@j.step("cortex-desktop -p and the terminal chat appear live beside it")
def _():
    global p_run, chat_run
    p_run = subprocess.Popen([APP, "-p", PROMPT], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=os.environ.copy())
    # The terminal chat reads its messages from standard input: one, then /exit.
    chat_run = subprocess.Popen([APP, "chat"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=os.environ.copy())
    chat_run.stdin.write(f"{CHAT_PROMPT}\n/exit\n")
    chat_run.stdin.flush()
    until(lambda: "Count to thirty" in working() and "Count with me" in working(), "both terminal runs in Working", 30)
    assert working().count("In the terminal") == 2, working()
    assert ROUTINE in working(), "the app's own run is still listed beside them"
    assert js("""const row = window.routineRow; delete window.routineRow;
                 return row.isConnected && row.querySelector('button') === document.activeElement;"""), "a sibling update lost the routine or its focus"
    runs = invoke(d, "chat_live_runs")
    assert any(r["origin"] == "terminal" and r["state"] == "running" and r["pid"] == p_run.pid for r in runs), runs
    shot("activity-terminal-and-app-runs")
    return working().replace("\n", " · ")[:200]


@j.step("the live terminal run offers control and streams")
def _():
    js("[...document.querySelectorAll('.activity-row')].find((r) => r.textContent.includes('In the terminal')).click()")
    until(lambda: js("return !!document.querySelector('.run-view')"), "the run's view")
    until(lambda: "Stop" in text_of(d, ".run-header"), "the terminal stop button")
    assert "Send guidance" in text_of(d, ".run-controls")
    assert not js("return !!document.querySelector('.run-view textarea')"), "no message box"
    first = until(lambda: "step" in text_of(d, ".run-view .markdown") and text_of(d, ".run-view .markdown"), "the reply streaming", 30)
    later = until(lambda: len(text_of(d, ".run-view .markdown")) > len(first) and text_of(d, ".run-view .markdown"), "more of the reply", 15)
    shot("run-view-streaming")
    return f"{len(first)} then {len(later)} characters"


@j.step("it finishes, moves to Ended, and the -p answers in full")
def _():
    out, err = p_run.communicate(timeout=90)
    assert p_run.returncode == 0, f"exit {p_run.returncode}: {err[-300:]}"
    assert "step 30." in out, f"the -p answer was cut: {out[-200:]!r}"
    chat_out, _ = chat_run.communicate(timeout=90)
    assert "step 30." in chat_out, f"the terminal chat's answer was cut: {chat_out[-200:]!r}"
    until(lambda: "Finished" in text_of(d, ".run-header"), "the run's view to say it finished", 20)
    assert "Read only" in text_of(d, ".run-header")
    assert not js("return !!document.querySelector('.run-controls input')")
    open_sidebar_entry("Activity")
    ended = until(lambda: "Count to thirty" in text_of(d, ".activity-group:nth-child(4)") and text_of(d, ".activity-group:nth-child(4)"), "the terminal run in Ended", 20)
    assert "Count to thirty" not in working()
    shot("activity-terminal-run-ended")
    return ended.replace("\n", " · ")[:160]


@j.step("Hoje lists what works now, outside runs included")
def _():
    global p_run
    p_run = subprocess.Popen([APP, "-p", PROMPT], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=os.environ.copy())
    nav("chat")
    try:
        until(lambda: "Count to thirty" in text_of(d, ".today-section[data-section='working']"), "the terminal run in Hoje's Working", 30)
    except AssertionError:
        out, err = p_run.communicate(timeout=90)
        raise AssertionError(f"not shown; the -p exited {p_run.returncode}: {err[-300:]!r} {out[-100:]!r}; runs: {invoke(d, 'chat_live_runs')}")
    shot("hoje-working")
    summary = text_of(d, ".today-section[data-section='working']").replace("\n", " · ")[:160]
    open_sidebar_entry("Activity")
    until(lambda: "Count to thirty" in working(), "the new print run in Working", 10)
    js("[...document.querySelectorAll('.activity-group:nth-child(2) .activity-row')].find((r) => r.textContent.includes('Count to thirty')).click()")
    until(lambda: "Stop" in text_of(d, ".run-header"), "Stop on the print run")
    assert "Queue" not in text_of(d, ".run-controls")
    assert "Send next" not in text_of(d, ".run-controls")
    click_text(d, "Stop", ".run-header")
    _, err = p_run.communicate(timeout=30)
    assert p_run.returncode == 3, f"exit {p_run.returncode}: {err[-300:]}"
    until(lambda: "Stopped" in text_of(d, ".run-header"), "the stopped run", 10)
    return summary


d.quit()
sys.exit(1 if j.failed() else 0)
