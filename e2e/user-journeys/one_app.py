"""Only one app runs in a chat: a redrawn reply keeps it as it is, a newer app takes over, an older
one runs on request, and the side panel does not start a second copy.

    python3 one_app.py OUT

The apps come from the test model's `canvas` call (`[mock:game]`)."""
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, in_view_from_the_top, reply, screenshot, until
from mock_model import GAME_REPLY, REPLY
from x11 import press_close, windows

FRAMES = "return [...document.querySelectorAll('iframe.app-frame')].map(f => f.dataset.app)"
CARDS = "return [...document.querySelectorAll('.app-card[data-canvas]')].map(c => c.dataset.canvas)"

d = connect()
js = d.execute_script
j = Journey("one-app", sys.argv[1], d)


def send(text):
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
    box.click()
    box.send_keys(text)
    box.send_keys(Keys.RETURN)


def one_frame(app, what):
    until(lambda: js(FRAMES) == [app], what, 20)


def mark(script):
    d.switch_to.frame(d.find_element(By.CSS_SELECTOR, ".app-stage iframe.app-frame"))
    try:
        return js(script)
    finally:
        d.switch_to.default_content()


@j.step("an app keeps running as it is while the chat goes on")
def _():
    # Every chat opened makes its own stage; count what stays listening to the window.
    js("const add = window.addEventListener, remove = window.removeEventListener, on = new Set(); let added = 0;"
       "window.addEventListener = function (t, f, o) { if (t === 'cortex:app-window') { on.add(f); added++ } return add.call(this, t, f, o) };"
       "window.removeEventListener = function (t, f, o) { if (t === 'cortex:app-window') on.delete(f); return remove.call(this, t, f, o) };"
       "window.stagesListening = () => on.size; window.stagesStarted = () => added")
    send("[mock:game] Make a game where I look around")
    reply(d, GAME_REPLY)
    until(lambda: len(js(FRAMES)) == 1, "the app running")
    until(lambda: mark("return document.readyState") == "complete", "the app loaded")
    mark("window.kept = 'yes'")
    send("And say something")
    reply(d, REPLY)
    assert mark("return window.kept") == "yes", "the app was loaded again"
    assert len(js(FRAMES)) == 1


@j.step("a newer app takes over, and the older card offers to run again")
def _():
    first = js(FRAMES)[0]
    assert js("return document.querySelector('.app-card .app-mouse-hint').hidden") is False
    send("[mock:game] Make another one")
    until(lambda: len(js(CARDS)) == 2, "the second card", 30)
    second = [c for c in js(CARDS) if c != first][0]
    one_frame(second, "only the newer app running")
    until(lambda: not js("return !!document.querySelector('.send-btn.stop')"), "the reply finished")
    assert js("return document.querySelectorAll('.app-slot:not(.running) .app-run').length") == 1
    # The older card folding moves the page: the newer one stays in view, from its title on.
    in_view_from_the_top(d, ".app-card")
    heights = js("return [...document.querySelectorAll('.app-slot')].map(s => s.offsetHeight)")
    assert heights[0] < 80 and heights[1] == 480, heights
    assert js("return [...document.querySelectorAll('.app-card .app-mouse-hint')].map(h => h.hidden)") == [True, False]
    # A wheel first, or the chat goes on following its end.
    js("const s = document.querySelector('.chat-scroll'); s.dispatchEvent(new WheelEvent('wheel', {deltaY: -500})); document.querySelector('.app-slot:not(.running)').scrollIntoView({block: 'center'})")
    time.sleep(1)
    screenshot(d, j.out / "one-app.png")
    top = "return document.querySelector('.app-card[data-canvas] .canvas-head').getBoundingClientRect().top"
    before = js(top)
    js("document.querySelector('.app-slot:not(.running) .app-run').click()")
    one_frame(first, "the older app running instead")
    time.sleep(0.5)
    moved = js(top) - before
    assert abs(moved) <= 2, f"the pressed card moved by {moved}"
    screenshot(d, j.out / "one-app-older.png")
    return f"cards {heights} px high; the pressed card moved by {moved} px"


@j.step("chats left behind stop listening to the window")
def _():
    for _ in range(4):
        js("document.querySelector('.sidebar [data-nav=new]').click()")
        until(lambda: not js("return !!document.querySelector('.app-card')"), "the chat left", 10)
        js("document.querySelector('.sidebar .conv-link[data-chat-id]').click()")
        until(lambda: len(js(CARDS)) == 2, "the chat again", 20)
        time.sleep(0.5)
    listening, started = js("return [window.stagesListening(), window.stagesStarted()]")
    # Each opening makes a stage of its own, so without removing them these would be equal.
    assert started >= 4 and listening <= 1, f"{listening} of {started} stages still listen"
    return f"{listening} of {started} stages still listen after opening the chat four times"


@j.step("opening the chat again starts only the newest")
def _():
    second = js(CARDS)[-1]
    js("location.reload()")
    until(lambda: js("return !!document.querySelector('.sidebar [data-nav=new]')"), "the window", 20)
    # The list of chats is drawn after the window.
    until(lambda: js("return !!document.querySelector('.app-card, .sidebar .conv-link[data-chat-id]')"), "the chats", 20)
    if not js("return !!document.querySelector('.app-card')"):
        js("document.querySelector('.sidebar .conv-link[data-chat-id]').click()")
    until(lambda: len(js(CARDS)) == 2, "both cards", 20)
    one_frame(second, "the newest app running alone")


@j.step("the side panel shows it without a second copy")
def _():
    js("[...document.querySelectorAll('.app-card .canvas-expand')].pop().click()")
    until(lambda: js("return !!document.querySelector('.side-panel iframe.app-frame')"), "the side panel")
    until(lambda: len(js(FRAMES)) == 1, "one copy", 10)
    assert js("return !document.querySelector('.app-stage')")


@j.step("an older version runs as that version was, not as the app is now")
def _():
    js("document.querySelector('.side-panel [title=\"Close\"]').click()")
    send("[mock:change-game] Change the button")
    # The call named neither kind nor title: the card is still the app's, not a document's.
    until(lambda: len(js(CARDS)) == 3, "the app card of the new version", 30)
    assert js("return [...document.querySelectorAll('.app-card[data-canvas] .canvas-title')].map(t => t.textContent)")[-1] == "Look around"
    until(lambda: not js("return !!document.querySelector('.send-btn.stop')"), "the reply finished")
    # The change opens in the side panel for review; the chat's apps run once it is closed.
    js("document.querySelector('.side-panel [title=\"Close\"]')?.click()")

    def button():
        d.switch_to.frame(until(lambda: d.find_element(By.CSS_SELECTOR, ".app-stage iframe.app-frame"), "the app running"))
        try:
            return js("return document.getElementById('play')?.textContent")
        finally:
            d.switch_to.default_content()

    until(lambda: button() == "Play again", "the new version running", 20)
    # Three cards: the first app's, and the second one's two versions, of which the earlier is one row.
    head = "return [...document.querySelectorAll('.app-card[data-canvas]')].map(c => [c.querySelector('.canvas-head').offsetHeight > 0, c.querySelector('.canvas-expand').offsetHeight > 0])"
    assert js(head) == [[True, True], [False, False], [True, True]], js(head)
    row = js("return document.querySelector('.app-card.earlier').offsetHeight")
    assert row < 60, row
    screenshot(d, j.out / "one-app-earlier.png")
    old = f".app-slot[data-app=\"{js(CARDS)[-1]}\"][data-version=\"1\"] .app-run"
    # A person scrolls to the card before pressing it: an app starts only where it can be seen.
    js("document.querySelector('.chat-scroll').dispatchEvent(new WheelEvent('wheel', {deltaY: -500})); document.querySelector(arguments[0]).scrollIntoView({block: 'center'})", old)
    time.sleep(1)
    js("document.querySelector(arguments[0]).click()", old)
    until(lambda: button() == "Click to play", "the first version running", 20)
    assert js(head)[1] == [True, True], "the version that runs has its whole card back"


@j.step("an app in its own window is not started again in the chat, and comes back with what it saved")
def _():
    # A fresh page, so that the newest card is the one that runs.
    js("location.reload()")
    until(lambda: js("return !!document.querySelector('.sidebar [data-nav=new]')"), "the window", 20)
    until(lambda: js("return !!document.querySelector('.app-card, .sidebar .conv-link[data-chat-id]')"), "the chats", 20)
    if not js("return !!document.querySelector('.app-card')"):
        js("document.querySelector('.sidebar .conv-link[data-chat-id]').click()")
    until(lambda: len(js(CARDS)) == 3, "the three cards", 20)
    app, main = js(CARDS)[-1], d.current_window_handle
    one_frame(app, "the newest app running")
    before = set(windows())
    js("[...document.querySelectorAll('.app-card .canvas-expand')].pop().click()")
    until(lambda: js("return !!document.querySelector('.side-panel iframe.app-frame')"), "the side panel")
    js("document.querySelector('.side-panel [title=\"Open in a window of its own\"]').click()")
    until(lambda: len(d.window_handles) > 1, "the app's window")
    js("document.querySelector('.side-panel [title=\"Close\"]').click()")
    until(lambda: js(FRAMES) == [], "no copy left in the main window", 10)
    # Every frame made from here on, however short its life.
    watch = ("window.started = []; new MutationObserver((all) => all.forEach((m) => m.addedNodes.forEach((n) => {"
             " if (n.nodeType === 1 && (n.matches('iframe.app-frame') || n.querySelector('iframe.app-frame'))) window.started.push(1) })))"
             ".observe(document.body, {subtree: true, childList: true})")
    js(watch)
    js("document.querySelector('.sidebar [data-nav=new]').click()")
    until(lambda: not js("return !!document.querySelector('.app-card')"), "the chat left", 10)
    js("document.querySelector('.sidebar .conv-link[data-chat-id]').click()")
    until(lambda: len(js(CARDS)) == 3, "the chat again", 20)
    until(lambda: js("return [...document.querySelectorAll('.app-slot')].every((s) => s.offsetHeight < 80)"), "both cards in one row", 10)
    time.sleep(1)
    assert js("return window.started.length") == 0, "a copy was started beside the window"
    js("[...document.querySelectorAll('.app-run')].pop().click()")
    time.sleep(1)
    assert js("return window.started.length") == 0, "Run this version started a copy beside the window"
    d.switch_to.window([h for h in d.window_handles if h != main][-1])
    try:
        d.switch_to.frame(until(lambda: d.find_element(By.CSS_SELECTOR, "iframe"), "the app in its window"))
        until(lambda: js("return !!document.getElementById('play')"), "the app loaded")
        js("localStorage.setItem('last', 'saved in the window')")
        d.switch_to.default_content()
        press_close(until(lambda: [w for w in windows() if w not in before], "the app's X window")[-1])
    finally:
        d.switch_to.window(main)
    one_frame(app, "the card running once the window is closed")
    until(lambda: mark("return document.readyState") == "complete", "the app loaded")
    until(lambda: mark("return localStorage.getItem('last')") == "saved in the window", "the last value", 10)


d.quit()
sys.exit(1 if j.failed() else 0)
