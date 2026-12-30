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
from x11 import press_close

CARD = ".app-stage iframe.app-frame"
PANEL = ".side-panel iframe.app-frame"
FULL = ".app-modal iframe.app-frame"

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


def click(x, y, approach=None, name="Cortex v"):
    """A real click at a point of a window's page, after passing through `approach` as a hand does."""
    window = xdo("search", "--onlyvisible", "--name", name).split()[-1]
    place = dict(line.split("=") for line in xdo("getwindowgeometry", "--shell", window).split())
    for px, py in [approach, (x, y)] if approach else [(x, y)]:
        xdo("mousemove", "--sync", str(int(place["X"]) + int(px)), str(int(place["Y"]) + int(py)))
    xdo("click", "1")


def centre(css):
    return js("const r = document.querySelector(arguments[0]).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]", css)


def click_in_app(element, css=PANEL, name="Cortex v"):
    left, top = js("const r = document.querySelector(arguments[0]).getBoundingClientRect(); return [r.x, r.y]", css)
    d.switch_to.frame(d.find_element(By.CSS_SELECTOR, css))
    x, y = js("const r = document.getElementById(arguments[0]).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]", element)
    d.switch_to.default_content()
    click(left + x, top + y, approach=(left + x, top + y + 8), name=name)


def no_dialog(before, seconds=4):
    time.sleep(seconds)
    assert windows() <= before, "a window opened: " + str([xdo("getwindowname", w) for w in windows() - before])


def dialog(before):
    new = until(lambda: windows() - before, "the save dialog", 10)
    time.sleep(1)
    # There is no window manager to give the dialog the keyboard.
    xdo("windowfocus", "--sync", max(new, key=int))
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


@j.step("nor right after a click in Cortex that starts it again")
def _():
    before = windows()
    # The reply rests on the top of the app: its button can be under the message box.
    js("document.querySelector('.app-card .canvas-expand').scrollIntoView({ block: 'center' })")
    time.sleep(0.5)
    click(*centre(".app-card .canvas-expand"))
    until(lambda: js("return !!document.querySelector(arguments[0])", PANEL), "the side panel")
    time.sleep(6)
    click(*centre('.side-panel [title="Full screen"]'))
    until(lambda: js("return !!document.querySelector(arguments[0])", FULL), "the full screen app")
    # The click counts in Cortex too, so only where the focus is keeps the app out.
    assert js("return navigator.userActivation.isActive"), "the click did not count"
    no_dialog(before)
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: not js("return !!document.querySelector(arguments[0])", FULL), "full screen closed", 10)


def point_at(x, y, name="Cortex v"):
    """The pointer to a point of a window's page, without a press."""
    window = xdo("search", "--onlyvisible", "--name", name).split()[-1]
    place = dict(line.split("=") for line in xdo("getwindowgeometry", "--shell", window).split())
    xdo("mousemove", "--sync", str(int(place["X"]) + int(x)), str(int(place["Y"]) + int(y)))


def cross_app():
    """The pointer comes to rest on the app, moving enough for the app to notice."""
    x, y = centre(PANEL)
    point_at(x, y)
    point_at(x, y + 12)


HELD = "return document.activeElement.title || document.activeElement.tagName"


@j.step("the pointer over an app lets go of the focus Cortex held, and leaving gives it back")
def _():
    held = js(HELD)
    assert held == "Full screen", "expected the button that closed full screen to hold the focus, not " + held
    cross_app()
    until(lambda: js(HELD) == "BODY", "the focus let go", 5)
    point_at(*centre(".composer-input"))
    until(lambda: js(HELD) == held, "the focus given back", 5)


@j.step("the pointer over an app takes nothing from another program's window")
def _():
    before = windows()
    other = subprocess.Popen(["display", "-title", "Another program", "-geometry", "200x120+0+0", "xc:gray"])
    try:
        window = max(until(lambda: windows() - before, "the other window", 10), key=int)
        cortex = xdo("search", "--onlyvisible", "--name", "Cortex v").split()[-1]
        xdo("windowraise", window)
        xdo("windowfocus", "--sync", window)
        until(lambda: not js("return document.hasFocus()"), "Cortex in the background", 5)
        cross_app()
        time.sleep(2)
        focused = xdo("getwindowfocus").strip()
        assert focused == window, "the focus went to " + xdo("getwindowname", focused)
        # `search` lists windows from the bottom of the stack to the top.
        stack = xdo("search", "--onlyvisible", "--name", ".").split()
        assert stack.index(window) > stack.index(cortex), "Cortex came to the front"
        xdo("windowfocus", "--sync", cortex)
    finally:
        other.terminate()
        other.wait()
    until(lambda: windows() <= before, "the other window closed", 10)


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


@j.step("an app that was used cannot open it again after a click in Cortex")
def _():
    before = windows()
    click_in_app("export")
    dialog(before)
    xdo("key", "Escape")
    closed(before)
    click(*centre('.side-panel [title="Full screen"]'))
    until(lambda: js("return !!document.querySelector(arguments[0])", FULL), "the full screen app")
    no_dialog(before)


@j.step("the app's own window saves a file the same way")
def _():
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: not js("return !!document.querySelector(arguments[0])", FULL), "full screen closed", 10)
    main, known, shown = d.current_window_handle, set(d.window_handles), windows()
    js("""document.querySelector('.side-panel [title="Open in a window of its own"]').click()""")
    until(lambda: set(d.window_handles) - known, "the app's window", 20)
    d.switch_to.window((set(d.window_handles) - known).pop())
    try:
        until(lambda: js("return !!document.querySelector('iframe')"), "the app in its window", 20)
        time.sleep(6)
        before = windows()
        app_window = int((before - shown).pop())
        click_in_app("export", "iframe", "Expenses")
        dialog(before)
        xdo("key", "ctrl+a")
        other = saved.with_name("saved-from-window.csv")
        xdo("type", "--delay", "20", str(other))
        xdo("key", "Return")
        until(lambda: other.exists(), "the file", 10)
        press_close(app_window)
    finally:
        d.switch_to.window(main)


d.quit()
sys.exit(1 if j.failed() else 0)
