"""What the person writes while a reply runs is never lost, and never goes by itself after trouble.

Two launches of the app on one profile, with a test model that refuses its first calls
(`[mock:busy N]`). `first`: a failed and a stopped reply leave the messages to send, edit or
remove; a temporary chat writes none of it to disk; a service that goes away while there is work
done is waited for (`[mock:away N]`); what a reply had done and said is on screen once, and stays,
when it fails, goes on or is stopped; the app then closes in the middle of a reply and of a wait.
`reopened`: the messages and what was typed but not sent are there again, and each chat says how its last reply ended."""
import json
import os
import pathlib
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, model_calls, reply, screenshot, text_of, until

FAILED = "Plan the picnic"
STOPPED = "Choose a film"
CLOSED = "Pack the car"
MAPS = "Do not forget the maps"
TYRES = "Then check the tyres"
TYPED = "And the umbrella"
PLAN = "Ideas for Sunday"
HALF = "Pitch the tent"
SECRET = "A surprise party"
SAID = "First we pitch the tent"
# How the question to the reader of an answer begins (asked.txt).
READER = "You review work that an assistant is about to hand over."
SPENT = "Book the ferry"
GARDEN = "Plan the garden"
HEDGE = "Plan the hedge"
ORCHARD = "Plan the orchard"
FENCE = "Plan the fence"
GATE = "And the gate"
POND = "Plan the pond"
WORDS = "The list"
BALCONY = "Plan the balcony"
BUSY = "The provider is limiting requests"

# Every frame of the chat that differs from the one before: its text, and how many groups of steps
# have the plan's.
WATCH = """
window.frames = [];
const look = () => {
  const chat = document.querySelector('.chat-column');
  const steps = [...(chat?.querySelectorAll('.turn-assistant details.activity') ?? [])].filter((e) => /plan/i.test(e.textContent)).length;
  const now = JSON.stringify([chat?.innerText.replace(/\\s+/g, ' ') ?? '', steps]);
  if (now !== window.frames.at(-1)) window.frames.push(now);
  window.watching = requestAnimationFrame(look);
};
cancelAnimationFrame(window.watching);
look();
"""


def run(d, out, phase):
    j = Journey(f"waiting-messages-{phase}", out, d)
    js = d.execute_script

    def box():
        return d.find_element(By.CSS_SELECTOR, "textarea.composer-input")

    def typed():
        return box().get_property("value")

    def new_chat():
        js("document.querySelector('.sidebar [data-nav=new]').click()")
        until(lambda: js("return !!document.querySelector('textarea.composer-input') && !document.querySelector('.turn')"), "a new chat", 10)

    def write(text, after=False):
        box().send_keys(text)
        box().send_keys(Keys.ALT, Keys.RETURN) if after else box().send_keys(Keys.RETURN)

    def begin(text, failures=9):
        """Asks something the model refuses `failures` times, and waits for the first refusal: what
        is written from then on is too late for the call under way."""
        write(f"{text} [mock:busy {failures}]")
        until(lambda: "Trying again" in text_of(d, ".turn.live"), "the first refusal", 10)

    def waiting():
        return js("return [...document.querySelectorAll('.queued-row .queued-text')].map(e => e.textContent)")

    def press(label, row=None):
        js("""
            const [label, row] = arguments;
            const at = row ? [...document.querySelectorAll('.queued-row')].find(r => r.innerText.includes(row)) : document.querySelector('.queued-head');
            [...at.querySelectorAll('button')].find(b => b.innerText.trim() === label || b.title === label).click();
        """, label, row)

    def asked(text):
        return [c for c in model_calls() if c["stream"] and text in c["user"] and not c["user"].startswith(READER)]

    def read_back(text):
        """The readings of an answer against the request: a turn that ends with its plan open has one."""
        return [c for c in model_calls() if text in c["user"] and c["user"].startswith(READER)]

    def open_chat(title):
        js("[...document.querySelectorAll('.sidebar .conv-link')].find(e => e.innerText.includes(arguments[0])).click()", title)
        until(lambda: title in text_of(d, ".transcript"), f"the chat {title}", 10)

    def disk():
        return js("return JSON.stringify(localStorage)")

    def chat_files():
        """What the profile holds of chats, to see what reached the disk."""
        root = pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop" / "chat"
        return {f.relative_to(root).as_posix(): f.read_bytes() for f in root.rglob("*") if f.is_file()}

    card = ".error-card"

    def reload(language="en", theme=None):
        js("""localStorage.setItem('cortex.uiLanguage', arguments[0]);
              if (arguments[1]) localStorage.setItem('theme', arguments[1]);
              window.beforeReload = true; location.reload()""", language, theme)
        until(lambda: js("return !window.beforeReload && !!document.querySelector('.sidebar .conv-link')"), "the window", 20)

    def button(label):
        js("[...document.querySelectorAll(arguments[0] + ' button')].find(b => b.textContent.includes(arguments[1])).click()", card, label)

    def pictures(name, title, words):
        """The chat in Portuguese, in both themes."""
        for theme in ("dark", "light"):
            reload("pt", theme)
            open_chat(title)
            until(lambda: words in text_of(d, card), words, 10)
            time.sleep(0.5)
            screenshot(d, j.out / f"{name}-pt-{theme}.png")
        reload("en", "dark")
        open_chat(title)

    def watch():
        js(WATCH)

    def kept(when, message, words=None):
        """Since `watch`, the step `message` had done was on screen once in every frame, and `words`
        never went once there, unless the reply was said to start again."""
        time.sleep(0.4)
        frames = [json.loads(frame) for frame in js("return window.frames")]
        frames = [(text, steps) for text, steps in frames if message in text]
        done = next(i for i, (_, steps) in enumerate(frames) if steps)
        assert {steps for _, steps in frames[done:]} == {1}, f"{when}: {[(steps, text[-160:]) for text, steps in frames[done:] if steps != 1][:3]}"
        said = False
        for text, _ in frames if words else []:
            assert words in text or not said or "Trying again" in text, f"{when}: the words went: {text[-200:]}"
            said = words in text
        assert said or not words, f"{when}: never said"
        watch()

    def leave_and_return(title):
        new_chat()
        watch()
        open_chat(title)

    def first():
        @j.step("what is written during a reply says when it goes, and waits after the reply fails")
        def _():
            new_chat()
            # Slow refusals: the reply must not fail before both messages are written.
            begin(FAILED, failures="9 6")
            until(lambda: box().get_attribute("placeholder") == "Enter adds this to the task, Alt+Enter sends it when the task ends", "the words of the message box", 5)
            write("Bring the blue blanket")
            until(lambda: "Joins at the next step · Bring the blue blanket" in text_of(d, ".turn.live"), "the note", 5)
            write("Then write the shopping list", after=True)
            assert js("return !!document.querySelector('.turn.live')"), "the reply ended before both were written"
            assert "Bring the blue blanket" in disk() and "shopping list" in disk(), "not kept yet"
            until(lambda: BUSY in text_of(d, ".error-card"), "the failure", 30)
            until(lambda: waiting() == ["Bring the blue blanket", "Then write the shopping list"], "both messages", 5)
            head = text_of(d, ".queued-head")
            assert "paused" in head and "Send next" in head and "Resume" not in head, head
            screenshot(d, j.out / "waiting-messages-failed.png")
            time.sleep(3)
            assert not asked("blanket") and not asked("shopping list"), "sent without asking"

        @j.step("a message left waiting can be removed, edited and sent")
        def _():
            press("Remove from the queue", "shopping list")
            box().send_keys("and plates")
            press("Edit", "blanket")
            assert waiting() == [], waiting()
            assert typed() == "Bring the blue blanket\nand plates", repr(typed())
            box().send_keys(Keys.RETURN)
            reply(d, "Hello from the test model")
            assert len(asked("Bring the blue blanket\nand plates")) == 1 and not asked("shopping list")
            assert "shopping list" not in disk()

        @j.step("Stop leaves it waiting too, and the card says who stopped the reply")
        def _():
            new_chat()
            begin(STOPPED, failures=1)
            write("Something short")
            until(lambda: "Something short" in text_of(d, ".turn.live"), "the note", 5)
            js("document.querySelector('.send-btn.stop').click()")
            until(lambda: waiting() == ["Something short"], "the message", 5)
            until(lambda: "You stopped it before the answer began." in text_of(d, ".error-card"), "the reason", 5)
            assert js("return !!document.querySelector('.error-card.notice')"), "a stopped reply drawn as a failure"
            screenshot(d, j.out / "stopped-reply.png")
            time.sleep(3)
            assert not asked("Something short"), "sent without asking"
            press("Send next")
            reply(d, "Hello from the test model")
            assert len(asked("Something short")) == 1 and waiting() == []

        @j.step("a temporary chat keeps nothing of it on disk")
        def _():
            new_chat()
            box().send_keys("Guess the ")
            until(lambda: "Guess the " in disk(), "the draft of a new chat", 3)
            js("document.querySelector('.temp-toggle').click()")
            assert typed() == "Guess the " and "Guess the " not in disk(), "still on disk once temporary"
            box().send_keys("word")
            time.sleep(1)
            assert "Guess the " not in disk(), "saved while typing"
            begin("", failures="9 6")
            assert "Guess the " not in disk(), "the sent message was kept"
            write("zebra")
            write("giraffe", after=True)
            until(lambda: waiting() == ["giraffe"], "the queued message", 5)
            assert js("return !!document.querySelector('.turn.live')"), "the reply ended before both were written"
            assert "zebra" not in disk() and "giraffe" not in disk()
            until(lambda: waiting() == ["zebra", "giraffe"], "both messages after the failure", 30)
            press("Edit", "zebra")
            new_chat()
            assert "zebra" not in disk() and "giraffe" not in disk()

        @j.step("a message for after the task goes once it ends, also while looking at another chat")
        def _():
            new_chat()
            begin("Read the map", failures=1)
            write("Fold it again", after=True)
            # By its id: the chat is named once it has an answer.
            chat = js("return document.querySelector('.conv-link.active').dataset.chatId")
            until(lambda: waiting() == ["Fold it again"], "the queued message", 5)
            new_chat()
            until(lambda: asked("Fold it again"), "the message to go by itself", 30)
            js("document.querySelector(`.conv-link[data-chat-id='${arguments[0]}']`).click()", chat)
            until(lambda: "Fold it again" in text_of(d, ".turn-user") and waiting() == [], "the message in its chat", 10)
            time.sleep(2)
            assert len(asked("Fold it again")) == 1, "sent twice"

        @j.step("a reply the model cannot give fails and offers another")
        def _():
            new_chat()
            write(f"{SPENT} [mock:spent test-model]")
            until(lambda: "Use another model" in text_of(d, card), "the card", 30)

        def away(text, tries):
            """Has the service go away after the first step, and presses "Try now" `tries` times."""
            new_chat()
            write(f"{text} [mock:away {tries + 3}]")
            for n in range(tries + 1):
                # Three quick tries fail first; each later one fails at once too.
                until(lambda: len(asked(text)) == n + 4 and "Next try in" in text_of(d, ".turn.live"), f"the wait after {n + 3} failures", 30)
                if n < tries:
                    try_now()

        def try_now():
            js("[...document.querySelectorAll('.turn.live .retry-choices button')].find(b => b.innerText.trim() === 'Try now').click()")

        def settings(section):
            d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
            until(lambda: section in text_of(d, ".settings-nav"), "Settings", 10)
            click_text(d, section, ".settings-nav")

        def close_settings():
            d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
            until(lambda: not js("return !!document.querySelector('.settings')"), "Settings closed", 10)

        def settings_know_what_calls_showed():
            """Opening Settings asks the service nothing; the status is the last real call's, until Test."""
            def status():
                # The provider in use comes first.
                return js("return document.querySelector('.card.provider .status-badge')?.textContent ?? ''")
            before = len(model_calls())
            settings("Model")
            until(lambda: status().startswith("On, no answer since "), "the status", 10)
            time.sleep(1)
            assert len(model_calls()) == before, f"Settings asked by itself: {[c['user'][:120] for c in model_calls()[before:]]}"
            screenshot(d, j.out / "provider-status.png")
            js("[...document.querySelectorAll('.card.provider > summary button')].find(b => b.textContent === 'Test' && !b.hidden).click()")
            until(lambda: status().startswith("On, answered at "), "the status after Test", 10)
            assert len(model_calls()) == before + 1, "Test makes one call"
            assert not js("return document.querySelector('.card.provider').open"), "Test opened the card"
            close_settings()

        @j.step("work done waits for a service that went away, says since when, and Try now asks at once")
        def _():
            away(GARDEN, 3)
            line = text_of(d, ".turn.live .status-line")
            assert "No answer since " in line, line
            below = text_of(d, ".turn.live .retry-below")
            assert "Stop" in below and "is saved" in below, below
            # One thing at a time: the wait, not also how much of a call is written.
            lines = js("return [...document.querySelectorAll('.turn.live .status-line')].map((e) => e.innerText)")
            assert len(lines) == 1 and "Writing" not in lines[0], lines
            assert "1 of 2 done" in text_of(d, ".turn.live"), text_of(d, ".turn.live")
            for theme in ("Dark", "Light"):
                settings("Appearance")
                click_text(d, theme, ".settings-body")
                close_settings()
                time.sleep(0.5)
                screenshot(d, j.out / f"long-outage-{theme.lower()}.png")
            before = time.monotonic()
            try_now()
            reply(d, "The list of plants is ready.")
            # The wait it was in lasts over a minute.
            assert time.monotonic() - before < 12, "it sat out the wait"
            assert len(asked(GARDEN)) == 8, len(asked(GARDEN))
            # The plan was left with a step open, so the answer is read once, after it came.
            assert len(read_back(GARDEN)) == 1, len(read_back(GARDEN))
            assert not js("return !!document.querySelector('.retry-below')")

        @j.step("a reply that keeps breaking off is started again twice, and the card says why it stopped")
        def _():
            new_chat()
            watch()
            write(f"{HEDGE} [mock:cut 3]")
            until(lambda: "Continue" in text_of(d, ".error-card"), "the card", 40)
            # The step, then the reply three times: each may be charged for.
            assert len(asked(HEDGE)) == 4, len(asked(HEDGE))
            assert "Use another model" in text_of(d, ".error-card"), text_of(d, ".error-card")
            detail = js("return document.querySelector('.error-card .error-details div').textContent")
            assert "The connection broke off 3 times" in detail, detail
            js("document.querySelector('.error-card .error-details').open = true")
            kept("the failure", HEDGE, WORDS)
            screenshot(d, j.out / "broken-reply.png")
            leave_and_return(HEDGE)
            kept("coming back", HEDGE, WORDS)
            click_text(d, "Continue", ".error-card")
            until(lambda: not text_of(d, ".error-card"), "the reply to go on", 10)
            reply(d, "The list of plants is ready.")
            kept("Continue", HEDGE, WORDS)
            assert len(asked(HEDGE)) == 5, len(asked(HEDGE))

        @j.step("what a failed reply had done is on screen once, also while it goes on and the chat is left")
        def _():
            new_chat()
            watch()
            write(f"{ORCHARD} [mock:refuse 1 12]")
            until(lambda: "Continue" in text_of(d, ".error-card"), "the card", 40)
            kept("the failure", ORCHARD)
            screenshot(d, j.out / "failed-after-step.png")
            leave_and_return(ORCHARD)
            kept("coming back after the failure", ORCHARD)
            click_text(d, "Continue", ".error-card")
            until(lambda: WORDS in text_of(d, ".turn.live"), "the reply to go on", 20)
            kept("Continue", ORCHARD, WORDS)
            leave_and_return(ORCHARD)
            kept("coming back in the middle", ORCHARD, WORDS)
            screenshot(d, j.out / "going-on-after-step.png")
            reload()
            watch()
            open_chat(ORCHARD)
            kept("a window opened in the middle", ORCHARD, WORDS)
            reply(d, "The list of plants is ready.")
            kept("the end", ORCHARD, WORDS)

        @j.step("words taken back leave the disk, and the last ones stay above the next message")
        def _():
            new_chat()
            watch()
            # Silent for longer than a running reply takes to be saved.
            write(f"{FENCE} [mock:cut 3 2]")
            chat = js("return document.querySelector('.conv-link.active').dataset.chatId")
            partial = f"partials/{chat}.txt"
            until(lambda: partial in chat_files(), "the words on disk", 20)
            until(lambda: "Trying again" in text_of(d, ".turn.live"), "the notice", 10)
            assert partial not in chat_files(), "Cortex closing now would bring them back"
            until(lambda: "Continue" in text_of(d, ".error-card"), "the card", 40)
            kept("the failure", FENCE, WORDS)
            write(GATE)
            reply(d, "Hello from the test model")
            kept("another message", FENCE, WORDS)
            order = text_of(d, ".chat-column")
            assert order.index(WORDS) < order.index(GATE), order

        @j.step("Stop keeps the step and the words where they were")
        def _():
            new_chat()
            watch()
            write(f"{POND} [mock:cut 9 60]")
            until(lambda: WORDS in text_of(d, ".turn.live"), "the words", 20)
            js("document.querySelector('.send-btn.stop').click()")
            until(lambda: not js("return !!document.querySelector('.turn.live')"), "the end", 10)
            kept("Stop", POND, WORDS)

        @j.step("a reply that says something and then goes silent is kept, but not a temporary one")
        def _():
            new_chat()
            write(f"{HALF} [mock:half]")
            until(lambda: SAID in text_of(d, ".turn.live"), "the first words", 20)
            kept_chat = js("return document.querySelector('.conv-link.active').dataset.chatId")
            new_chat()
            js("document.querySelector('.temp-toggle').click()")
            write(f"{SECRET} [mock:half]")
            until(lambda: SAID in text_of(d, ".turn.live"), "the first words", 20)
            # Longer than the interval a running answer is saved at.
            time.sleep(3)
            kept = sorted(name for name in chat_files() if name.startswith("partials/"))
            # Only the ordinary chat's: the temporary one never reaches the disk.
            assert kept == [f"partials/{kept_chat}.txt"], f"kept on disk: {kept}"

        @j.step("one chat fails and Cortex closes in the middle of another reply")
        def _():
            new_chat()
            begin("Water the plants")
            until(lambda: BUSY in text_of(d, ".error-card"), "the failure", 30)
            # Its fifth long wait lasts over two minutes, so the app closes during it.
            away(BALCONY, 4)
            settings_know_what_calls_showed()
            new_chat()
            # Silent for longer than the rest of this phase takes, so the app closes during it.
            begin(CLOSED, failures="1 120")
            write(MAPS)
            write(TYRES, after=True)
            until(lambda: MAPS in text_of(d, ".turn.live") and waiting() == [TYRES], "both messages", 5)
            # Typed and not sent, in the chat and in a new one.
            box().send_keys(TYPED)
            until(lambda: TYPED in disk(), "the text being typed", 3)
            assert js("return !!document.querySelector('.turn.live')"), "the reply ended too soon"
            new_chat()
            box().send_keys(PLAN)
            until(lambda: PLAN in disk(), "the text of the new chat", 3)
            # WebKit writes local storage to disk a moment later.
            time.sleep(1.5)

    def reopened():
        @j.step("after a restart the messages wait to be sent, and the chat says Cortex closed")
        def _():
            js("localStorage.setItem('theme', 'dark'); window.beforeReload = true; location.reload()")
            until(lambda: js("return !window.beforeReload && !!document.querySelector('.sidebar .conv-link')"), "the window", 20)
            until(lambda: typed() == PLAN, "what was typed in the new chat", 10)
            open_chat(CLOSED)
            assert typed() == TYPED, repr(typed())
            until(lambda: waiting() == [MAPS, TYRES], "both messages", 10)
            assert "paused" in text_of(d, ".queued-head")
            assert "Cortex closed before the answer began." in text_of(d, ".error-card"), text_of(d, ".error-card")
            screenshot(d, j.out / "waiting-messages-reopened.png")
            time.sleep(3)
            assert not asked(MAPS) and not asked(TYRES), "sent without asking"

        @j.step("each one goes only when asked, once")
        def _():
            press("Send next")
            reply(d, "Hello from the test model")
            # The words are there before the turn is over: wait for its end, then watch a moment.
            until(lambda: not js("return !!document.querySelector('.turn.live, .send-btn.stop')"), "the reply to end", 30)
            time.sleep(2)
            assert len(asked(MAPS)) == 1 and not asked(TYRES), "the rest went by itself"
            assert waiting() == [TYRES]
            press("Send next")
            until(lambda: len(asked(TYRES)) == 1 and waiting() == [], "the second message", 10)

        @j.step("what was on screen when Cortex closed is there, said to be unfinished, with Continue")
        def _():
            open_chat(HALF)
            until(lambda: SAID in text_of(d, ".transcript"), "the words that were on screen", 10)
            card = text_of(d, ".error-card")
            assert "Cortex closed before this answer finished" in card and "Continue" in card, card
            assert js("return !!document.querySelector('.error-card.notice')"), "drawn as a failure"
            pictures("unfinished-reply", HALF, "antes de esta resposta terminar")

        @j.step("and they stay while the reply goes on from there")
        def _():
            watch()
            click_text(d, "Continue", card)
            until(lambda: SAID in text_of(d, ".turn.live"), "the reply to go on", 20)
            time.sleep(0.4)
            frames = [json.loads(frame)[0] for frame in js("return window.frames")]
            assert all(SAID in text for text in frames), frames
            js("document.querySelector('.send-btn.stop').click()")
            until(lambda: not js("return !!document.querySelector('.turn.live')"), "the end", 10)

        @j.step("while the list of models is still coming, the chat names its model and offers no setup")
        def _():
            open_chat(HALF)
            local = lambda vendor, on: invoke(d, "chat_save_provider", {"provider": {"vendor": vendor, "enabled": on,
                                              "baseUrl": os.environ["CORTEX_MOCK_URL"] + "/slow" if on else None,
                                              "customModels": []}})
            local("ollama", True)
            local("llamacpp", True)
            try:
                for theme in ("dark", "light"):
                    reload("pt", theme)
                    open_chat(HALF)
                    bar = text_of(d, ".chat-bottom")
                    assert "Adicionar um fornecedor" not in bar and "Resposta direta" not in bar, bar
                    assert "Test Model" in bar, bar
                    # A model button with no menu yet: the list has not arrived.
                    listed = "return document.querySelector('.model-btn')?.getAttribute('aria-haspopup') === 'menu'"
                    assert not js(listed), "the list had already arrived"
                    screenshot(d, j.out / f"models-loading-pt-{theme}.png")
                    until(lambda: js(listed), "the list", 20)
            finally:
                local("ollama", False)
                local("llamacpp", False)
                reload("en", "dark")

        @j.step("work that waited for the service is offered again, and nothing was asked meanwhile")
        def _():
            before = len(asked(BALCONY))
            open_chat(BALCONY)
            until(lambda: "This reply stopped before it finished" in text_of(d, ".error-card"), "the card", 10)
            screenshot(d, j.out / "long-outage-reopened.png")
            time.sleep(2)
            assert len(asked(BALCONY)) == before, "it started by itself"
            js("[...document.querySelectorAll('.error-card button')].find(b => b.innerText.trim() === 'Continue').click()")
            until(lambda: not text_of(d, ".error-card"), "the reply to go on", 10)
            reply(d, "The list of plants is ready.")
            assert len(asked(BALCONY)) == before + 1

        @j.step("a chat whose reply failed before the restart still says why")
        def _():
            open_chat("Water the plants")
            until(lambda: BUSY in text_of(d, ".error-card"), "the reason", 10)
            card = text_of(d, ".error-card")
            assert "Continue" in card and "429" not in card and "http" not in card, card
            detail = js("return document.querySelector('.error-card .error-details div').textContent")
            assert "HTTP 429" in detail, detail
            screenshot(d, j.out / "waiting-messages-reason.png")

        @j.step("a failed reply opened again offers another model, marks the one that failed and goes on with it")
        def _():
            open_chat(SPENT)
            until(lambda: "Use another model" in text_of(d, card), "the offer", 10)
            invoke(d, "chat_save_provider", {"provider": {"vendor": "openai", "enabled": True,
                   "baseUrl": os.environ["CORTEX_MOCK_URL"] + "/v1", "customModels": ["test-model", "test-model-2"]}})
            reload()
            open_chat(SPENT)
            until(lambda: "Use another model" in text_of(d, card), "the offer", 10)
            pictures("failed-reopened", SPENT, "Usar outro modelo")
            before = len(model_calls())
            button("Use another model")
            picked = lambda name: d.find_element(By.CSS_SELECTOR, f".model-menu button[title='{name}']")
            # The picker opens at once and says that it is looking until the models are known.
            until(lambda: js("return [...document.querySelectorAll('.model-menu button')].some(b => b.title === 'test-model-2' || b.textContent.includes('More models'))"), "the picker's models", 10)
            if not js("return !!document.querySelector(\".model-menu button[title='test-model-2']\")"):
                js("[...document.querySelectorAll('.model-menu button')].find(b => b.textContent.includes('More models')).click()")
            failed = picked("test-model")
            assert not failed.is_enabled() and "Just failed" in failed.get_attribute("textContent")
            time.sleep(0.5)
            screenshot(d, j.out / "failed-reopened-picker.png")
            assert len(model_calls()) == before, "sent before the person chose"
            picked("test-model-2").click()
            until(lambda: not js("return !!document.querySelector(arguments[0])", card), "the failed card to go", 30)
            reply(d, "Hello from the test model")
            assert [c["model"] for c in model_calls()[before:] if c["stream"] and SPENT in c["user"]] == ["test-model-2"]
            assert js("return document.querySelectorAll('.turn-user').length") == 1

    {"first": first, "reopened": reopened}[phase]()
    return int(j.failed())


if __name__ == "__main__":
    driver = connect()
    try:
        sys.exit(run(driver, sys.argv[1], sys.argv[2]))
    finally:
        driver.quit()
