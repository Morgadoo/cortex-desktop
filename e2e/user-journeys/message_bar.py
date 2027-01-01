"""The buttons of the message bar and the title bar stay while they are drawn again: with a real
mouse and keyboard.

    python3 message_bar.py OUT

A reply that starts or ends draws the bar many times in a fraction of a second. A press that began
before a drawing counts, the focus and an open menu stay, and each button acts on the chat, the
model, the project and Private as they are now. The one exception is on purpose: a press that
began on Send does nothing once Stop is there, nor the other way round, nor in another chat."""
import os
import sys
import time

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_css, click_text, connect, invoke, model_calls, reply, text_of, until

ADD = ".bar-left .icon-btn"
MODE = ".mode-pill"
MODEL = ".model-btn:not(.harness-btn)"
SEND = ".send-btn:not(.stop):not(.mic)"
STOP = ".send-btn.stop"
MIC = ".send-btn.mic"

d = connect()
js = d.execute_script
j = Journey("message-bar", sys.argv[1], d)


def there(css):
    return js("return !!document.querySelector(arguments[0])", css)


def draw():
    """One drawing of the whole page, as when a reply ends. What the bar's first button does is new each time."""
    js("document.querySelector('.composer .bar-left .icon-btn').onclick.before = true; window.dispatchEvent(new Event('chat:conversations-changed'))")
    until(lambda: js("return !document.querySelector('.composer .bar-left .icon-btn').onclick.before"), "a drawing", 10)


def press(css, between=draw):
    """The real button of the mouse goes down on `css`, `between` happens, and it goes up at the same place."""
    at = until(lambda: d.find_element(By.CSS_SELECTOR, ".composer " + css), css, 10)
    ActionChains(d).move_to_element(at).click_and_hold().perform()
    between()
    ActionChains(d).release().perform()
    time.sleep(0.4)


def box():
    return d.find_element(By.CSS_SELECTOR, "textarea.composer-input")


def write(text):
    js("const b = document.querySelector('textarea.composer-input'); b.focus(); b.value = arguments[0]; b.dispatchEvent(new Event('input'))", text)


def enter():
    """Enter in the message box, while the mouse is held: the driver would release it for a key of its own."""
    js("document.querySelector('textarea.composer-input').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', cancelable: true, bubbles: true }))")


def no_menu():
    js("document.body.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))")
    until(lambda: not there(".popover:not(.leaving)"), "the menu to close", 5)


def open_new(project=None):
    js("document.querySelector('.sidebar [data-nav=new]').click()")
    until(lambda: there(".home textarea.composer-input") and not there(".turn"), "a new chat", 10)
    time.sleep(0.5)


# By what they were asked first: the model gives them titles of its own.
chats = {}


def started_with(words):
    """Keeps the id of the chat on the screen, which `words` began."""
    until(lambda: words in text_of(d, ".transcript"), f"the chat {words}", 20)
    chats[words] = js("return document.querySelector('.transcript').dataset.chat")


def open_chat(words):
    until(lambda: there(f".sidebar [data-chat-id='{chats[words]}']"), f"the row of {words}", 10)
    js("document.querySelector(arguments[0]).click()", f".sidebar [data-chat-id='{chats[words]}']")
    until(lambda: words in text_of(d, ".transcript"), f"the chat {words}", 10)
    time.sleep(0.5)


def asked(words):
    return [c for c in model_calls() if c["stream"] and words in c["user"]]


def start(words):
    """A new chat whose reply goes on for three quarters of a minute."""
    open_new()
    write(f"{words} [mock:slow]")
    enter()
    until(lambda: there(STOP) and "step 1" in text_of(d, ".turn.live"), "the reply under way", 20)
    started_with(words)


def stop():
    if there(STOP):
        click_css(d, STOP)
    until(lambda: not there(STOP), "the reply to stop", 20)


def chat(words):
    return next(c for c in invoke(d, "chat_list_conversations") if c["id"] == chats[words])


for words in ("Water the plants", "Feed the cat"):
    open_new()
    write(words)
    enter()
    reply(d, "Hello from the test model")
    started_with(words)


@j.step("a press that began before a drawing counts, on every button of the bar")
def _():
    lost = []
    def opens(css, menu):
        press(css)
        if not there(f".popover:not(.leaving) {menu}"):
            lost.append(css)
        no_menu()
    open_chat("Water the plants")
    opens(ADD, ".plus-menu")
    opens(MODE, ".mode-menu")
    opens(MODEL, ".model-menu")
    press(".bar-right .icon-btn[title='Expand the editor']")
    if not there(".composer.expanded"):
        lost.append("expand")
    else:
        click_css(d, ".bar-right .icon-btn[title='Shrink the editor']")
    write("And the roses")
    press(SEND)
    if not asked("And the roses"):
        lost.append("send")
        write("")
    else:
        reply(d, "Hello from the test model")
    start("Count the chairs")
    press(STOP)
    time.sleep(1)
    if there(STOP):
        lost.append("stop")
    stop()
    assert not lost, f"lost: {lost}"


@j.step("what a button shows can change under the press, and its menu opens with what is so now")
def _():
    open_chat("Water the plants")
    write("x")
    before = text_of(d, ".composer " + MODE)
    def another_mode():
        js("document.querySelector('textarea.composer-input').dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, cancelable: true, bubbles: true }))")
        until(lambda: text_of(d, ".composer " + MODE) != before, "the other mode", 5)
    press(MODE, another_mode)
    now = text_of(d, ".composer " + MODE)
    assert there(".popover:not(.leaving) .mode-menu"), "the menu did not open"
    assert text_of(d, ".mode-item.selected strong") == now, f"{now} is not the one marked"
    no_menu()
    js("document.querySelector('textarea.composer-input').dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, cancelable: true, bubbles: true }))")
    until(lambda: text_of(d, ".composer " + MODE) == before, "the first mode again", 5)
    write("")


@j.step("the focus stays on a button that is drawn again, and Enter works there")
def _():
    open_chat("Water the plants")
    lost = []
    for css, menu in ((ADD, ".plus-menu"), (MODE, ".mode-menu"), (MODEL, ".model-menu")):
        js("document.querySelector(arguments[0]).focus()", ".composer " + css)
        draw()
        if not js("return document.activeElement?.matches(arguments[0])", ".composer " + css):
            lost.append(css)
            continue
        ActionChains(d).send_keys(Keys.RETURN).perform()
        until(lambda: there(f".popover:not(.leaving) {menu}"), menu, 5)
        no_menu()
    assert not lost, f"the focus was lost on {lost}"


@j.step("an open menu stays where it is, and Escape goes back to its button")
def _():
    open_chat("Water the plants")
    js("document.querySelector(arguments[0]).focus()", ".composer " + ADD)
    ActionChains(d).send_keys(Keys.RETURN).perform()
    until(lambda: js("const p = document.querySelector('.popover .plus-menu')?.closest('.popover'); return p && !p.getAnimations().length"), "the menu to be open", 5)
    where = "const r = document.querySelector('.popover').getBoundingClientRect(); return [r.left, r.top]"
    before = js(where)
    draw()
    draw()
    assert js(where) == before, "the menu moved"
    assert js("return document.querySelector(arguments[0]).getAttribute('aria-expanded')", ".composer " + ADD) == "true"
    ActionChains(d).send_keys(Keys.ESCAPE).perform()
    until(lambda: not there(".popover:not(.leaving)"), "the menu to close", 5)
    assert js("return document.activeElement?.matches(arguments[0])", ".composer " + ADD), js("return document.activeElement?.outerHTML.slice(0, 200)")


@j.step("Send sends what is written here, in this chat, and never to the one shown before")
def _():
    open_chat("Water the plants")
    write("Only for the plants")
    open_chat("Feed the cat")
    write("Only for the cat")
    press(SEND)
    reply(d, "Hello from the test model")
    assert "Only for the cat" in text_of(d, ".transcript") and not asked("Only for the plants")
    open_chat("Water the plants")
    assert "Only for the cat" not in text_of(d, ".transcript")
    assert box().get_property("value") == "Only for the plants"


@j.step("a press that began on Send in one chat sends nothing in the next")
def _():
    open_chat("Feed the cat")
    write("Still for the cat")
    open_chat("Water the plants")
    write("Still for the plants")
    js("document.querySelector(arguments[0]).ofTheOtherChat = true", ".composer " + SEND)
    press(SEND, lambda: open_chat("Feed the cat"))
    assert not js("return document.querySelector(arguments[0]).ofTheOtherChat", ".composer " + SEND), "it is the same button"
    time.sleep(1)
    assert not asked("Still for the"), "something was sent"
    assert box().get_property("value") == "Still for the cat"
    write("")
    open_chat("Water the plants")
    write("")


@j.step("Enter on Send sends once, and the keyboard goes on in the message box")
def _():
    open_chat("Water the plants")
    write("From the keyboard")
    js("document.querySelector(arguments[0]).focus()", ".composer " + SEND)
    ActionChains(d).send_keys(Keys.RETURN).perform()
    reply(d, "Hello from the test model")
    assert len(asked("From the keyboard")) == 1
    assert js("return document.activeElement === document.querySelector('textarea.composer-input')"), js("return document.activeElement.outerHTML.slice(0, 200)")
    assert box().get_property("value") == ""


@j.step("the title bar keeps its buttons too, and they are of the chat shown now")
def _():
    lost = []
    for css, menu in ((".crumb-title", ".menu"), ("[title='Share or export']", ".menu")):
        open_chat("Water the plants")
        at = d.find_element(By.CSS_SELECTOR, ".chat-header " + css)
        ActionChains(d).move_to_element(at).click_and_hold().perform()
        draw()
        ActionChains(d).release().perform()
        time.sleep(0.4)
        if not there(f".popover:not(.leaving) {menu}"):
            lost.append(css)
        no_menu()
        js("document.querySelector(arguments[0]).focus()", ".chat-header " + css)
        draw()
        if not js("return document.activeElement?.matches(arguments[0])", ".chat-header " + css):
            lost.append(css + " by keyboard")
    assert not lost, f"lost: {lost}"
    open_chat("Feed the cat")
    click_css(d, ".chat-header .crumb-title")
    until(lambda: there(".popover:not(.leaving)"), "the menu of the chat", 5)
    click_text(d, "Pin", ".popover")
    until(lambda: chat("Feed the cat")["pinned"], "the pin of this chat", 10)
    assert not chat("Water the plants")["pinned"]


@j.step("a press that began on Send does not stop the reply that started meanwhile")
def _():
    # In a chat that is there already: with a first message the box itself moves to the new chat.
    open_chat("Feed the cat")
    write("Count the spoons [mock:slow]")
    def started():
        enter()
        until(lambda: there(STOP), "Stop in the place of Send", 20)
    press(SEND, started)
    until(lambda: "step 2" in text_of(d, ".turn.live"), "the reply to go on", 20)
    assert there(STOP), "the reply was stopped"
    assert len(asked("Count the spoons")) == 1
    stop()


@j.step("a press that began on Stop sends nothing and records nothing once the reply has ended")
def _():
    start("Count the forks")
    def ended():
        invoke(d, "chat_cancel", {"conversationId": chat("Count the forks")["id"]})
        until(lambda: there(MIC), "the microphone in the place of Stop", 20)
    press(STOP, ended)
    assert not there(".dictate-stop") and there(MIC), "the microphone was pressed"
    write("Count the forks again [mock:slow]")
    enter()
    until(lambda: there(STOP), "the second reply", 20)
    def ended_with_text():
        ended()
        write("Not yet")
        until(lambda: there(SEND), "Send in the place of Stop", 5)
    press(STOP, ended_with_text)
    time.sleep(1)
    assert not asked("Not yet") and box().get_property("value") == "Not yet"
    write("")


@j.step("the model button acts on the chat and the model shown now")
def _():
    provider = {"vendor": "openai", "enabled": True, "baseUrl": os.environ["CORTEX_MOCK_URL"] + "/v1", "customModels": ["test-model", "test-model-2"]}
    invoke(d, "chat_save_provider", {"provider": provider})
    js("localStorage.setItem('cortex.showAdvanced', 'on'); window.before = true; location.reload()")
    until(lambda: js("return !window.before") and there(".sidebar .conv-link"), "the window", 20)
    open_chat("Water the plants")
    open_chat("Feed the cat")
    press(MODEL)
    until(lambda: there(".model-menu"), "the picker", 5)
    if not there(".model-menu button[title='test-model-2']"):
        click_text(d, "See all models", ".model-menu")
    until(lambda: text_of(d, ".model-menu button[title='test-model-2']"), "the second model", 10)
    click_css(d, ".model-menu button[title='test-model-2']")
    until(lambda: chat("Feed the cat")["model"] == "openai/test-model-2", "the model of this chat", 10)
    assert chat("Water the plants")["model"] != "openai/test-model-2"
    write("With the other model")
    press(SEND)
    reply(d, "Hello from the test model")
    assert asked("With the other model")[-1]["model"] == "test-model-2"
    open_chat("Water the plants")
    write("With the first model")
    press(SEND)
    reply(d, "Hello from the test model")
    assert asked("With the first model")[-1]["model"] == "test-model"


@j.step("a chat started from a project's page belongs to it, and the next one does not")
def _():
    invoke(d, "chat_save_project", {"project": {"id": "garden", "name": "Garden"}})
    js("window.before = true; location.reload()")
    until(lambda: js("return !window.before") and there(".sidebar .conv-link"), "the window", 20)
    open_new()
    click_css(d, ".composer " + ADD)
    until(lambda: there(".plus-menu"), "the menu", 5)
    if there(".plus-menu .more-entries"):
        click_css(d, ".plus-menu .more-entries")
    click_text(d, "Projects", ".plus-menu")
    until(lambda: "Garden" in text_of(d, ".flyout"), "the project", 5)
    click_text(d, "Garden", ".flyout")
    until(lambda: "New chat in Garden" in text_of(d, ".home"), "the project's new chat", 10)
    write("Plan the beds")
    press(SEND)
    reply(d, "Hello from the test model")
    started_with("Plan the beds")
    assert chat("Plan the beds")["projectId"] == "garden"
    open_new()
    write("Plan the weekend")
    press(SEND)
    reply(d, "Hello from the test model")
    started_with("Plan the weekend")
    assert chat("Plan the weekend")["projectId"] is None


@j.step("with Private on the same button says what is missing, and off it offers the models again")
def _():
    open_chat("Water the plants")
    def private(on):
        invoke(d, "chat_set_private", {"on": on})
        js("window.dispatchEvent(new Event('cortex:private-changed'))")
        until(lambda: there(".composer .private-badge") == on, f"Private {on}", 10)
    private(True)
    press(MODEL)
    assert "Private is on" in text_of(d, ".popover:not(.leaving) .private-explain"), "the explanation is not there"
    no_menu()
    press(".private-badge")
    assert there(".popover:not(.leaving) .private-explain"), "the mark's menu is not there"
    no_menu()
    private(False)
    press(MODEL)
    assert there(".popover:not(.leaving) .model-menu"), "the picker is not there"
    no_menu()


d.quit()
sys.exit(int(j.failed()))
