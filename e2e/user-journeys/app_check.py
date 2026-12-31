"""An app made in a chat is tried before the turn ends: its card is there first, the chat says that it
is being tried, the model reads what went wrong beside the person's own words and repairs it, and a
change that breaks the app does not stay. Stop ends a trial and keeps the app. A trial is watched live:
the app's picture, a drawn pointer and each step in words, which stay as a list.

    python3 app_check.py OUT

The apps and the model's replies come from the test model (`[mock:long]`, `[mock:repair]`,
`[mock:spoil]`, `[mock:try]`)."""
import re
import subprocess
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, model_calls, reply, screenshot, text_of, until
from mock_model import COUNTER_REPLY, LONG_LINES, LONG_REPLY, LOOKED_REPLY, REPAIRED_REPLY, SCRIPT_LINES, SCRIPT_REPLY, TRIED_REPLY, TRY_STEPS

CARD = ".app-card[data-canvas]"
RUNNING = ".app-stage iframe.app-frame"
PANEL = ".side-panel iframe.app-frame"
TRYING = "Trying the app"
UNDONE = "This change was undone."
BACK = "The last change made the app fail as it opened, so the version from before it is back."
NEWER = "There is a newer version."
TESTING = "Cortex is testing this app. You can use it already."
ASKED = "Make a counter for my shop door"

d = connect()
js = d.execute_script
j = Journey("app-check", sys.argv[1], d)


def ask(text):
    js("document.querySelector('.sidebar [data-nav=new]').click()")
    until(lambda: not js("return !!document.querySelector('.turn-user')"), "an empty chat", 10)
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
    box.click()
    box.send_keys(text)
    box.send_keys(Keys.RETURN)


def app():
    """The newest chat's app, as the record has it."""
    chat = max(invoke(d, "chat_list_conversations"), key=lambda c: c["updatedAt"])["id"]
    mine = [c["id"] for c in invoke(d, "chat_list_canvases") if c["conversationId"] == chat]
    assert len(mine) == 1, f"{len(mine)} apps in the chat"
    return invoke(d, "chat_get_canvas", {"id": mine[0]})


def shown(css):
    """The heading of the app that the last frame matching `css` runs, or nothing when there is none."""
    frames = d.find_elements(By.CSS_SELECTOR, css)
    if not frames:
        return None
    d.switch_to.frame(frames[-1])
    try:
        return js("return document.getElementById('count').textContent")
    finally:
        d.switch_to.default_content()


def tried():
    return TRYING in text_of(d, ".turn-assistant.live")


def ended():
    return not js("return !!document.querySelector('.send-btn.stop')")


@j.step("a long page is seen to grow while it is written")
def _():
    ask("[mock:long] A page with my songs")
    seen, line = [], None
    end = time.time() + 30
    while LONG_REPLY not in text_of(d, ".transcript") and time.time() < end:
        found = js("""const s = document.querySelector('.turn-assistant.live .status-line');
            return s && s.innerText.includes('Writing…') ? [s, s.innerText] : null""")
        if found and (count := re.search(r"([\d,]+) lines", found[1])):
            assert line in (None, found[0]), "the line was drawn again"
            line = found[0]
            if not seen:
                screenshot(d, j.out / "app-check-writing.png")
            seen.append(int(count[1].replace(",", "")))
        time.sleep(0.2)
    reply(d, LONG_REPLY)
    assert len(set(seen)) > 1 and seen == sorted(seen) and 0 < seen[-1] <= LONG_LINES, seen
    return f"{seen[0]} to {seen[-1]} lines"


@j.step("a long code block shows its last lines while it is written, then folds, and opens on a click")
def _():
    ask("[mock:script] A script that plays my songs")
    seen, tallest, block = [], 0, None
    end = time.time() + 60
    while SCRIPT_REPLY not in text_of(d, ".transcript") and time.time() < end:
        now = js("""const b = document.querySelector('.turn-assistant.live .code-block.writing');
            return b && [b, b.querySelector('.code-lines').textContent, b.querySelector('code').textContent.trimEnd().split('\\n'), b.offsetHeight]""")
        if now:
            assert block in (None, now[0]), "the block was drawn again"
            block = now[0]
            count = int(re.search(r"\d+", now[1])[0])
            assert len(now[2]) <= 14 and f"song {count}" in now[2][-1], now[1:3]
            seen.append(count)
            tallest = max(tallest, now[3])
            if len(seen) == 3:
                screenshot(d, j.out / "long-code-writing.png")
        time.sleep(0.1)
    reply(d, SCRIPT_REPLY)
    assert len(set(seen)) > 2 and seen == sorted(seen) and seen[-1] > 100, seen
    whole = "return document.querySelector('.turn-assistant .code-block code').textContent.trimEnd().split('\\n').length"
    assert js(whole) == SCRIPT_LINES, "the folded block lost lines"
    height = "return document.querySelector('.turn-assistant .code-block').offsetHeight"
    folded = js(height)
    screenshot(d, j.out / "long-code-folded.png")
    click_text(d, f"Show all {SCRIPT_LINES} lines", ".turn-assistant")
    opened = js(height)
    click_text(d, "Show less", ".turn-assistant")
    assert max(tallest, folded) < 480 < opened and js(height) == folded, (tallest, folded, opened)
    return f"{seen[0]} to {seen[-1]} lines, {tallest} points high while written, {folded} folded, {opened} open"


@j.step("the card comes first, and the chat says that the app is being tried")
def _():
    ask(f"[mock:repair] {ASKED}")
    until(tried, "the line about the trial", 30)
    until(lambda: js("return !!document.querySelector(arguments[0]) && !!document.querySelector(arguments[1])", CARD, RUNNING), "its card, with the app running", 5)
    assert tried(), "the trial was over before the card"
    assert COUNTER_REPLY in text_of(d, ".turn-assistant.live")
    screenshot(d, j.out / "app-check-trying.png")


@j.step("the model reads the error beside the person's words and repairs the app")
def _():
    reply(d, REPAIRED_REPLY)
    assert "begin();" not in app()["versions"][-1]["content"]
    until(lambda: shown(RUNNING) == "0", "the repaired app running in the chat", 15)
    notes = [r["note"] for r in model_calls() if "[mock:repair]" in r["user"] and r["note"]]
    assert len(notes) == 1, f"{len(notes)} looks by the model"
    assert ASKED in notes[0], notes[0]
    assert not js("return !!document.querySelector(arguments[0])", PANEL), "the repair opened the panel"
    assert "Tried the app" in text_of(d, "body")
    screenshot(d, j.out / "app-check-repaired.png")
    return "one look, one repair, and the last opening cost no reply"


@j.step("whoever has the app open keeps it running and is offered the newer version")
def _():
    ask(f"[mock:repair] {ASKED} again")
    until(tried, "the line about the trial", 30)
    click_text(d, "Open app", ".app-card")
    until(lambda: js("return !!document.querySelector(arguments[0])", PANEL), "the app in the panel", 10)
    until(lambda: NEWER in text_of(d, ".toast"), "the offer", 30)
    assert shown(PANEL) == "Counter", "the panel changed under the person"
    click_text(d, "Show", ".toast")
    until(lambda: shown(PANEL) == "0", "the newer version in the panel", 10)
    reply(d, REPAIRED_REPLY)


@j.step("an app being used in the chat goes on where it is, and its heading says what Cortex does")
def _():
    js("document.querySelector('.side-panel [title=\"Close\"]')?.click()")
    ask(f"[mock:repair] {ASKED} to play now")
    until(tried, "the line about the trial", 30)
    until(lambda: js("return !!document.querySelector(arguments[0])", RUNNING), "the first version running", 10)
    # What is being tried is shown at the end of the chat: the person goes up to the app to use it.
    js("document.querySelector('.canvas-card:has(.app-slot.running)').scrollIntoView({ block: 'start' })")
    time.sleep(1)
    # Pressed with the pointer, as a person does, before the driver looks into the frame: that alone
    # takes the focus from the window, which counts as a press where the pointer happens to be.
    left, top_ = js("const r = document.querySelector(arguments[0]).getBoundingClientRect(); return [r.left, r.top]", RUNNING)
    window = d.get_window_rect()
    for command in (["mousemove", str(int(window["x"] + left + 60)), str(int(window["y"] + top_ + 40))], ["click", "1"]):
        subprocess.run(["xdotool", *command], check=True)
        time.sleep(0.4)
    assert js("return document.activeElement === document.querySelector(arguments[0])", RUNNING), "the press did not reach the app"
    assert shown(RUNNING) == "Counter"
    d.switch_to.frame(d.find_element(By.CSS_SELECTOR, RUNNING))
    try:
        js("window.kept = 'yes'")
    finally:
        d.switch_to.default_content()
    heading = lambda: js("return document.querySelector('.canvas-card:has(.app-slot.running) .app-note')?.innerText ?? ''")
    top = lambda: js("return document.querySelector(arguments[0]).getBoundingClientRect().top", RUNNING)
    assert TESTING in heading(), heading()
    before = top()
    screenshot(d, j.out / "app-check-heading.png")
    reply(d, REPAIRED_REPLY)
    waiting = ".app-slot[data-version='2']:not(.running) .app-run"
    until(lambda: js("return !!document.querySelector(arguments[0])", waiting), "the newer version offered", 10)
    d.switch_to.frame(d.find_element(By.CSS_SELECTOR, RUNNING))
    try:
        assert js("return window.kept") == "yes", "the app was loaded again"
    finally:
        d.switch_to.default_content()
    until(lambda: NEWER in heading(), "the heading's word about the newer version", 5)
    screenshot(d, j.out / "app-check-playing.png")
    assert abs(top() - before) <= 2, f"the app moved from {before} to {top()}"
    click_text(d, "Show", ".app-note")
    until(lambda: shown(RUNNING) == "0", "the newer version running once asked for", 15)


@j.step("a change that breaks the app does not stay, and the chat says so")
def _():
    ask(f"[mock:spoil] {ASKED}")
    reply(d, LOOKED_REPLY, 90)
    assert BACK in text_of(d, ".transcript"), text_of(d, ".transcript")[-600:]
    versions = [v["content"] for v in app()["versions"]]
    assert len(versions) == 3 and versions[2] == versions[0] and "begin();" in versions[1], len(versions)
    until(lambda: UNDONE in text_of(d, ".transcript"), "the change marked as undone", 10)
    until(lambda: shown(RUNNING) == "0", "the version from before running", 10)
    screenshot(d, j.out / "app-check-back.png")


@j.step("Stop ends the trial and keeps the app")
def _():
    ask(f"[mock:repair] {ASKED} and stop")
    until(tried, "the line about the trial", 30)
    start = time.time()
    js("document.querySelector('.send-btn.stop').click()")
    until(ended, "the end of the turn", 5)
    took = time.time() - start
    assert len(app()["versions"]) == 1
    assert len([r for r in model_calls() if "and stop" in r["user"] and r["stream"]]) == 2, "the model was asked again"
    return f"stopped in {took:.1f} s"


def line():
    return text_of(d, ".trial-now")


def pointer():
    """Where the drawn pointer is on the picture, once a picture is there."""
    return js("""const p = document.querySelector('.trial-pointer'), i = document.querySelector('.trial-stage:not(.waiting) > img');
        return p && !p.hidden && i.naturalWidth === 1024 ? [p.style.left, p.style.top].map(parseFloat) : null""")


@j.step("a trial is seen live: the app, the pointer on the button and what each step is")
def _():
    ask("[mock:try] A game where I catch stars")
    until(lambda: line().startswith(f"Step 1 of {len(TRY_STEPS)}: Click “Start”"), "the first step", 40)
    x, y = until(pointer, "the pointer on the picture", 5)
    assert 85 < x < 100 and y < 12, f"the pointer is at {x}, {y}"
    until(lambda: "Hold D for 2 s" in line(), "the key's step", 15)
    # Part by part: whether a space stands between them in the text of the whole depends on the engine.
    keys = js("return [...document.querySelector('.trial-keys').children].map((part) => part.innerText.replace(/\\s+/g, ' ').trim())")
    assert keys == ["D", "2 s"], keys
    first = js("return document.querySelector('.trial-stage > img').src")
    until(lambda: js("return document.querySelector('.trial-stage > img').src !== arguments[0]", first), "the picture to move", 3)
    screenshot(d, j.out / "app-check-live.png")


@j.step("a chat left and opened again in the middle of the trial shows where it is")
def _():
    js("document.querySelector('.sidebar [data-nav=new]').click()")
    until(lambda: not js("return !!document.querySelector('.trial')"), "another page", 5)
    js("document.querySelector('.sidebar .conv-link').click()")
    until(lambda: re.match(r"Step [4-8] of 8: ", line()), "the step made now", 5)
    until(lambda: js("return !!document.querySelector('.trial-stage:not(.waiting)')"), "the picture", 5)
    until(lambda: "It is outside the part" in line() or "Pause" in line(), "the click below", 15)


@j.step("what was tried stays as a list, with the step that failed")
def _():
    reply(d, TRIED_REPLY, 60)
    js("document.querySelectorAll('.activity').forEach((a) => a.open = true)")
    rows = until(lambda: js("return [...(document.querySelector('.trial-steps')?.children ?? [])].map((li) => li.innerText.replace(/\\s+/g, ' '))"), "the list", 10)
    assert len(rows) == len(TRY_STEPS), rows
    assert [n for n, row in enumerate(rows) if "Failed" in row] == [5], rows
    assert "Nothing on the page is called “Pause”" in rows[5], rows[5]
    assert rows[3].startswith("Read or change a value in the app") and "points" not in rows[3], rows[3]
    screenshot(d, j.out / "app-check-tried.png")


d.quit()
sys.exit(1 if j.failed() else 0)
