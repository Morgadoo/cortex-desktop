"""A first-person game made in a chat: it captures the mouse only after a click or a
keyboard start (Enter, Space), moving the mouse turns, Esc gives the mouse back without doing
anything else in Cortex, and the game cannot take it again by itself. Leaving the chat releases it,
and the app's own window behaves the same.

    python3 app_mouse.py OUT

The game comes from the test model's `canvas` call (`[mock:game]`). The clicks, moves and keys are
X events sent with `xdotool`, as a person's are: WebKit hands WebDriver's own straight to the
page, past the window, where Cortex does not take them for a click."""
import subprocess
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, reply, screenshot, text_of, until
from mock_model import GAME_REPLY, GAME_TITLE
from x11 import press_close

SANDBOX = "allow-scripts allow-forms allow-modals allow-pointer-lock"
HINT = "Press Esc to get your mouse back."
CARD = ".app-stage iframe.app-frame"

d = connect()
js = d.execute_script
j = Journey("app-mouse", sys.argv[1], d)


def xdo(*args):
    out = subprocess.run(["xdotool", *args], check=True, capture_output=True, text=True).stdout
    time.sleep(0.3)
    return out


def window_at(name):
    """The newest visible window whose title holds `name`, and where it is on the display."""
    # Once, on CI, the search found nothing just after another window was asked to close, although
    # Cortex's was there. Why is not known, so what xdotool says is kept for the next time.
    said = []

    def find():
        ran = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", name], check=False, capture_output=True, text=True)
        said[:] = [f"exit {ran.returncode}: {ran.stderr.strip()}"]
        return ran.stdout.split()

    try:
        window = until(find, f"a window named {name!r}", 10)[-1]
    except Exception as e:
        raise AssertionError(f"{e}; xdotool: {said}") from e
    if said != ["exit 0: "]:
        print(f"note  app-mouse: xdotool, looking for {name!r}: {said}", flush=True)
    place = dict(line.split("=") for line in xdo("getwindowgeometry", "--shell", window).split())
    return window, int(place["X"]), int(place["Y"])


def in_frame(css, script):
    d.switch_to.frame(until(lambda: d.find_element(By.CSS_SELECTOR, css), css))
    try:
        return js(script)
    finally:
        d.switch_to.default_content()


def state(css=CARD):
    return in_frame(css, "return document.getElementById('state').textContent")


def number(element, css=CARD):
    return int(in_frame(css, f"return document.getElementById('{element}').textContent").split()[-1])


def click_play(css=CARD):
    """A real click on the game's button, which sits at the top middle of its frame."""
    js("document.querySelector(arguments[0]).scrollIntoView({block: 'center'})", css)
    time.sleep(0.5)
    x, y, width = js("const r = document.querySelector(arguments[0]).getBoundingClientRect(); return [r.x, r.y, r.width]", css)
    _, left, top = window_at("Cortex v")
    xdo("mousemove", str(left + int(x + width / 2)), str(top + int(y) + 56))
    xdo("click", "1")


def capture(css=CARD):
    click_play(css)
    until(lambda: state(css) == "captured", "the mouse captured", 10)


def streaming():
    return js("return !!document.querySelector('.send-btn.stop')")


def send(text):
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
    box.click()
    box.send_keys(text)
    box.send_keys(Keys.RETURN)


def frame_rate(css):
    """Frames drawn in a second inside the frame (the virtual display has no GPU)."""
    d.switch_to.frame(d.find_element(By.CSS_SELECTOR, css))
    try:
        d.set_script_timeout(10)
        return d.execute_async_script(
            "const done = arguments[0]; let n = 0; const start = performance.now();"
            "requestAnimationFrame(function f(t) { n++; if (t - start < 1000) requestAnimationFrame(f); else done(Math.round(n * 1000 / (t - start))); });")
    finally:
        d.switch_to.default_content()


@j.step("a game made in a chat cannot take the mouse before a click")
def _():
    send("[mock:game] Make a game where I look around")
    reply(d, GAME_REPLY)
    until(lambda: js("return !!document.querySelector(arguments[0])", CARD), "the app card")
    assert js("return document.querySelector(arguments[0]).getAttribute('sandbox')", CARD) == SANDBOX
    assert text_of(d, ".app-card .app-mouse-hint") == HINT
    until(lambda: number("refused") == 1, "the capture with no click refused", 10)
    assert state() == "free"


@j.step("a click captures the mouse and moving it turns")
def _():
    capture()
    xdo("mousemove_relative", "60", "0")
    xdo("mousemove_relative", "40", "10")
    until(lambda: number("turn") > 0, "the game to turn", 10)
    screenshot(d, j.out / "app-mouse-light.png")
    return f"turned {number('turn')}, {frame_rate(CARD)} frames a second in the card"


@j.step("Esc gives the mouse back, the reply goes on, and the game cannot take it again")
def _():
    xdo("key", "Escape")
    until(lambda: state() == "free", "the mouse free", 10)
    send("[mock:slow] And tell me about it")
    until(streaming, "a reply streaming", 20)
    capture()
    refused = number("refused")
    xdo("key", "Escape")
    # The game asks again 200 ms after this Esc, which the engine alone would grant.
    until(lambda: number("refused") > refused, "the capture after Esc refused", 10)
    assert state() == "free", state()
    assert streaming(), "the Esc that released the mouse stopped the reply"
    js("document.querySelector('.send-btn.stop').click()")
    until(lambda: not streaming(), "the reply stopped", 20)


@j.step("a game started from the keyboard, with Enter or Space, captures it too")
def _():
    for key in ("Return", "space"):
        js("document.querySelector(arguments[0]).focus()", CARD)
        in_frame(CARD, "play.focus()")
        xdo("key", key)
        until(lambda: state() == "captured", f"the mouse captured after {key}", 10)
        refused = number("refused")
        xdo("key", "Escape")
        until(lambda: number("refused") > refused, "the capture after Esc refused", 10)
        assert state() == "free", state()


@j.step("the expanded view captures it too, and Esc leaves the view open")
def _():
    js("document.querySelector('.app-card .canvas-expand').click()")
    panel = ".side-panel iframe.app-frame"
    until(lambda: js("return !!document.querySelector('.side-panel [title=\"Full screen\"]')"), "the side panel")
    js("document.querySelector('.side-panel [title=\"Full screen\"]').click()")
    large = ".app-modal iframe.app-frame"
    until(lambda: number("refused", large) == 1, "the game in the expanded view", 20)
    assert text_of(d, ".app-modal .app-mouse-hint") == HINT
    capture(large)
    rate = frame_rate(large)
    xdo("key", "Escape")
    until(lambda: state(large) == "free", "the mouse free", 10)
    assert js("return !!document.querySelector('.app-modal')"), "Esc closed the view as well"
    js("document.querySelector('.app-modal').closest('.modal-backdrop').dispatchEvent(new MouseEvent('mousedown', {bubbles: true}))")
    until(lambda: not js("return !!document.querySelector('.app-modal')"), "the view closed", 10)
    until(lambda: number("refused", panel) >= 1, "the game in the side panel", 10)
    return f"{rate} frames a second in the expanded view"


@j.step("the app's own window captures it and Esc gives it back")
def _():
    main = d.current_window_handle
    js("document.querySelector('.side-panel [title=\"Open in a window of its own\"]').click()")
    until(lambda: len(d.window_handles) > 1, "the app's window")
    d.switch_to.window([h for h in d.window_handles if h != main][-1])
    try:
        until(lambda: number("refused", "iframe") == 1, "the game in its window", 20)
        assert js("return document.querySelector('iframe').getAttribute('sandbox')") == SANDBOX
        assert js("return document.querySelector('p').textContent") == HINT
        window, left, top = window_at(GAME_TITLE)
        xdo("windowfocus", window)
        width = js("return innerWidth")
        xdo("mousemove", str(left + width // 2), str(top + int(js("return document.querySelector('iframe').getBoundingClientRect().y")) + 56))
        xdo("click", "1")
        until(lambda: state("iframe") == "captured", "the mouse captured", 10)
        screenshot(d, j.out / "app-mouse-window.png")
        xdo("key", "Escape")
        until(lambda: state("iframe") == "free", "the mouse free", 10)
        # Closed with its button: the chat runs the game again only once its window is gone.
        press_close(int(window))
    finally:
        d.switch_to.window(main)
        xdo("windowfocus", window_at("Cortex v")[0])


@j.step("leaving the chat releases the mouse, in the dark theme too")
def _():
    js("localStorage.setItem('theme', 'dark'); location.reload()")
    until(lambda: js("return document.documentElement.dataset.theme === 'dark' && !!document.querySelector('.sidebar [data-nav=new]')"), "the dark theme", 20)
    if not js("return !!document.querySelector(arguments[0])", CARD):
        js("document.querySelector('.sidebar .conv-link[data-chat-id]').click()")
    until(lambda: js("return !!document.querySelector(arguments[0])", CARD), "the app card", 20)
    until(lambda: number("refused") >= 1, "the game", 20)
    capture()
    screenshot(d, j.out / "app-mouse-dark.png")
    js("window.moves = 0; addEventListener('mousemove', () => window.moves++, true); document.querySelector('.sidebar [data-nav=new]').click()")
    until(lambda: not js("return !!document.querySelector(arguments[0])", CARD), "the chat left", 10)
    time.sleep(0.5)
    xdo("mousemove", "300", "300")
    xdo("mousemove", "500", "400")
    until(lambda: js("return window.moves") > 0, "the page to see the mouse again", 10)


d.quit()
sys.exit(1 if j.failed() else 0)
