"""Only one app runs in a chat: a redrawn reply keeps it as it is, a newer app takes over, an older
one runs on request, and the side panel does not start a second copy.

    python3 one_app.py OUT

The apps come from the test model's `canvas` call (`[mock:game]`)."""
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, reply, screenshot, until
from mock_model import GAME_REPLY, REPLY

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
    send("[mock:game] Make another one")
    until(lambda: len(js(CARDS)) == 2, "the second card", 30)
    second = [c for c in js(CARDS) if c != first][0]
    one_frame(second, "only the newer app running")
    until(lambda: not js("return !!document.querySelector('.send-btn.stop')"), "the reply finished")
    assert js("return document.querySelectorAll('.app-slot:not(.running) .app-run').length") == 1
    # A wheel first, or the chat goes on following its end.
    js("const s = document.querySelector('.chat-scroll'); s.dispatchEvent(new WheelEvent('wheel', {deltaY: -500})); document.querySelector('.app-slot:not(.running)').scrollIntoView({block: 'center'})")
    time.sleep(1)
    screenshot(d, j.out / "one-app.png")
    js("document.querySelector('.app-slot:not(.running) .app-run').click()")
    one_frame(first, "the older app running instead")


@j.step("opening the chat again starts only the newest")
def _():
    second = js(CARDS)[-1]
    js("location.reload()")
    until(lambda: js("return !!document.querySelector('.sidebar [data-nav=new]')"), "the window", 20)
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


d.quit()
sys.exit(1 if j.failed() else 0)
