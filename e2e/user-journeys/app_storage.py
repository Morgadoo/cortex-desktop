"""An app keeps what it saved with `localStorage`: in the chat, the side panel and its own window,
after Cortex is closed and opened again, and no other app sees it, until the person clears it.

    python3 app_storage.py OUT save|reopen

The apps come from the test model's `canvas` call (`[mock:save]`); `reopen` runs in a new start of
Cortex on the same profile."""
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, reply, screenshot, until
from mock_model import SAVER_REPLY
from x11 import press_close, windows

CARD = ".app-stage iframe.app-frame"
PANEL = ".side-panel iframe.app-frame"

d = connect()
js = d.execute_script
j = Journey("app-storage", sys.argv[1], d)


def in_frame(css, script):
    d.switch_to.frame(until(lambda: d.find_element(By.CSS_SELECTOR, css), css))
    try:
        return js(script)
    finally:
        d.switch_to.default_content()


def shows(n, css=CARD):
    until(lambda: in_frame(css, "return document.getElementById('count')?.textContent") == f"count {n}", f"count {n} in {css}", 20)


def add(css=CARD):
    # A click by script: WebDriver's own does not reach into the sandboxed frame.
    in_frame(css, "document.getElementById('add').click()")


def send(text):
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
    box.click()
    box.send_keys(text)
    box.send_keys(Keys.RETURN)
    reply(d, SAVER_REPLY)
    until(lambda: not js("return !!document.querySelector('.send-btn.stop')"), "the reply finished")


def open_panel():
    js("[...document.querySelectorAll('.app-card .canvas-expand')].pop().click()")
    until(lambda: js("return !!document.querySelector(arguments[0])", PANEL), "the side panel")


def menu_item():
    """Opens the panel's "More actions" and gives the text of the saved data entry."""
    js("document.querySelector('.side-panel [title=\"More actions\"]').click()")
    return until(lambda: js("return document.querySelector('.app-saved-data .menu-item')?.textContent"), "the saved data entry", 10)


def first_app():
    js("document.querySelector('.sidebar [data-nav=new]').click()")
    until(lambda: not js("return !!document.querySelector('.app-card')"), "a new chat", 10)
    ids = "return [...document.querySelectorAll('.sidebar .conv-link[data-chat-id]')].map(e => e.dataset.chatId)"
    js("document.querySelector(`.sidebar .conv-link[data-chat-id=\"${arguments[0]}\"]`).click()", js(ids)[-1])
    until(lambda: js("return !!document.querySelector('.app-card')"), "the first chat", 20)


def save():
    @j.step("an app saves what is typed into it, without knowing anything about Cortex")
    def _():
        send("[mock:save] A counter")
        shows(0)
        screenshot(d, j.out / "app-storage-card.png")
        # Twice in one go, and the next step opens the panel with nothing between: the second
        # change may still be on its way to the disk when the panel wants to load.
        in_frame(CARD, "const b = document.getElementById('add'); b.click(); b.click()")

    @j.step("the side panel shows the same data, and says how much there is")
    def _():
        open_panel()
        shows(2, PANEL)
        entry = menu_item()
        screenshot(d, j.out / "app-storage-menu.png")
        js("document.body.click()")
        return entry


def press_close_of_new(before):
    """Presses the close button of the window opened since `before`."""
    press_close(until(lambda: [w for w in windows() if w not in before], "the app's X window")[-1])


def reopen():
    @j.step("after Cortex is closed and opened again the data is there")
    def _():
        js("document.querySelector('.sidebar .conv-link[data-chat-id]').click()")
        shows(2)

    @j.step("another app does not see it")
    def _():
        js("document.querySelector('.sidebar [data-nav=new]').click()")
        send("[mock:save] [mock:other] Another counter")
        shows(0)
        add()
        shows(1)

    @j.step("the app's own window has the same data and saves to it")
    def _():
        first_app()
        open_panel()
        shows(2, PANEL)
        main = d.current_window_handle
        before = windows()
        js("document.querySelector('.side-panel [title=\"Open in a window of its own\"]').click()")
        until(lambda: len(d.window_handles) > 1, "the app's window")
        d.switch_to.window([h for h in d.window_handles if h != main][-1])
        try:
            shows(2, "iframe")
            screenshot(d, j.out / "app-storage-window.png")
            # Two changes and the window closed at once: the last click before closing counts.
            in_frame("iframe", "const b = document.getElementById('add'); b.click(); b.click()")
            press_close_of_new(before)
        finally:
            d.switch_to.window(main)
        js("document.querySelector('.side-panel [title=\"Close\"]').click()")
        first_app()
        shows(4)

    @j.step("what was done just before the panel closed is kept")
    def _():
        open_panel()
        shows(4, PANEL)
        in_frame(PANEL, "const b = document.getElementById('add'); b.click(); b.click()")
        js("document.querySelector('.side-panel [title=\"Close\"]').click()")
        shows(6)
        open_panel()
        shows(6, PANEL)
        js("document.querySelector('.side-panel [title=\"Close\"]').click()")

    @j.step("clearing the saved data starts the app from nothing")
    def _():
        open_panel()
        shows(6, PANEL)
        one_row = "const tops = [...document.querySelector('.side-panel .artifact-head').children].map(e => e.getBoundingClientRect()).filter(r => r.height); return Math.max(...tops.map(r => r.top)) < Math.min(...tops.map(r => r.bottom))"
        assert js(one_row), "the panel's header takes a second row"
        menu_item()
        js("document.querySelector('.app-saved-data .menu-item').click()")
        until(lambda: js("return !!document.querySelector('.modal-backdrop .btn-danger')"), "the question", 10)
        js("document.querySelector('.modal-backdrop .btn-danger').click()")
        shows(0, PANEL)
        add(PANEL)
        shows(1, PANEL)

    @j.step("an older version reads what is saved and writes nothing over it")
    def _():
        js("document.querySelector('.side-panel [title=\"Close\"]').click()")
        send("[mock:change-save] Change the button")
        js("document.querySelector('.side-panel [title=\"Close\"]')?.click()")
        until(lambda: js("return document.querySelectorAll('.app-slot').length") == 2, "both versions", 20)
        shows(1)
        # Scrolled to first: an app starts only where it can be seen.
        old = '.app-slot[data-version="1"] .app-run'
        js("document.querySelector('.chat-scroll').dispatchEvent(new WheelEvent('wheel', {deltaY: -500})); document.querySelector(arguments[0]).scrollIntoView({block: 'center'})", old)
        time.sleep(1)
        js("document.querySelector(arguments[0]).click()", old)
        until(lambda: in_frame(CARD, "return document.getElementById('add')?.textContent") == "Add one", "the first version", 20)
        add()
        shows(2)
        line = until(lambda: js("return document.querySelector('.app-storage-problem')?.textContent"), "the line beside it", 10)
        d.save_screenshot(str(j.out / "app-storage-older.png"))
        js("[...document.querySelectorAll('.app-card .canvas-expand')].pop().click()")
        until(lambda: js("return !!document.querySelector(arguments[0])", PANEL), "the side panel")
        shows(1, PANEL)
        return line

    @j.step("the close button of the app's window keeps the last click")
    def _():
        main = d.current_window_handle
        before = windows()

        def open_window():
            js("document.querySelector('.side-panel [title=\"Open in a window of its own\"]').click()")
            until(lambda: len(d.window_handles) > 1, "the app's window")
            d.switch_to.window([h for h in d.window_handles if h != main][-1])

        def click_and_close(times):
            in_frame("iframe", f"for (let i = 0; i < {times}; i++) document.getElementById('add').click()")
            press_close_of_new(before)
            d.switch_to.window(main)

        open_window()
        shows(1, "iframe")
        click_and_close(2)
        # Asked for again at once: the window stays and works, past the time a closed one would.
        open_window()
        shows(3, "iframe")
        # The app cannot close the window it is in, which would leave it blank.
        in_frame("iframe", "window.close(); parent.close(); top.close()")
        time.sleep(3)
        assert len(d.window_handles) == 2, "the window asked for again went away"
        click_and_close(2)
        # A copy opened at once starts with what that window was still writing.
        js("document.querySelector('.side-panel [title=\"Close\"]').click()")
        open_panel()
        shows(5, PANEL)
        until(lambda: len(d.window_handles) == 1, "the window closed", 10)

        # A page that does not answer is closed all the same.
        open_window()
        shows(5, "iframe")
        js("window.cortexClosing = undefined")
        click_and_close(0)
        until(lambda: len(d.window_handles) == 1, "the silent window closed", 10)


{"save": save, "reopen": reopen}[sys.argv[2]]()
d.quit()
sys.exit(1 if j.failed() else 0)
