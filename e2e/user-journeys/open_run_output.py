"""R6.20b: from Today to the fifth file of one routine run, its recorded version, and back to the
same button, with the keyboard only; then the same again after the app restarts.

Two routines of one agent, the first run twice. Each run leaves a report and four files, the last
two with the same name, and the fifth is edited afterwards, so the newest file, the newest run and
the newest version are all the wrong answer."""
import json
import pathlib
import sys
import time

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, invoke, screenshot, text_of, until

phase = sys.argv[2]
d = connect()
j = Journey(f"open-run-output-{phase}", sys.argv[1], d)
js = d.execute_script
record = j.out / "open-run-output.json"
created = "2026-12-17T08:00:00Z"
agent = {"id": "garden", "name": "Scout", "createdAt": created, "keepRunFiles": True}
FIFTH = "notes.md (2)"


def routine(task_id, title, word):
    return {"id": task_id, "title": title, "agentId": agent["id"], "enabled": False, "allowChanges": True,
            "prompt": f"Update the garden notes. [mock:files {word}]", "frequency": {"kind": "daily", "time": "08:00"},
            "createdAt": created}


def run_once(task):
    """Runs the routine in a chat of its own and gives the run with its five results."""
    seen = {r.get("runId") for t in invoke(d, "chat_list_tasks") if t["id"] == task["id"] for r in t.get("runs", [])}
    invoke(d, "chat_save_task", {"task": task})
    invoke(d, "chat_run_task", {"id": task["id"]})

    def ended():
        current = next(t for t in invoke(d, "chat_list_tasks") if t["id"] == task["id"])
        return next((r for r in current.get("runs", []) if r.get("runId") not in seen), None)

    end = until(ended, "the routine's own end", 40)
    assert end["status"] == "ok", end
    ask = {"agent": agent["id"], "task": task["id"], "run": end["runId"], "expected": None}
    result = until(lambda: (r := invoke(d, "list_run_outputs", ask))["kind"] == "recorded" and r, "the recorded run", 15)
    assert [o["title"] for o in result["outputs"]] == [task["title"], "beds.md", "tools.md", "notes.md", "notes.md"], result["outputs"]
    return result


def key_of(run, page="today"):
    """How the row of Today, or the bar of the agent's page, names a run: its whole identity."""
    who, chat = run["invocation"]["agentRun"], run["invocation"]["chatId"]
    last = [chat, who["runId"]] if page == "today" else [who["runId"], chat]
    return json.dumps([who["agentId"], who["taskId"], *last], separators=(",", ":"))


# --- the keyboard ---------------------------------------------------------------------------------

def press(*keys):
    ActionChains(d).send_keys(*keys).perform()


def focus():
    """What has the focus: the run it belongs to on Today or the agent's page, its key and text."""
    return js("""const e = document.activeElement;
        return { today: e.closest('[data-today-result]')?.dataset.todayResult ?? null,
                 run: e.closest('[data-run-key]')?.dataset.runKey ?? null,
                 key: e.dataset.resultKey ?? null, text: e.innerText.trim(), name: e.getAttribute('aria-label') ?? e.title,
                 visible: e.matches(':focus-visible'), composer: e.matches('textarea.composer-input') }""")


def tab_to(wanted, what, back=False, limit=200):
    """Tab (or Shift+Tab) until `wanted` has the focus. Never a click, never `focus()`."""
    for _ in range(limit):
        if back:
            ActionChains(d).key_down(Keys.SHIFT).send_keys(Keys.TAB).key_up(Keys.SHIFT).perform()
        else:
            press(Keys.TAB)
        at = focus()
        if wanted(at):
            assert at["visible"], f"no focus ring on {what}"
            return at
    raise AssertionError(f"{limit} tabs did not reach {what}; at {focus()}")


def expanded():
    return js("return [...document.querySelectorAll('.today-more[aria-expanded=true]')].map(e => e.closest('[data-today-result]').dataset.todayResult)")


def files(selector):
    return js("return [...document.querySelectorAll(arguments[0] + ' .result-chip')].map(e => e.innerText.trim())", selector)


def today():
    """A new visit to Today, from the keyboard's starting place: its message box."""
    js("document.querySelector('.sidebar [data-nav=chat]').click()")
    until(lambda: js("return !!document.querySelector('.today-result')") and focus()["composer"], "Today, ready to type", 20)


def reads_fifth(word):
    until(lambda: f"Written by the {word} run." in text_of(d, ".artifact-panel"), "the fifth file's recorded text", 10)
    shown = text_of(d, ".artifact-panel")
    assert "south/notes.md" in shown and "Edited later" not in shown, shown[:200]


def go_back(backwards=True):
    """To the sidebar's Back. From Today it goes forwards, round the end of the page, because
    Shift+Tab in the message box changes the approval mode."""
    tab_to(lambda at: at["name"] == "Back", "Back", back=backwards)
    press(Keys.RETURN)


def from_today(run, word):
    """The whole path for one run, ending on the button it opened."""
    key = key_of(run)
    tab_to(lambda at: at["today"] == key and at["key"] == "more", "More results")
    press(Keys.RETURN)
    until(lambda: len(files(f"[data-today-result='{key}']")) == 5, "the run's five results", 10)
    assert expanded() == [key], "only this run opened"
    assert js("return !!document.querySelector('.today')"), "the row behind the button did not open"
    at = focus()
    assert at["today"] == key and at["key"] == "more", f"expanding kept the focus: {at}"
    for _ in range(5):
        press(Keys.TAB)
    at = focus()
    assert at["today"] == key and " ".join(at["text"].split()) == FIFTH, at
    button = at["key"]
    press(Keys.RETURN)
    reads_fifth(word)
    chat = run["invocation"]["chatId"]
    assert js("return document.querySelector('.artifact-panel') && !document.querySelector('.today')"), chat
    go_back()
    until(lambda: focus()["key"] == button and focus()["today"] == key, "the focus back on the fifth result", 10)
    assert expanded() == [key]
    return button


# --- the journey ----------------------------------------------------------------------------------

if phase == "run":
    record.unlink(missing_ok=True)

    @j.step("two routines leave five results each, two with one name, and the fifth is edited later")
    def _():
        # The one folder its runs may write in, which run.sh allowed: the picker does it for a person.
        settings = invoke(d, "get_app_settings")
        assert settings["filesystem_allowed_roots"] == [str(pathlib.Path.home() / "Garden")], settings
        settings.update(filesystem_write_enabled=True)
        invoke(d, "save_app_settings", {"settings": settings})
        invoke(d, "set_connector_enabled", {"connectorId": "filesystem", "enabled": True})
        invoke(d, "chat_save_agent", {"agent": agent})
        first = run_once(routine("journal", "Garden journal", "spring"))
        balcony = run_once(routine("balcony", "Garden journal, balcony", "balcony"))
        second = run_once(routine("journal", "Garden journal", "autumn"))
        fifth = first["outputs"][4]
        saved = invoke(d, "chat_save_canvas", {"id": fifth["artifactId"], "title": None, "content": "# south/notes.md\n\nEdited later.\n"})
        assert len(saved["versions"]) == 2
        record.write_text(json.dumps({"first": first, "balcony": balcony, "second": second}), encoding="utf-8")
        # The window learns of the agent, saved here without its page, as at the next start.
        js("location.reload()")
        until(lambda: js("return document.querySelectorAll('.today-result').length") == 3, "the three runs on Today", 20)
        return "3 runs, 15 results"

if not record.exists():
    d.quit()
    sys.exit("no recorded runs to open")
runs = json.loads(record.read_text(encoding="utf-8"))


@j.step("Today to the fifth result of the older run, and back to its button, by keyboard only")
def _():
    today()
    assert expanded() == [], "a new visit starts closed"
    from_today(runs["first"], "spring")
    return f"{FIFTH}: the recorded version, not the later edit"


@j.step("another visit starts clean, and its own run comes back to its own button")
def _():
    before = focus()
    today()
    assert expanded() == []
    from_today(runs["balcony"], "balcony")
    go_back(backwards=False)
    # The first visit kept its own expanded run.
    until(lambda: expanded() == [before["today"]], "the first visit as it was left", 10)
    return "two visits, two runs"


@j.step("Report and the row keep their own Enter")
def _():
    today()
    key = key_of(runs["first"])
    tab_to(lambda at: at["today"] == key and at["key"] == "report", "Report")
    press(Keys.RETURN)
    until(lambda: "Started by" in text_of(d, ".artifact-panel"), "the run's report", 10)
    go_back()
    until(lambda: focus()["today"] == key and focus()["key"] == "report", "the focus back on Report", 10)
    assert expanded() == []
    tab_to(lambda at: at["today"] == key and at["key"] == "row", "the row", back=True)
    press(Keys.RETURN)
    until(lambda: "The garden notes are ready." in text_of(d, ".turn-assistant .markdown"), "the run's chat", 10)
    go_back()
    until(lambda: focus()["today"] == key and focus()["key"] == "row", "the focus back on the row", 10)
    return "report, chat"


@j.step("typing after Back keeps the focus where the person is")
def _():
    today()
    key = key_of(runs["first"])
    tab_to(lambda at: at["today"] == key and at["key"] == "report", "Report")
    press(Keys.RETURN)
    until(lambda: "Started by" in text_of(d, ".artifact-panel"), "the run's report", 10)
    # A key pressed in the frame that draws Today, before the focus could move.
    js("""document.querySelector('.sidebar button[title=Back]').click();
        const type = () => document.querySelector('.today-result') ? document.dispatchEvent(new KeyboardEvent('keydown', { key: 'a' })) : requestAnimationFrame(type);
        requestAnimationFrame(type);""")
    until(lambda: focus()["composer"], "the message box", 10)
    time.sleep(0.5)
    assert focus()["composer"], focus()


@j.step("the agent's page lists each run apart, and returns to its fifth result")
def _():
    js("document.querySelector('.sidebar [data-nav=agents]').click()")
    until(lambda: js("const row = [...document.querySelectorAll('.main button, .main [role=button]')].find(e => e.innerText.includes('Scout')); if (row) row.click(); return !!row"), "the agent", 10)
    run = key_of(runs["first"], "agent")
    bar = f"[data-run-key='{run}']"
    until(lambda: len(files(bar)) == 5, "four results and one more", 15)
    assert len(js("return document.querySelectorAll('[data-run-key^=\"[\"]')")) == 3, "one bar per run"
    assert "Also in this chat" not in text_of(d, ".run-list"), "every file belongs to its run"
    tab_to(lambda at: at["run"] == run and at["text"] == "1 more", "1 more")
    press(Keys.RETURN)
    at = until(lambda: focus() if focus()["text"] != "1 more" else None, "the revealed result", 5)
    assert at["run"] == run and " ".join(at["text"].split()) == FIFTH, at
    press(Keys.RETURN)
    reads_fifth("spring")
    go_back()
    until(lambda: focus()["run"] == run and focus()["key"] == at["key"], "the focus back on the fifth result", 10)
    return "3 bars"


@j.step("a deleted result says so, and nothing else opens")
def _():
    if phase == "run":
        return "after the restart"
    today()
    key = key_of(runs["second"])
    tab_to(lambda at: at["today"] == key and at["key"] == "more", "More results")
    press(Keys.RETURN)
    until(lambda: len(files(f"[data-today-result='{key}']")) == 5, "the run's five results", 10)
    invoke(d, "chat_delete_artifact", {"id": runs["second"]["outputs"][4]["artifactId"]})
    for _ in range(5):
        press(Keys.TAB)
    press(Keys.RETURN)
    until(lambda: "This result is no longer available." in js("return document.body.innerText"), "the notice", 10)
    assert js("return !!document.querySelector('.today') && !document.querySelector('.artifact-panel')")


@j.step("light, dark, compact and right to left")
def _():
    if phase != "run":
        return "in the first launch"
    key = key_of(runs["first"])

    def shot(name, theme, language, size):
        d.set_window_size(*size)
        js("localStorage.setItem('theme', arguments[0]); localStorage.setItem('cortex.uiLanguage', arguments[1]); location.reload()", theme, language)
        until(lambda: js("return document.documentElement.dataset.theme === arguments[0] && !!document.querySelector('.today-result')", theme), f"Today in {name}", 20)
        until(lambda: focus()["composer"], "the message box", 10)
        tab_to(lambda at: at["today"] == key and at["key"] == "more", "More results")
        press(Keys.RETURN)
        until(lambda: len(files(f"[data-today-result='{key}']")) == 5, "the five results", 10)
        for _ in range(5):
            press(Keys.TAB)
        js("document.activeElement.scrollIntoView({ block: 'center' })")
        time.sleep(0.6)
        assert js("return document.documentElement.scrollWidth <= innerWidth"), f"sideways scroll in {name}"
        # Every control of the row stays inside it, whole.
        assert js("""const row = document.querySelector('[data-today-result]').parentElement.getBoundingClientRect();
            return [...document.querySelectorAll('[data-today-result] button')].every(e => { const r = e.getBoundingClientRect(); return r.left >= row.left && r.right <= row.right; })"""), f"a control outside its row in {name}"
        screenshot(d, j.out / f"open-run-output-{name}.png")

    wide, compact = (1280, 840), (640, 840)
    shot("light", "light", "en", wide)
    shot("dark", "dark", "en", wide)
    shot("compact", "light", "en", compact)
    shot("arabic", "light", "ar", wide)
    shot("arabic-compact", "dark", "ar", compact)
    d.set_window_size(*wide)
    js("localStorage.setItem('theme', 'light'); localStorage.setItem('cortex.uiLanguage', 'en'); location.reload()")
    until(lambda: js("return !!document.querySelector('.today-result')"), "Today in English", 20)
    return "5 screenshots"


d.quit()
sys.exit(int(j.failed()))
