"""An app gives the person a file with a download link, written as models write it: a click in the
app opens the system's save dialog, and nothing else does.

    python3 app_downloads.py OUT

The app comes from the test model's `canvas` call (`[mock:export]`). The clicks and keys are X
events sent with `xdotool`, as a person's are."""
import subprocess
import sys
import time
from pathlib import Path

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, reply, screenshot, until
from mock_model import EXPORTER_REPLY

CARD = ".app-stage iframe.app-frame"
PANEL = ".side-panel iframe.app-frame"

d = connect()
js = d.execute_script
j = Journey("app-downloads", sys.argv[1], d)
saved = (j.out / "saved-expenses.csv").resolve()


def xdo(*args):
    out = subprocess.run(["xdotool", *args], capture_output=True, text=True).stdout
    time.sleep(0.3)
    return out


def windows():
    return set(xdo("search", "--onlyvisible", "--name", ".").split())


def click(x, y):
    """A real click at a point of Cortex's page."""
    window = xdo("search", "--onlyvisible", "--name", "Cortex v").split()[-1]
    place = dict(line.split("=") for line in xdo("getwindowgeometry", "--shell", window).split())
    xdo("mousemove", str(int(place["X"]) + int(x)), str(int(place["Y"]) + int(y)))
    xdo("click", "1")


def centre(css):
    return js("const r = document.querySelector(arguments[0]).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]", css)


def click_in_app(element, css=PANEL):
    left, top = js("const r = document.querySelector(arguments[0]).getBoundingClientRect(); return [r.x, r.y]", css)
    d.switch_to.frame(d.find_element(By.CSS_SELECTOR, css))
    x, y = js("const r = document.getElementById(arguments[0]).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]", element)
    d.switch_to.default_content()
    click(left + x, top + y)


def no_dialog(before, seconds=4):
    time.sleep(seconds)
    assert windows() <= before, "a window opened: " + str([xdo("getwindowname", w) for w in windows() - before])


def dialog(before):
    new = until(lambda: windows() - before, "the save dialog", 10)
    time.sleep(1)
    return new


def closed(before):
    until(lambda: windows() <= before, "the dialog closed", 10)
    # The click that opened it must have expired before the next one counts.
    time.sleep(6)


@j.step("an app that starts a download by itself opens no dialog")
def _():
    before = windows()
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
    box.click()
    box.send_keys("[mock:export] My expenses")
    box.send_keys(Keys.RETURN)
    reply(d, EXPORTER_REPLY)
    until(lambda: js("return !!document.querySelector(arguments[0])", CARD), "the app", 20)
    no_dialog(before)


@j.step("nor right after a click in Cortex that opens it")
def _():
    before = windows()
    click(*centre(".app-card .canvas-expand"))
    until(lambda: js("return !!document.querySelector(arguments[0])", PANEL), "the side panel")
    no_dialog(before)


@j.step("the export button opens the system's save dialog, and confirming writes the file")
def _():
    before = windows()
    click_in_app("export")
    dialog(before)
    screenshot(d, j.out / "app-downloads-dialog.png")
    xdo("key", "ctrl+a")
    xdo("type", "--delay", "20", str(saved))
    xdo("key", "Return")
    closed(before)
    assert saved.read_text(encoding="utf-8-sig") == "date;amount\n2026-12-23;12.50\n", saved.read_bytes()
    screenshot(d, j.out / "app-downloads-saved.png")


@j.step("a link to a script is suggested as text, and cancelling writes nothing")
def _():
    before = windows()
    click_in_app("launcher")
    dialog(before)
    screenshot(d, j.out / "app-downloads-script.png")
    xdo("key", "Escape")
    closed(before)


d.quit()
sys.exit(1 if j.failed() else 0)
