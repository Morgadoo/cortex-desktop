"""The window "Usage and context" on chats made up for it: how full a chat is, what it cost and what
the next message carries, with every state the window has.

    python3 usage_context.py OUT prepare          the chats, in the run's empty profile
    python3 usage_context.py OUT run              the journey
    python3 usage_context.py OUT shots PREFIX     pictures of each state, named PREFIX-…"""
import json
import pathlib
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, invoke, screenshot, until, untranslated
from suite import chat_file, config_dir

OUT, PHASE = pathlib.Path(sys.argv[1]), sys.argv[2]
# 200 000 tokens at once by the catalogue, no size or price from anyone, and 1 000 000.
KNOWN, UNKNOWN, LARGE = "openai/claude-haiku-4-5", "openai/test-model", "openai/claude-opus-5-5"
AT = "2026-12-20T10:00:00Z"
INSTRUCTIONS = [("identity", 1280), ("how to use tools", 2450), ("skills", 608), ("app context", 153),
                ("interface language", 35), ("tools to load", 410)]
KNOWLEDGE = [("memories", 1860), ("knowledge pages", 2880), ("project", 640), ("project notebook", 1210)]


def words(tokens):
    """A text that counts as `tokens`: four letters each."""
    return ("seed soil rain leaf " * (tokens // 4 + 1))[:tokens * 4]


def said(role, tokens, opening=""):
    return {"role": role, "content": [{"type": "text", "text": opening + words(tokens)}]}


def looked(n, tokens):
    call = {"type": "toolcall", "id": {"provider": f"call-{n}"}, "function": {"name": "web_search", "arguments": {"query": "when to sow beans"}}}
    result = {"type": "toolresult", "call": {"provider": f"call-{n}"}, "name": "web_search", "content": [{"type": "text", "text": words(tokens)}]}
    return [{"role": "assistant", "content": [call]}, {"role": "user", "content": [result]}]


def chat(name, title, messages, model=KNOWN, measured=0, parts=(), cost=0.0, estimated=0.0, broken=0.0, spent=(0, 0), summary=None):
    record = {
        "schema": 2, "id": name, "title": title, "projectId": None, "model": model, "createdAt": AT, "updatedAt": AT,
        "messages": messages, "promptParts": [{"name": n, "tokens": t} for n, t in parts], "summary": summary,
        "usage": {"inputTokens": spent[0], "outputTokens": spent[1], "cost": cost, "estimatedCost": estimated,
                  "brokenCost": broken, "contextTokens": measured, "cachedTokens": 0},
    }
    chat_file(name).write_text(json.dumps(record), encoding="utf-8")


def prepare():
    (config_dir() / "chat" / "conversations").mkdir(parents=True, exist_ok=True)
    talk = lambda turns, each: [m for i in range(turns) for m in (said("user", each // 8, f"Question {i + 1}. "), said("assistant", each))]
    chat("nearly-empty", "Beans on the balcony", talk(1, 90), measured=9300, parts=INSTRUCTIONS, cost=0.0097, spent=(9300, 90))
    half = talk(5, 2400) + [m for n in range(6) for m in looked(n, 7200)] + talk(3, 2600)
    chat("half-full", "A garden plan for the year", half, measured=90400, parts=INSTRUCTIONS + KNOWLEDGE, cost=1.3842, spent=(1248300, 27150))
    full = talk(14, 5200) + [m for n in range(9) for m in looked(n, 6400)] + talk(3, 5200)
    summary = {"text": words(700), "upto": 4, "createdAt": AT}
    chat("nearly-full", "Everything about the greenhouse", full, measured=173600, parts=INSTRUCTIONS + KNOWLEDGE,
         cost=4.871, estimated=0.31, broken=0.31, spent=(4620900, 101400), summary=summary)
    chat("no-price", "Names for a cat", talk(4, 900), model=UNKNOWN, measured=12460, parts=INSTRUCTIONS, estimated=0.9, spent=(41870, 3900))
    # One exchange: nothing is older than the last question, however full the chat is.
    chat("latest-only", "One long letter", talk(1, 124000), measured=148200, parts=INSTRUCTIONS, cost=0.42, spent=(230000, 124000))
    # A large model counts at most 200 000 tokens before it folds, so the mark is far below 60 %.
    chat("large-window", "All the letters of a year", talk(12, 15000), model=LARGE, measured=214000, parts=INSTRUCTIONS, cost=3.2, spent=(900000, 124000))
    chat("outside-agent", "Written by another program", talk(1, 400), model="acp/claude-code")
    chat("no-messages", "Nothing here yet", [], model=None)


def main():
    d = connect(size=(1280, 840))
    js = d.execute_script

    def prefer(**values):
        js("for (const [k, v] of Object.entries(arguments[0])) localStorage.setItem(k, v); window.before = true; location.reload()", values)
        until(lambda: js("return !window.before && !!document.querySelector('.sidebar')"), "the page again", 30)

    def open_window(name):
        js("""document.querySelector('.modal-close')?.click();
              const link = [...document.querySelectorAll('.conv-link')].find((e) => e.textContent.includes(arguments[0]));
              link?.click(); return !!link""", json.loads(chat_file(name).read_text())["title"])
        if name == "no-messages":
            # No reply, so neither button: the message box has the command.
            until(lambda: js("return !document.querySelector('.turn') && !!document.querySelector('textarea.composer-input')"), "the empty chat", 15)
            box = d.find_element(By.CSS_SELECTOR, "textarea.composer-input")
            box.send_keys("/context")
            until(lambda: js("return !!document.querySelector('.popover .menu-item')"), "the command", 10)
            box.send_keys(Keys.ENTER)
            until(lambda: js("return !!document.querySelector('.modal .empty-state')"), "the window", 15)
            return
        # The meter shows with advanced options; everybody has the price under the last reply.
        meter = "[...document.querySelectorAll('.usage-meter, .reply-price')].pop()"
        until(lambda: js(f"return !!{meter}"), "the way to the window", 15)
        time.sleep(0.6)
        js(f"{meter}.click()")
        until(lambda: js("return !!document.querySelector('.modal .context-view') && !document.querySelector('.modal [aria-busy=true]')"), "the window", 15)
        time.sleep(0.5)

    return d, js, prefer, open_window


def shots(prefix):
    d, _, prefer, open_window = main()
    chats = ["nearly-empty", "half-full", "nearly-full", "no-price", "large-window", "latest-only"]
    for theme in ("light", "dark"):
        prefer(theme=theme)
        for name in chats:
            open_window(name)
            screenshot(d, OUT / f"{prefix}-{name}-{theme}.png")
    for language in ("pt", "ar"):
        prefer(theme="light", **{"cortex.uiLanguage": language})
        for name in ("half-full", "nearly-full"):
            open_window(name)
            screenshot(d, OUT / f"{prefix}-{name}-{language}.png")
    for language in ("en", "pt", "ar"):
        prefer(**{"cortex.uiLanguage": language})
        open_window("half-full")
        narrow(d, 360)
        time.sleep(1)
        screenshot(d, OUT / f"{prefix}-half-full-360-{language}.png")
    d.quit()


def narrow(d, width):
    """The app's window stops at 720 px, so a narrow page is a narrow dialog, with its 24 px on each side."""
    d.execute_script("document.querySelector('.modal').style.width = arguments[0]", f"{width - 48}px" if width else "")


def run():
    d, js, prefer, open_window = main()
    j = Journey("usage-context", OUT, d)
    card = lambda n: js("return document.querySelectorAll('.context-answers .card')[arguments[0]].innerText", n)
    number = lambda text: int("".join(c for c in text if c.isdigit()))

    def rows(css):
        return js("""return [...document.querySelectorAll(arguments[0])].map((e) => [e.querySelector('.parts-label > span').textContent,
                      e.querySelector('.parts-value').textContent])""", css)

    def bars():
        """The height of both bars, and the width of the narrowest part."""
        return js("""const size = (css) => [...document.querySelectorAll(css)].map((e) => e.getBoundingClientRect());
                     return { full: size('.context-fill > div')[0].height, parts: size('.parts-bar')[0].height,
                              narrowest: Math.min(...size('.parts-bar > span').map((r) => r.width)) }""")

    def fits(what):
        bad = js("""const box = document.querySelector('.modal').getBoundingClientRect(), head = document.querySelector('.modal-head').getBoundingClientRect();
                    const out = [...document.querySelectorAll('.modal *')].filter((e) => { const r = e.getBoundingClientRect(); return r.width && (r.left < box.left - 1 || r.right > box.right + 1); });
                    return [box.bottom > innerHeight && 'past the lower edge', (head.top < box.top || head.bottom > box.bottom) && 'title out of view', ...out.map((e) => e.className || e.tagName)].filter(Boolean)""")
        assert not bad, f"{what}: {bad}"
        sizes = bars()
        assert sizes["full"] >= 10 and sizes["parts"] >= 12 and sizes["narrowest"] >= 7, f"{what}: {sizes}"

    @j.step("the window answers how full the chat is and what it cost, and every part is there")
    def _():
        open_window("half-full")
        assert "45%" in card(0) and "60%" in card(0) and "90,400 of 200,000 tokens" in card(0), card(0)
        assert "$1.38" in card(1) and "1,248,300 tokens read, 27,150 written" in card(1), card(1)
        groups = rows(".parts > .parts-row, .parts > details > summary")
        assert sum(number(v) for _, v in groups) == 90400 and len(groups) == 5, groups
        js("document.querySelectorAll('.parts details').forEach((e) => { e.open = true })")
        alone = [g for g in groups if g[0] in ("Replies", "Your messages")]
        parts = rows(".parts-row.inner") + alone
        slices = invoke(d, "chat_context_breakdown", {"id": "half-full"})["slices"]
        assert len(parts) == len(slices) and sum(number(v) for _, v in parts) == 90400, (parts, slices)
        assert not [p for p in parts if p[0] == "Other instructions"], parts
        lefts = js("return [...new Set([...document.querySelectorAll('.parts-label')].map((e) => Math.round(e.getBoundingClientRect().left)))]")
        assert len(lefts) == 1, f"the words do not line up: {lefts}"
        return f"{len(groups)} groups, {len(parts)} parts"

    def spread(wide):
        """Text as wide as with the fonts of CI, where every space and digit comes from the emoji font."""
        js("""const style = document.documentElement.style;
              style.wordSpacing = arguments[0] ? '1em' : ''; style.letterSpacing = arguments[0] ? '.08em' : ''""", wide)

    def in_view(css):
        """Whether the last `css` is whole inside what the dialog shows of its content, and so on the screen."""
        return js("""const all = document.querySelectorAll(arguments[0]), e = all[all.length - 1].getBoundingClientRect();
                     const body = document.querySelector('.context-body').getBoundingClientRect();
                     return e.height > 0 && e.top >= body.top - 1 && e.bottom <= Math.min(body.bottom, innerHeight) + 1""", css)

    def nothing_lost(what, answers=True):
        """Holds with any font: what does not fit is scrolled to, and never cut or squeezed."""
        fits(what)
        for n in (1, 2) if answers else ():
            assert in_view(f".context-answers .card:nth-child({n})"), f"{what}: answer {n} is not whole before scrolling"
        beside = js("const b = document.querySelector('.context-body'); return b.scrollWidth - b.clientWidth")
        assert beside <= 1, f"{what}: {beside} px cut at the side"
        # A script can scroll what a person cannot, so the page has to offer it too.
        over = js("const b = document.querySelector('.context-body'); b.scrollTop = b.scrollHeight; return b.scrollHeight - b.clientHeight")
        assert over <= 1 or js("return getComputedStyle(document.querySelector('.context-body')).overflowY") == "auto", f"{what}: {over} px out of reach"
        assert in_view(".context-carries > *"), f"{what}: the last row is not reached"
        fits(f"{what}, at its end")
        return over

    @j.step("with a normal and a wide font nothing is cut: the answers first, the rest by scrolling, the bars whole")
    def _():
        seen = []
        try:
            for wide in (False, True):
                spread(wide)
                font = "wide" if wide else "normal"
                for height in (840, 560):
                    d.set_window_size(1280, height)
                    open_window("nearly-full")
                    j.shot(f"{font}-{height}")
                    seen.append(f"{font} {height}: {nothing_lost(f'{font} font, {height} px high', answers=height == 840)} px to scroll")
                d.set_window_size(1280, 840)
                open_window("nearly-full")
                narrow(d, 360)
                time.sleep(0.5)
                nothing_lost(f"{font} font, 360 px wide", answers=False)
        finally:
            spread(False)
            d.set_window_size(1280, 840)
        return "; ".join(seen)

    @j.step("past the mark it says what comes next, and offers a new chat")
    def _():
        open_window("nearly-full")
        assert "87%" in card(0) and "before it answers your next message" in card(0), card(0)
        assert "≈ $5.18" in card(1) and "is an estimate" in card(1), card(1)
        js("document.querySelector('.context-answers .btn').click()")
        until(lambda: js("return !document.querySelector('.modal-backdrop:not(.leaving)') && !document.querySelector('.turn')"), "a new chat", 10)
        open_window("latest-only")
        assert "does not make Cortex sum up its older part" in card(0), card(0)
        assert not js("return !!document.querySelector('.context-fill > i')"), "a mark at which nothing happens"
        open_window("large-window")
        left = js("return document.querySelector('.context-fill > i').style.insetInlineStart")
        assert "past 19%" in card(0) and "21%" in card(0) and left == "19%", (card(0), left)

    @j.step("with the keyboard alone a group opens, and Escape closes the window")
    def _():
        open_window("half-full")
        summary = lambda: js("return document.activeElement.matches('.parts summary')")
        for _ in range(6):
            if summary():
                break
            d.switch_to.active_element.send_keys(Keys.TAB)
        assert summary(), "Tab does not reach a group"
        d.switch_to.active_element.send_keys(Keys.ENTER)
        until(lambda: js("return document.activeElement.parentElement.open"), "the group to open", 5)
        small = js("return [...document.querySelectorAll('.modal button, .modal summary')].filter((e) => e.getBoundingClientRect().height < 32).map((e) => e.textContent)")
        assert not small, f"less than 32 px: {small}"
        d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
        until(lambda: not js("return !!document.querySelector('.modal-backdrop:not(.leaving)')"), "the window to close", 5)

    @j.step("what is not known is said: a size, a price, another program, a chat with nothing sent")
    def _():
        open_window("no-price")
        assert "assumes 128,000 tokens" in card(0) and "%" not in card(0).split("\n")[1], card(0)
        assert "Price not known" in card(1) and "Each message" not in card(1), card(1)
        open_window("outside-agent")
        assert "Another program answers" in card(0) and "reported no cost" in card(1), card(0) + card(1)
        open_window("no-messages")
        assert "Nothing sent yet" in js("return document.querySelector('.context-body').innerText")
        open_window("no-price")
        js("document.querySelector('.context-answers .btn').click()")
        until(lambda: js("return !!document.querySelector('.model-prices')"), "the prices in Settings", 10)
        js("document.querySelector('.modal-close')?.click()")

    @j.step("numbers that cannot be read are said, and can be tried again")
    def _():
        kept = chat_file("half-full").read_text(encoding="utf-8")
        open_window("half-full")
        js("document.querySelector('.modal-close').click()")
        chat_file("half-full").write_text("{", encoding="utf-8")
        try:
            js("[...document.querySelectorAll('.usage-meter, .reply-price')].pop().click()")
            until(lambda: js("return !!document.querySelector('.context-body .error-card')"), "the failure", 10)
            j.shot("failed")
        finally:
            chat_file("half-full").write_text(kept, encoding="utf-8")
        js("document.querySelector('.context-body .error-actions button').click()")
        until(lambda: js("return !!document.querySelector('.parts-bar')"), "the numbers", 10)
        assert js("return !!document.activeElement.closest('.modal')"), "the keyboard left the window"

    @j.step("in Portuguese and Arabic nothing is left in English, and it fits a narrow window")
    def _():
        for language in ("pt", "ar"):
            prefer(**{"cortex.uiLanguage": language, "cortex.showAdvanced": "on"})
            for name in ("nearly-full", "no-price"):
                open_window(name)
                js("document.querySelectorAll('.parts details').forEach((e) => { e.open = true })")
                time.sleep(0.5)
                left = [t for t in untranslated(d, language) if t in js("return document.querySelector('.modal').innerText")]
                assert not left, f"{language}: {left}"
                narrow(d, 360)
                time.sleep(0.5)
                over = js("const b = document.querySelector('.context-body'); return b.scrollWidth - b.clientWidth")
                assert over <= 1, f"{language} {name}: {over} px too wide"
                j.shot(f"{name}-{language}")

    d.quit()
    sys.exit(1 if j.failed() else 0)


if PHASE == "prepare":
    prepare()
elif PHASE == "run":
    run()
elif PHASE == "shots":
    shots(sys.argv[3])
