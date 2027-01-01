"""The list of chats stays while it is drawn again: with a real mouse and keyboard.

    python3 chat_list.py OUT

A reply that starts or ends draws the sidebar many times in a fraction of a second. A press that
began before a drawing counts, the focus, an open menu and the place in the list stay, and a row
that stays shows and does what is so now."""
import sys
import time

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, reply, text_of, until

NEW = ".sidebar [data-nav=new]"
SORT = ".sidebar .section-actions .icon-btn:last-child"

d = connect()
js = d.execute_script
j = Journey("chat-list", sys.argv[1], d)
chats = {}


def there(css):
    return js("return !!document.querySelector(arguments[0])", css)


def row(words, part=""):
    return f".sidebar [data-chat-id='{chats[words]}'] {part}".strip()


def draw():
    """One drawing of the whole page, as when a reply ends. The message box is drawn last, and what its first button does is new each time."""
    js("document.querySelector('.composer .bar-left .icon-btn').onclick.before = true; window.dispatchEvent(new Event('chat:conversations-changed'))")
    until(lambda: js("return !document.querySelector('.composer .bar-left .icon-btn').onclick.before"), "a drawing", 10)


def press(css, between=draw):
    """The real button of the mouse goes down on `css`, `between` happens, and it goes up at the same place."""
    ActionChains(d).move_to_element(d.find_element(By.CSS_SELECTOR, css)).click_and_hold().perform()
    between()
    ActionChains(d).release().perform()
    time.sleep(0.4)


def key(*keys):
    ActionChains(d).send_keys(*keys).perform()


def focus(css):
    js("document.querySelector(arguments[0]).focus()", css)


def has_focus(css):
    return js("return document.activeElement.matches(arguments[0])", css)


def menu():
    return there(".popover:not(.leaving) .menu")


def no_menu():
    js("document.body.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))")
    until(lambda: not there(".popover:not(.leaving)"), "the menu to close", 5)


def shown():
    return js("return document.querySelector('.transcript')?.dataset.chat ?? null")


def open_chat(words):
    js("document.querySelector(arguments[0]).click()", row(words))
    until(lambda: shown() == chats[words], words, 10)
    time.sleep(0.5)


def change(words, **what):
    invoke(d, "chat_set_conversation", {"update": {"id": chats[words], **what}})


for words in ("Water the plants", "Feed the cat", "Count the chairs"):
    js("document.querySelector(arguments[0]).click()", NEW)
    until(lambda: there(".home textarea.composer-input") and not there(".turn"), "a new chat", 10)
    time.sleep(0.5)
    js("""const b = document.querySelector('textarea.composer-input'); b.focus(); b.value = arguments[0]; b.dispatchEvent(new Event('input'));
          b.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', cancelable: true, bubbles: true }))""", words)
    reply(d, "Hello from the test model")
    chats[words] = shown()


@j.step("a press that began before a drawing counts")
def _():
    lost = []
    for name, css, worked in (
        ("New Chat", NEW, lambda: there(".home") and not there(".turn")),
        ("a chat", row("Water the plants", ".chat-link-title"), lambda: shown() == chats["Water the plants"]),
        ("its menu", row("Water the plants", ".row-more"), menu),
        ("the order of the list", SORT, menu),
        ("the profile", ".sidebar .user-btn", menu),
    ):
        open_chat("Feed the cat")
        press(css)
        if not worked():
            lost.append(name)
        no_menu()
    assert not lost, f"lost: {lost}"


@j.step("so does one on a chat that gets its mark at that moment, and the mark is there")
def _():
    open_chat("Feed the cat")
    def unread():
        change("Water the plants", unread=True)
        draw()
        until(lambda: there(row("Water the plants", ".unread-dot")), "the mark", 5)
    press(row("Water the plants", ".row-more"), unread)
    assert menu(), "the menu did not open"
    no_menu()
    press(row("Water the plants", ".chat-link-title"), unread)
    assert shown() == chats["Water the plants"], "the chat did not open"
    until(lambda: not there(row("Water the plants", ".unread-dot")), "the mark to go once it is read", 10)


@j.step("the focus stays, and Enter works there")
def _():
    lost = []
    for css, worked in (
        (row("Water the plants", ".row-more"), menu),
        (SORT, menu),
        (row("Water the plants", ".chat-link-title"), lambda: shown() == chats["Water the plants"]),
    ):
        open_chat("Feed the cat")
        focus(css)
        draw()
        if not has_focus(css):
            lost.append(css)
            continue
        key(Keys.RETURN)
        time.sleep(0.6)
        assert worked(), f"Enter did nothing on {css}"
        no_menu()
    assert not lost, f"the focus was lost on {lost}"


@j.step("an open menu stays, Escape goes back to its button, and the next one says what is so now")
def _():
    more = row("Water the plants", ".row-more")
    open_chat("Feed the cat")
    focus(more)
    key(Keys.RETURN)
    until(menu, "the menu", 5)
    draw()
    assert menu() and js("return document.querySelector(arguments[0]).getAttribute('aria-expanded')", more) == "true"
    key(Keys.ESCAPE)
    until(lambda: not menu(), "the menu to close", 5)
    assert has_focus(more), js("return document.activeElement.outerHTML.slice(0, 200)")
    for now, then in (("Pin", "Unpin"), ("Unpin", "Pin")):
        js("document.querySelector(arguments[0]).click()", more)
        click_text(d, now, ".popover")
        time.sleep(1)
        js("document.querySelector(arguments[0]).click()", more)
        assert then in text_of(d, ".popover:not(.leaving)"), text_of(d, ".popover:not(.leaving)")
        no_menu()


@j.step("the window to rename keeps what is typed while the list is drawn, and the row takes the name")
def _():
    open_chat("Feed the cat")
    js("window.kept = document.querySelector(arguments[0])", row("Water the plants"))
    js("document.querySelector(arguments[0]).click()", row("Water the plants", ".row-more"))
    click_text(d, "Rename", ".popover")
    until(lambda: has_focus(".modal input"), "the name to have the keyboard", 5)
    ActionChains(d).key_down(Keys.CONTROL).send_keys("a").key_up(Keys.CONTROL).send_keys("Water the ro").perform()
    draw()
    key("ses", Keys.RETURN)
    until(lambda: text_of(d, row("Water the plants", ".chat-link-title")) == "Water the roses", "the new name", 10)
    assert js("return window.kept === document.querySelector(arguments[0])", row("Water the plants")), "it is another row"


@j.step("a chat is dropped into the list as it is now, and one that began before a drawing goes on")
def _():
    order = lambda: [c for c in js("return [...document.querySelectorAll('.sidebar [data-chat-id]')].map((e) => e.dataset.chatId)")]
    fire = """const e = new Event(arguments[1], { bubbles: true, cancelable: true }); e.dataTransfer = { setData() {} };
              const r = document.querySelector(arguments[0]).getBoundingClientRect(); e.clientY = r.bottom - 2; document.querySelector(arguments[0]).dispatchEvent(e);"""
    first, last = order()[0], order()[-1]
    js(fire, f".sidebar [data-chat-id='{first}']", "dragstart")
    # Another chat comes in before the drop: the order that is saved has it too.
    chats["new"] = invoke(d, "chat_fork_conversation", {"id": chats["Feed the cat"], "upto": None, "withoutFiles": False, "agentId": None})
    draw()
    until(lambda: chats["new"] in order(), "the new chat", 10)
    js(fire, f".sidebar [data-chat-id='{last}']", "drop")
    until(lambda: order()[-1] == first, "the chat at its new place", 5)
    assert order()[0] == chats["new"] and len(order()) == 4, order()
    draw()
    assert order()[-1] == first, order()


@j.step("a chat opened from the list leaves the keyboard in the message box, with the mouse and with Enter")
def _():
    open_chat("Count the chairs")
    for words, how in (("Feed the cat", "mouse"), ("Water the plants", "keyboard")):
        css = row(words, ".chat-link-title")
        if how == "mouse":
            press(css, lambda: None)
        else:
            focus(css)
            key(Keys.RETURN)
        until(lambda: shown() == chats[words], words, 10)
        until(lambda: has_focus("textarea.composer-input"), f"the message box, with the {how}", 5)


@j.step("the place in a long list stays")
def _():
    for _ in range(24):
        invoke(d, "chat_fork_conversation", {"id": chats["Feed the cat"], "upto": None, "withoutFiles": False, "agentId": None})
    draw()
    at = js("const s = document.querySelector('.sidebar-scroll'); s.scrollTop = 300; return s.scrollTop")
    assert at > 100, f"the list is too short: {at}"
    draw()
    assert js("return document.querySelector('.sidebar-scroll').scrollTop") == at


d.quit()
sys.exit(int(j.failed()))
