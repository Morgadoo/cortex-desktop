"""The buttons under a message stay while the chat is drawn again: with a real mouse and keyboard.

    python3 message_buttons.py OUT

A reply that starts or ends draws every message again. A press on a button under one that began
before that counts, the focus and an open menu stay, and each button acts on the message as it is
now. A press that began on a message that is another one by then does nothing at all, nor does one
whose button has moved from under the mouse, as when a message is sent meanwhile."""
import sys
import time

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, reply, text_of, until

d = connect()
js = d.execute_script
j = Journey("message-buttons", sys.argv[1], d)
chats = {}
MORE, GOOD, BAD = "[title='More actions']", "[title='Good reply']", "[title='Bad reply']"
EDIT, MARK, UNMARK = "[title='Edit']", "[title='Bookmark']", "[title='Remove bookmark']"
AGAIN, PRICE = "[title='Regenerate']", ".reply-price"


def there(css):
    return js("return !!document.querySelector(arguments[0])", css)


def shown():
    return js("return document.querySelector('.transcript')?.dataset.chat ?? null")


def saved():
    return invoke(d, "chat_get_conversation", {"id": shown()})


def turn(index):
    return next(t for t in saved()["turns"] if t["index"] == index)


def as_shown(index):
    t = turn(index)
    return {"index": index, "time": t["time"], "text": " ".join(p["text"] for p in t["parts"] if p["kind"] == "text")}


def places():
    """The place of each message on the screen, in order."""
    return [int(i) for i in js("return [...document.querySelectorAll('.transcript .turn[data-index]')].map((t) => t.dataset.index)")]


def under(index, button=""):
    return f".turn[data-index='{index}'] {button}".strip()


def event(**what):
    """What the engine says of the chat on the screen. Each of these draws its messages again."""
    js("window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'chat://event', payload: { conversationId: arguments[0], ...arguments[1] } })", shown(), what)
    time.sleep(0.5)


def starts():
    event(type="started")


def ends():
    event(type="done", cancelled=True)
    time.sleep(0.4)


def both():
    starts()
    ends()


def press(css, between=both):
    """The real button of the mouse goes down on `css`, `between` happens, and it goes up at the same place."""
    at = until(lambda: d.find_element(By.CSS_SELECTOR, css), css, 10)
    js("arguments[0].scrollIntoView({ block: 'center' })", at)
    time.sleep(0.3)
    ActionChains(d).move_to_element(at).click_and_hold().perform()
    between()
    ActionChains(d).release().perform()
    time.sleep(0.8)


def menu():
    return there(".popover:not(.leaving) .menu")


def no_menu():
    js("document.body.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))")
    until(lambda: not there(".popover:not(.leaving)"), "the menu to close", 5)


def no_editor():
    js("[...document.querySelectorAll('.edit-box .btn')].find((b) => b.textContent.trim() === 'Cancel')?.click()")
    until(lambda: not there(".edit-box"), "the editor to close", 5)


def send(words):
    js("""const b = document.querySelector('textarea.composer-input'); b.focus(); b.value = arguments[0]; b.dispatchEvent(new Event('input'));
          b.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', cancelable: true, bubbles: true }))""", words)


def answered(n):
    until(lambda: not there(".send-btn.stop") and js("return document.querySelectorAll('.transcript .turn-assistant[data-index] .turn-actions').length") == n, f"{n} answers", 30)
    time.sleep(1)


def open_chat(name):
    js("document.querySelector(arguments[0]).click()", f".sidebar [data-chat-id='{chats[name]}']")
    until(lambda: shown() == chats[name] and there(".transcript .turn-actions"), name, 10)
    time.sleep(0.5)


def new_chat(name, *asked):
    js("document.querySelector('.sidebar [data-nav=new]').click()")
    until(lambda: there(".home textarea.composer-input") and not there(".turn"), "a new chat", 10)
    time.sleep(0.5)
    for n, words in enumerate(asked, 1):
        send(words)
        reply(d, "Hello from the test model")
        answered(n)
    chats[name] = shown()


def rating(index):
    return turn(index)["rating"]


def marks():
    return saved()["bookmarks"]


new_chat("other", "Count the chairs", "Count the tables")
new_chat("garden", "Water the plants", "Feed the cat")


@j.step("a press counts when a reply starts and ends under it, on each button")
def _():
    lost = []
    asked, first, _, last = places()

    def check(name, worked, undo=lambda: None):
        if worked():
            undo()
        else:
            lost.append(name)
        time.sleep(0.5)
    press(under(first, MORE))
    check("More, an earlier answer", menu, no_menu)
    press(under(first, GOOD))
    check("Good reply, an earlier answer", lambda: rating(first) == 1 and there(under(first, ".active-good")))
    press(under(asked, EDIT))
    check("Edit", lambda: there(under(asked, ".edit-box")), no_editor)
    press(under(asked, MARK))
    check("Bookmark", lambda: marks() == [asked] and there(under(asked, UNMARK)))
    press(under(last, MORE))
    check("More, the last answer", menu, no_menu)
    assert not lost, f"lost: {lost}"


@j.step("a message sent under a press leaves the same button, but moves it from under the mouse: nothing else is pressed")
def _():
    # Regenerate goes from the row, so the buttons after it move, and a long chat scrolls.
    for css in (MORE, GOOD):
        at, last, n = places(), places()[-1], len(places()) // 2
        before = [rating(i) for i in at if i % 2]
        js("window.kept = document.querySelector(arguments[0])", under(last, css))

        def sent():
            send("And the roses")
            answered(n + 1)
        press(under(last, css), sent)
        assert js("return window.kept === document.querySelector(arguments[0])", under(last, css)), f"{css} is another button"
        assert [rating(i) for i in at if i % 2] == before and not menu(), f"the press on {css} went to another button"
        press(under(last, css), lambda: None)
        assert menu() if css == MORE else rating(last) == 1, f"the next press on {css} is lost"
        if css == MORE:
            no_menu()


@j.step("a button does what is right for the message as it is now, not as it was at the press")
def _():
    new_chat("now", "Name a bird", "Name a fish")
    asked, first, _, last = places()

    def rated():
        invoke(d, "chat_set_conversation", {"update": {"id": shown(), "rating": [as_shown(first), 1]}})
        both()
    press(under(first, GOOD), rated)
    assert rating(first) == 0 and not there(under(first, ".active-good")), "a rating given meanwhile was not taken back"

    def marked():
        invoke(d, "chat_bookmark", {"id": shown(), "shown": as_shown(asked), "on": True})
        both()
    press(under(asked, MARK), marked)
    assert marks() == [] and there(under(asked, MARK)), "a bookmark made meanwhile was not taken away"
    # Under an answer it is in the menu, which says what is so now.
    invoke(d, "chat_bookmark", {"id": shown(), "shown": as_shown(first), "on": True})
    both()
    press(under(first, MORE))
    assert "Remove bookmark" in text_of(d, ".popover:not(.leaving)"), text_of(d, ".popover:not(.leaving)")
    no_menu()
    both()
    assert js("return document.querySelectorAll('.transcript .turn-actions [title=Bookmark], .transcript .turn-actions [title=\"Remove bookmark\"]').length") == 2


@j.step("a press on a message that is another one by then does nothing, and the next one acts on that one")
def _():
    def other_message(name, index, change, css=BAD):
        new = []

        def between():
            js("window.kept = document.querySelector(arguments[0])", under(index, css))
            change()
            new.append(not js("return window.kept.isConnected"))
        press(under(index, css), between)
        assert new == [True], f"{name}: the button passed to another message"
        at = places()
        assert all(rating(i) == 0 for i in at if i % 2), f"{name}: the press rated a message"
        # The one that is there now.
        press(under(index, css), lambda: None)
        assert rating(index) == -1, f"{name}: the button does nothing"
        js("[...document.querySelectorAll('.modal .btn')].find((b) => b.textContent.trim() === 'Cancel')?.click()")
        time.sleep(0.5)
        press(under(index, css), lambda: None)
        assert rating(index) == 0, name

    new_chat("edited", "Name a tree", "Name a river")
    first, last = places()[1], places()[3]

    def edited():
        invoke(d, "chat_rewrite_message", {"id": shown(), "shown": as_shown(first), "text": "A tall oak"})
        both()
        until(lambda: "A tall oak" in text_of(d, under(first)), "the new text", 10)
    other_message("an edited answer", first, edited)

    def regenerated():
        time.sleep(1.1)
        js("document.querySelector(arguments[0]).click()", under(last, AGAIN))
        until(lambda: there(under(last, ".versions")), "the second answer", 30)
        answered(2)
    other_message("an answer made again", last, regenerated)

    def version():
        js("document.querySelector(arguments[0]).click()", under(last, "[title='Previous answer']"))
        until(lambda: text_of(d, under(last, ".versions-label")) == "1 / 2", "the first version", 10)
        time.sleep(1)
    other_message("another version", last, version)
    press(under(last, "[title='Next answer']"))
    until(lambda: text_of(d, under(last, ".versions-label")) == "2 / 2", "the arrow to count after a drawing", 10)

    def deleted():
        invoke(d, "chat_delete_exchange", {"id": shown(), "shown": as_shown(places()[0])})
        both()
        until(lambda: len(places()) == 2, "the first exchange to go", 10)
    other_message("a deleted exchange", first, deleted)

    open_chat("other")
    other_message("another chat", 1, lambda: open_chat("now"))
    open_chat("other")
    assert rating(1) == 0, "the chat of the press was rated"


@j.step("two versions with the same words and no time share the buttons, which act on the one that is shown")
def _():
    new_chat("same", "Name a lake")
    asked, last = places()

    def go(index, title, label):
        js("document.querySelector(arguments[0]).click()", under(index, f"[title='{title}']"))
        until(lambda: text_of(d, under(index, ".versions-label")) == label, label, 10)
        time.sleep(0.8)

    def same_row(index, css, title, label):
        js("window.kept = document.querySelector(arguments[0])", under(index, css))
        go(index, title, label)
        assert js("return window.kept.isConnected"), "the two are told apart after all: this step proves nothing"
    js("document.querySelector(arguments[0]).click()", under(last, AGAIN))
    until(lambda: there(under(last, ".versions")), "the second answer", 30)
    answered(1)
    go(last, "Previous answer", "1 / 2")
    same_row(last, GOOD, "Next answer", "2 / 2")
    press(under(last, GOOD), lambda: None)
    assert turn(last)["rating"] == 1 and there(under(last, ".active-good"))
    go(last, "Previous answer", "1 / 2")
    assert turn(last)["rating"] == 0 and not there(under(last, ".active-good")), "the rating went to the other answer"
    # The question too: sent again with the same words, which is a third version.
    js("document.querySelector(arguments[0]).click()", under(asked, EDIT))
    until(lambda: there(".edit-box"), "the editor", 5)
    click_text(d, "Send", ".edit-box")
    until(lambda: there(under(asked, ".versions")), "the second question", 30)
    answered(1)
    go(asked, "Previous answer", "2 / 3")
    same_row(asked, EDIT, "Next answer", "3 / 3")
    press(under(asked, EDIT), lambda: None)
    js("document.querySelector('.edit-area').value = 'Only here'")
    click_text(d, "Save without reply", ".edit-box")
    until(lambda: "Only here" in text_of(d, under(asked)), "the new words", 10)
    time.sleep(0.5)
    go(asked, "Previous answer", "2 / 3")
    assert "Name a lake" in text_of(d, under(asked)), "the edit went to the other version"
    same = turn(asked)
    assert [p["text"] for p in same["parts"]] == ["Name a lake"], same


@j.step("a bookmark whose button was replaced while it was saved is right in the next drawing")
def _():
    new_chat("marked", "Name a hill")
    asked = places()[0]
    js("""window.wrong = []; window.addEventListener('error', (e) => window.wrong.push(e.message)); window.addEventListener('unhandledrejection', (e) => window.wrong.push(String(e.reason)));
          const go = new Promise((r) => { window.go = r; }); window.fetch_ = window.fetch;
          window.fetch = (url, ...rest) => String(url).includes('chat_bookmark') ? go.then(() => window.fetch_(url, ...rest)) : window.fetch_(url, ...rest);
          window.kept = document.querySelector(arguments[0]); window.kept.click()""", under(asked, MARK))
    try:
        js("document.querySelector(arguments[0]).click()", under(asked, EDIT))
        until(lambda: there(".edit-box"), "the editor", 5)
        no_editor()
        until(lambda: there(under(asked, MARK)), "the message again", 5)
        assert not js("return window.kept.isConnected"), "the button is still there: this step proves nothing"
    finally:
        js("window.go(); window.fetch = window.fetch_")
    until(lambda: marks() == [asked], "the bookmark", 5)
    time.sleep(0.5)
    at_once = there(under(asked, UNMARK))
    both()
    assert there(under(asked, UNMARK)) and js("return window.wrong") == [], js("return window.wrong")
    press(under(asked, UNMARK), lambda: None)
    assert marks() == [] and there(under(asked, MARK))
    return f"right before the next drawing too: {at_once}"


@j.step("a dialog gives the focus back to the button under a message, when a reply ends behind it")
def _():
    new_chat("dialog", "Name a road", "Name a bridge", "Name a tower")
    remove = "[title='Delete this message and its reply']"
    asked, first, _, _, third, _ = places()
    held = "const a = document.activeElement; return [a.closest('.turn')?.dataset.index, a.getAttribute('aria-label')]"

    def says(words):
        click_text(d, words, ".modal-backdrop:not(.leaving)")
    ways = {"Cancel": lambda: says("Cancel"), "Escape": lambda: ActionChains(d).send_keys(Keys.ESCAPE).perform(), "its action": lambda: says("Save")}

    def ask(focus, pressed, way, answer):
        js("document.querySelector(arguments[0]).focus()", focus)
        was = js(held)
        assert was[0] is not None, was
        js("document.querySelector(arguments[0]).click()", pressed)
        until(lambda: there(".modal-backdrop:not(.leaving)"), "the dialog", 5)
        assert js(held)[0] is None, "the focus is not in the dialog"
        both()
        answer()
        until(lambda: not there(".modal-backdrop:not(.leaving)"), "the dialog to close", 5)
        time.sleep(0.5)
        assert js(held) == was, f"{pressed}, {way}: the focus was on {was} and is on {js(held)}"
    for way in ("Cancel", "Escape"):
        ask(under(asked, remove), under(asked, remove), way, ways[way])
        ask(under(first, BAD), under(third, remove), way, ways[way])
    for way, answer in ways.items():
        ask(under(first, BAD), under(first, BAD), way, answer)
        # Takes the rating away, which asks nothing.
        js("document.querySelector(arguments[0]).click()", under(first, BAD))
        until(lambda: rating(first) == 0, "the rating to go", 5)
        time.sleep(0.5)
    ask(under(first, BAD), under(third, remove), "its action", lambda: says("Delete"))
    until(lambda: len(places()) == 4, "the message to go", 10)
    assert js(held) == [str(first), "Bad reply"], js(held)


@j.step("Regenerate and the price are under the last answer alone, and its buttons are away while a reply runs")
def _():
    new_chat("last", "Name a cloud", "Name a wind")
    first, last = places()[1], places()[3]
    only = lambda css: js("return [...document.querySelectorAll('.transcript ' + arguments[0])].map((e) => +e.closest('.turn').dataset.index)", css)
    assert only(AGAIN) == [last] and only(PRICE) == [last], (only(AGAIN), only(PRICE))
    js("window.kept = document.querySelector(arguments[0]); window.kept.focus()", under(last, MORE))
    starts()
    left = js("""const t = document.querySelector(arguments[0]), b = [...t.children].filter((e) => e.offsetHeight);
                 return { seen: [...t.querySelectorAll('button')].filter((b) => b.title && b.offsetHeight && !b.closest('.markdown, .code-block')).length,
                          under: Math.round(t.getBoundingClientRect().bottom - b.at(-1).getBoundingClientRect().bottom), focus: document.activeElement.tagName }""", under(last))
    assert left == {"seen": 0, "under": 0, "focus": "BODY"}, left
    ends()
    assert js("return document.activeElement === window.kept && window.kept.matches(arguments[0])", under(last, MORE)), js("return document.activeElement.outerHTML.slice(0, 200)")
    ActionChains(d).send_keys(Keys.RETURN).perform()
    until(menu, "Enter to open the menu", 5)
    no_menu()
    # While they are away the keyboard goes on from where they were, not from the top of the page.
    js("window.kept.focus()")
    starts()
    ActionChains(d).key_down(Keys.SHIFT).send_keys(Keys.TAB).key_up(Keys.SHIFT).perform()
    held = "const a = document.activeElement; return [a.closest('.turn')?.dataset.index, a.title]"
    before = [str(places()[2]), "Delete this message and its reply"]
    assert js(held) == before, js(held)
    ends()
    assert js(held) == before, f"the focus was taken from where the person went: {js(held)}"
    send("Name a star")
    answered(3)
    now = places()[-1]
    assert only(AGAIN) == [now] and only(PRICE) == [now] and there(under(last, MORE)), (only(AGAIN), only(PRICE))
    # The last one goes: the answer before it is the last again.
    invoke(d, "chat_delete_exchange", {"id": shown(), "shown": as_shown(places()[-2])})
    both()
    assert only(AGAIN) == [last] and only(PRICE) == [last], (only(AGAIN), only(PRICE))
    order = js("return [...document.querySelectorAll(arguments[0])].map((b) => b.title)", under(last, ".turn-actions > button"))
    assert order == ["Copy", "Regenerate", "Good reply", "Bad reply", "More actions", "Usage and context"], order


@j.step("the button that reads aloud stays while it reads, and a press that began before a drawing stops it")
def _():
    open_chat("last")
    first = places()[1]
    speaker = under(first, ".read-aloud-promoted")
    # The voice does not answer before the step ends, so the reading goes on.
    js("""window.fetch_ = window.fetch; window.fetch = (url, ...rest) => String(url).includes('chat_speak') ? new Promise(() => {}) : window.fetch_(url, ...rest);
          document.querySelector(arguments[0]).click()""", under(first, MORE))
    try:
        click_text(d, "Read aloud", ".popover:not(.leaving) .menu")
        until(lambda: there(speaker + ".active"), "the reading", 5)
        js("window.kept = document.querySelector(arguments[0])", speaker)
        both()
        assert js("return window.kept.isConnected && window.kept.matches('.active') && document.querySelectorAll('.read-aloud-promoted').length === 1"), "the button that stops it is gone"
        press(speaker)
        assert not there(speaker + ".active"), "the press did not stop the reading"
    finally:
        js("window.fetch = window.fetch_")


@j.step("the focus stays on its button, under each kind of message")
def _():
    open_chat("last")
    asked, first, _, last = places()
    lost = []
    for css in (under(asked, EDIT), under(asked, MARK), under(first, GOOD), under(first, MORE), under(last, BAD), under(last, MORE)):
        js("document.querySelector(arguments[0]).focus()", css)
        both()
        if not js("return document.activeElement.matches(arguments[0])", css):
            lost.append(css)
    assert not lost, f"the focus was lost on {lost}"
    js("document.querySelector(arguments[0]).focus()", under(last, MORE))
    starts()
    js("document.querySelector('textarea.composer-input').focus()")
    ends()
    assert js("return document.activeElement.matches('textarea.composer-input')"), "the focus was taken from the message box"


@j.step("an open menu stays when a reply ends, and acts on its message or on none")
def _():
    open_chat("last")
    asked, first, _, last = places()
    js("document.querySelector(arguments[0]).focus()", under(last, MORE))
    ActionChains(d).send_keys(Keys.RETURN).perform()
    until(menu, "the menu", 5)
    both()
    assert menu(), "the menu closed"
    click_text(d, "Bookmark", ".popover:not(.leaving) .menu")
    until(lambda: marks() == [last], "the bookmark of the last answer", 5)
    # Its message goes, and another one is at no other place than that.
    js("document.querySelector(arguments[0]).click()", under(first, MORE))
    until(menu, "the menu", 5)
    invoke(d, "chat_delete_exchange", {"id": shown(), "shown": as_shown(asked)})
    both()
    assert places() == [asked, first], places()
    before = marks()
    stayed = menu()
    if stayed:
        js("[...document.querySelectorAll('.popover:not(.leaving) .menu-item')].find((b) => /ookmark/.test(b.textContent)).click()")
        time.sleep(1)
    assert marks() == before, (before, marks())
    return f"the menu of a message that is gone: {'open, and did nothing' if stayed else 'closed'}; the app says: {text_of(d, '.toast')!r}"


@j.step("a link that is opened is noted once, for its own chat and message")
def _():
    new_chat("links", "Name a book", "Name a song")
    first = places()[1]
    invoke(d, "chat_rewrite_message", {"id": shown(), "shown": as_shown(first), "text": "See [the page](https://example.org/a)."})
    for _ in range(4):
        both()
    js("""window.noted = []; window.fetch_ = window.fetch;
          window.fetch = (url, options) => { if (String(url).includes('chat_signal')) window.noted.push(JSON.parse(typeof options.body === 'string' ? options.body : new TextDecoder().decode(options.body))); return window.fetch_(url, options); };
          const a = document.querySelector(arguments[0]); a.addEventListener('click', (e) => { e.preventDefault(); e.stopPropagation(); }); a.click()""", under(first, "a[href]"))
    time.sleep(0.5)
    noted = js("window.fetch = window.fetch_; return window.noted")
    assert noted == [{"id": shown(), "index": first, "kind": "opened_source"}], noted


@j.step("an open editor, and the place in the chat, are where they were")
def _():
    new_chat("long", *[f"Name number {n}. " + "A long message. " * 40 for n in range(1, 5)])
    asked = places()[2]
    js("document.querySelector(arguments[0]).click()", under(asked, EDIT))
    until(lambda: there(".edit-box"), "the editor", 5)
    ActionChains(d).send_keys(Keys.END, " by hand", Keys.ARROW_LEFT).perform()
    at = "const a = document.activeElement; return a.matches('.edit-area') ? [a.value.slice(-9), a.selectionStart] : a.tagName"
    before = js(at)
    both()
    assert js(at) == before and "by hand" in before[0], (before, js(at))
    no_editor()
    js("const s = document.querySelector('.chat-scroll'); s.dispatchEvent(new WheelEvent('wheel', { deltaY: -400, bubbles: true })); s.scrollTop = 420")
    time.sleep(0.5)
    where = lambda css: js("return Math.round(document.querySelector(arguments[0]).getBoundingClientRect().top)", css)
    before = where(under(asked))
    for _ in range(3):
        both()
    assert abs(where(under(asked)) - before) <= 1, (before, where(under(asked)))
    js("""const t = document.querySelector(arguments[0]); document.getSelection().selectAllChildren(t)""", under(asked, ".bubble-text"))
    both()
    return "selected text after a drawing: " + repr(js("return document.getSelection().toString().slice(0, 20)"))


d.quit()
sys.exit(int(j.failed()))
