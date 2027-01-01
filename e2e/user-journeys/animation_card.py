"""An animation is code a model wrote, so the app asks before it draws one, showing the page: what
the card says in both themes, that declining writes nothing, and that Private refuses the download
of the renderer without asking.

    python3 animation_card.py OUT

`make_animation` exists only in a build with `media-extra`; any other build is skipped, with a line
that says so. The test model asks for the page (`[mock:animation]`). Nothing is approved, so no
renderer is downloaded and no animation is drawn. The Private step needs bubblewrap, as without a
sandbox the refusal gives that reason instead."""
import os
import sys
from pathlib import Path

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, invoke, reply, screenshot, text_of, until
from mock_model import ANIMATION, ANIMATION_REPLY

PROFILE = Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop"
TITLE = "Allow the assistant to run this animation’s code?"
DECLINED = "The user declined to run this code."
REFUSED = "Blocked by Private: the program this tool needs would be downloaded from outside this computer."

d = connect()
js = d.execute_script
if not js("return (window.cortexFeatures || []).includes('media-extra')"):
    print("skip  animation-card: this build has no animations; build with `cargo build --features media-extra`", flush=True)
    d.quit()
    sys.exit(0)
j = Journey("animation-card", sys.argv[1], d)


def ask(theme, listen=False):
    """A new chat that asks before every change, where the model calls `make_animation`."""
    js("localStorage.setItem('theme', arguments[0]); localStorage.setItem('cortex.chatApproval', 'ask'); location.reload()", theme)
    until(lambda: js("return document.documentElement.dataset.theme === arguments[0] && !!document.querySelector('.sidebar [data-nav=new]')", theme), f"the {theme} theme", 20)
    js("document.querySelector('.sidebar [data-nav=new]').click()")
    until(lambda: not js("return !!document.querySelector('.turn-user')"), "an empty chat", 10)
    if listen:
        # Every request for approval from here on, however briefly its card shows.
        js("window.asked = []; window.__TAURI__.event.listen('tool:approval_request', (e) => window.asked.push(e.payload)).then(() => { window.listening = true; })")
        until(lambda: js("return window.listening"), "the listener", 10)
    assert "Automatic" not in text_of(d, ".composer"), text_of(d, ".composer")
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
    box.click()
    box.send_keys("[mock:animation] Animate the title")
    box.send_keys(Keys.RETURN)


def nothing_made():
    """No source, video or renderer anywhere in the profile."""
    made = [p.relative_to(PROFILE) for p in PROFILE.rglob("*") if p.name in ("animations", "videos", "renderers", "index.html")]
    assert not made, made


def says(sentence):
    """The reason under the call, whole: nothing of it runs past the edge of its box."""
    shown = text_of(d, ".transcript .image-card .run-stderr")
    assert sentence in shown, shown or text_of(d, ".transcript")
    assert js("const e = [...document.querySelectorAll('.transcript .image-card .run-stderr')].pop(); return e.scrollWidth <= e.clientWidth && e.parentElement.scrollWidth <= e.parentElement.clientWidth"), "the reason is cut off"


def card_then_decline(theme):
    ask(theme)
    until(lambda: text_of(d, ".approval-card"), "the card", 45)
    assert text_of(d, ".approval-card .approval-head strong") == TITLE, text_of(d, ".approval-card")
    # Nothing is being drawn yet, and the chat does not say so.
    behind = text_of(d, ".canvas-step")
    assert "Wants to run an animation’s code" in behind and "Waiting for your approval" in behind, behind
    assert "Rendering" not in behind, behind
    # Asked because of the mode, not because Auto's review had a doubt.
    assert "Auto" not in text_of(d, ".approval-card"), text_of(d, ".approval-card")
    # A long page starts with its first lines; the whole of it is one click away.
    first = ANIMATION["source"].split("\n")[0]
    assert first in js("return [...document.querySelectorAll('.approval-card > .approval-code > pre')].pop().innerText"), text_of(d, ".approval-card")
    screenshot(d, j.out / f"animation-card-{theme}.png")
    js("document.querySelector('.approval-card summary').click()")
    whole = until(lambda: text_of(d, ".approval-card details[open] pre"), "the whole page", 10)
    assert whole.strip() == ANIMATION["source"].strip(), whole
    screenshot(d, j.out / f"animation-card-{theme}-whole.png")
    nothing_made()
    # Another drawing of the chat: the page stays open, and the keyboard on its button.
    js("window.card = document.querySelector('.approval-card'); [...card.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Decline').focus()")
    js("document.querySelector('.conv-link.active').click()")
    until(lambda: js("return !window.card.isConnected && !!document.querySelector('.approval-card')"), "the card drawn again", 10)
    assert text_of(d, ".approval-card details[open] pre").strip() == ANIMATION["source"].strip(), "the page closed"
    assert js("const a = document.activeElement; return a.textContent.trim() === 'Decline' && !!a.closest('.approval-card')"), "the keyboard left the card"
    js("[...document.querySelectorAll('.approval-card button')].find((b) => b.textContent.trim() === 'Decline').click()")
    reply(d, ANIMATION_REPLY)
    assert not js("return !!document.querySelector('.approval-card')"), "the card stayed"
    says(DECLINED)
    nothing_made()


@j.step("the card names the animation and shows its page; Decline writes nothing (light)")
def _():
    card_then_decline("light")
    return "title, first lines, whole page, nothing written"


@j.step("the same in the dark theme")
def _():
    card_then_decline("dark")
    return "title, first lines, whole page, nothing written"


@j.step("Private refuses the download without asking")
def _():
    js("document.querySelector('.composer .model-btn').click()")
    until(lambda: js("return !!document.querySelector('.profile-private')"), "the link to Private")
    js("document.querySelector('.profile-private').click()")
    until(lambda: js("return !!document.querySelector('.privacy-private input')"), "the switch")
    js("document.querySelector('.privacy-private input').click()")
    until(lambda: invoke(d, "chat_model_profiles")["settings"]["private"], "Private on")
    ask("light", listen=True)
    reply(d, ANIMATION_REPLY)
    says(REFUSED)
    assert not js("return window.asked.length || document.querySelectorAll('.approval-card').length"), "it asked"
    nothing_made()
    return "refused with its reason, no card, nothing downloaded"


d.quit()
sys.exit(int(j.failed()))
