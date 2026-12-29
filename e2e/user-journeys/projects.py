"""The project page (roadmap R4.1), as a user drives it, with no model: creating a project opens its
page; its tabs switch by click and from the keyboard, and Back and Forward walk them; the
instructions are edited and saved on the page; a fact added on the Memories tab applies to the
project only; a project opens at its Tasks; the Chats tab lists the project's chats and no other; New chat starts one in it.
And the Library's project scope (R4.8): "View in Library" opens the Library scoped to the project,
Memories lists only its facts, Pages says it is not kept per project, Everything shows every fact,
and the scope chosen is remembered after a reload.

    python3 projects.py OUT

The profile is seeded before the app starts (seed() below): a project "Lisbon trip" with two chats,
a project "Work" with one, and one chat in no project, written as the app writes them (plain JSON;
a fresh profile has no encryption at rest). Each step prints `pass` or `FAIL`, with a screenshot
after it in OUT."""
import json
import os
import pathlib
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import connect, screenshot, wait_for

OUT = pathlib.Path(sys.argv[1])
results = []

TRIP, WORK = "lisbon-trip", "work"
CHATS = [  # id, title, project, updated
    ("trip-hotels", "Hotels in Alfama", TRIP, "2026-05-02T10:00:00Z"),
    ("trip-food", "Where to eat", TRIP, "2026-05-01T10:00:00Z"),
    ("work-budget", "Q3 budget", WORK, "2026-05-03T10:00:00Z"),
    ("loose", "A chat in no project", None, "2026-05-04T10:00:00Z"),
]


def seed():
    """The projects and chats the Chats tab is checked against, in the test profile run.sh made."""
    home = pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop" / "chat"
    (home / "conversations").mkdir(parents=True, exist_ok=True)
    project = lambda pid, name: {"id": pid, "name": name, "instructions": "", "tone": "", "icon": "", "libraryId": None, "shareChats": True}
    (home / "projects.json").write_text(json.dumps([project(TRIP, "Lisbon trip"), project(WORK, "Work")]))
    repo = {"id": "garden", "name": "Garden", "path": str(home / "garden"), "addedAt": "2026-05-01T10:00:00Z"}
    (home / "repos.json").write_text(json.dumps([repo]))
    for cid, title, pid, updated in CHATS:
        chat = {"schema": 2, "id": cid, "title": title, "projectId": pid, "createdAt": updated, "updatedAt": updated, "messages": []}
        (home / "conversations" / f"{cid}.json").write_text(json.dumps(chat))


seed()
d = connect()
js = d.execute_script


def step(name):
    def wrap(fn):
        try:
            detail = fn() or ""
            results.append((name, "pass", detail))
        except Exception as e:  # noqa: BLE001 — a journey reports, it does not raise
            results.append((name, "FAIL", f"{type(e).__name__}: {str(e)[:300]}"))
        print(f"{results[-1][1]:5} projects: {name}: {results[-1][2]}", flush=True)
        try:
            screenshot(d, OUT / f"projects-{len(results):02d}.png")
        except Exception:  # noqa: BLE001
            pass
        return fn
    return wrap


def invoke(command, args=None):
    """A backend command, to check what the page shows against the record."""
    d.set_script_timeout(30)
    out = d.execute_async_script(
        "const done = arguments[arguments.length - 1];"
        "window.__TAURI__.core.invoke(arguments[0], arguments[1]).then(done, (e) => done({ error: String(e) }));",
        command, args or {})
    assert not (isinstance(out, dict) and "error" in out), out
    return out


def click(text, scope="body"):
    """The last visible button reading `text` inside the last `scope`."""
    ok = js("""const scopes = [...document.querySelectorAll(arguments[1])]; const scope = scopes[scopes.length - 1];
               const b = scope && [...scope.querySelectorAll('button')].filter((b) => b.offsetParent && b.textContent.trim() === arguments[0]).pop();
               if (!b || b.disabled) return false; b.scrollIntoView({ block: 'center' }); b.click(); return true;""", text, scope)
    assert ok, f"no button {text!r} in {scope}"


def heading():
    return js("return document.querySelector('.project-page h1')?.textContent || ''")


def tabs():
    return js("return [...document.querySelectorAll('.project-tabs [role=tab]')].map(t => t.dataset.tab)")


def selected():
    return js("return document.querySelector('.project-tabs [aria-selected=true]')?.dataset.tab || ''")


def focused():
    return js("return document.activeElement?.dataset?.tab || ''")


def press(key):
    d.switch_to.active_element.send_keys(key)
    time.sleep(0.4)


def close_model_setup():
    # Reloading a profile without a model opens Settings over the project controls.
    if invoke("chat_list_models")["models"]:
        return
    assert wait_for(lambda: js("return !!document.querySelector('.settings-body')"), 10), "model setup did not open"
    d.find_element(By.TAG_NAME, 'body').send_keys(Keys.ESCAPE)
    assert wait_for(lambda: js("return !document.querySelector('.modal-backdrop')"), 10), "model setup did not close"


def chat_rows():
    return js("return [...document.querySelectorAll('.project-chat-row .project-chat-title')].map(e => e.textContent)")


state = {}


@step("creating a project opens its page")
def _():
    js("document.querySelector(\".sidebar [data-nav='projects']\").click()")
    assert wait_for(lambda: js("return !!document.querySelector('.projects-page')"), 10), "the Projects page did not open"
    assert wait_for(lambda: js("return document.querySelectorAll('.projects-page .project-row').length === 2"), 5)
    assert js("""const sort = document.querySelector('.project-controls select');
                 const rows = () => [...document.querySelectorAll('.projects-page .project-row')];
                 const [work, trip] = rows();
                 trip.focus();
                 sort.value = 'name'; sort.dispatchEvent(new Event('change'));
                 const ordered = rows()[0] === trip && rows()[1] === work && document.activeElement === trip;
                 sort.value = 'recent'; sort.dispatchEvent(new Event('change'));
                 return ordered && rows()[0] === work && rows()[1] === trip && document.activeElement === trip;""")
    js("localStorage.setItem('cortex.showAdvanced','on')")
    click("New project", ".projects-page")
    assert wait_for(lambda: js("return !!document.querySelector('.modal input')"), 10), "no name prompt"
    box = d.find_element(By.CSS_SELECTOR, ".modal input")
    box.send_keys("Garden plans")
    box.send_keys(Keys.RETURN)
    assert wait_for(lambda: heading() == "Garden plans", 10), f"the page shows {heading()!r}"
    assert tabs() == ["overview", "tasks", "code", "agents", "notebook", "decisions", "files", "notes", "chats", "memories"], tabs()
    # A project opens at Overview (R4.11); "open at the Notebook" is an advanced setting.
    assert wait_for(lambda: selected() == "overview", 5), selected()
    assert js("return document.querySelector('.sidebar [aria-current=page]')?.dataset.nav") == "projects"
    project = next(p for p in invoke("chat_list_projects") if p["name"] == "Garden plans")
    state["id"] = project["id"]
    return f"page of {heading()!r}, tabs {tabs()}"


@step("switching projects by keyboard protects a draft and clears the previous overview")
def _():
    assert "Create task" in js("return document.querySelector('.project-work').innerText")
    click("Add instructions", ".project-instructions")
    d.find_element(By.CSS_SELECTOR, ".project-instructions textarea").send_keys("Draft for Garden")
    for action in ("Cancel", "Discard"):
        js("document.querySelector('.project-title .project-switcher').click()")
        box = d.find_element(By.CSS_SELECTOR, ".popover input[type=search]")
        box.send_keys("Lisbon", Keys.ARROW_DOWN, Keys.RETURN)
        assert wait_for(lambda: js("return !!document.querySelector('.modal')"), 5)
        click(action, ".modal")
        if action == "Cancel":
            assert js("return document.querySelector('.project-instructions textarea').value") == "Draft for Garden"
    assert wait_for(lambda: heading() == "Lisbon trip" and "Hotels in Alfama" in chat_rows(), 5)
    js("document.querySelector('.project-title .project-switcher').click()")
    d.find_element(By.CSS_SELECTOR, ".popover input[type=search]").send_keys("Garden", Keys.RETURN)
    assert wait_for(lambda: heading() == "Garden plans" and not chat_rows(), 5)
    assert selected() == "overview"


@step("Activity opens and closes by keyboard and a project can start an agent draft")
def _():
    summary = d.find_element(By.CSS_SELECTOR, '.project-activity > summary')
    assert len(summary.find_elements(By.CSS_SELECTOR, '.disclosure-marker')) == 1
    for expected in [True, False]:
        summary.send_keys(Keys.SPACE)
        assert wait_for(lambda: js("return document.querySelector('.project-activity').open") == expected, 5)
        if expected:
            assert wait_for(lambda: js("return !!document.querySelector('.project-activity .activity-days')"), 5)
            assert not js("return !!document.querySelector('.day-grid .day-details')")
    assert not js("return [...document.querySelectorAll('.project-title button')].some(b => b.textContent.trim() === 'Agents')")
    js("document.querySelector('.project-tabs [data-tab=agents]').click()")
    assert wait_for(lambda: selected() == 'agents' and js("return !!document.querySelector('.project-work .project-repository button')"), 5)
    click('Add agent', '.project-work')
    assert wait_for(lambda: js("return !!document.querySelector('.agent-editor .btn-primary')"), 5)
    click('New agent', '.agent-editor')
    assert wait_for(lambda: js("return !!document.querySelector('.agent-wizard textarea')"), 5), 'agent wizard did not load'
    text = d.find_element(By.CSS_SELECTOR, '.agent-wizard textarea')
    text.send_keys('Research the web')
    click('Advanced', '.agent-wizard')
    assert wait_for(lambda: js("return !!document.querySelector('.agent-advanced')"), 5)
    owner = js("""const select = document.querySelector('.modal-backdrop:not(.leaving) .agent-editor > label > select');
                  return select && [select.value, select.selectedOptions[0].textContent];""")
    assert owner == [state['id'], 'Garden plans'], owner
    assert wait_for(lambda: js("return document.querySelector('.agent-editor .wizard-more')?.innerText.includes('Web search')"), 5)
    instructions = d.find_element(By.CSS_SELECTOR, '.agent-editor textarea')
    instructions.clear()
    instructions.send_keys('Use official sources.')
    click('Back', '.agent-editor')
    assert text.get_attribute('value') == 'Research the web'
    click('Advanced', '.agent-wizard')
    assert wait_for(lambda: js("return document.querySelector('.modal-backdrop:not(.leaving) .agent-editor textarea')?.value") == 'Use official sources.', 5)
    click('Back', '.agent-editor')
    text.send_keys(Keys.ESCAPE)
    assert wait_for(lambda: js("return !document.querySelector('.agent-wizard')"), 5)
    return 'Draft retained; project selected'


@step("a project remembers its Code board and can unlink it")
def _():
    def choose(value):
        js("""const picker = [...document.querySelectorAll('.project-work select')].find(s=>arguments[0] ? !s.value : s.value==='garden');
              picker.value = arguments[0]; picker.dispatchEvent(new Event('change'));""", value)

    def saved():
        return next(p for p in invoke("chat_list_projects") if p["id"] == state["id"])

    original = saved()
    js("document.querySelector('[data-tab=code]').click()")
    assert wait_for(lambda: js("return !!document.querySelector('.project-repository option[value=garden]')"), 10)
    choose("garden")
    assert wait_for(lambda: js("return document.querySelectorAll('.project-work .project-repository > label > select').length===2"), 5)
    assert saved() == {**original, "repoIds": ["garden"]}
    click("Open board", ".project-work")
    assert wait_for(lambda: js("return document.querySelector('.repo-board-page h1')?.textContent.trim()") == "Garden", 10)
    js("document.querySelector(\".sidebar [data-nav='projects']\").click()")
    assert wait_for(lambda: js("return !!document.querySelector('.project-row')"), 5)
    js("[...document.querySelectorAll('.project-row')].find(e => e.textContent.includes('Garden plans')).click()")
    assert wait_for(lambda: selected() == "overview", 5)
    js("document.querySelector('[data-tab=code]').click()")
    assert wait_for(lambda: js("return [...document.querySelectorAll('.project-work select')].some(s=>s.value==='garden')"), 5)
    choose("")
    assert wait_for(lambda: js("return document.querySelectorAll('.project-work select').length===1"), 5)
    assert saved() == original


@step("the empty Notebook offers to write it or update it; Decisions says it is empty")
def _():
    texts = []
    js("document.querySelector(\".project-tabs [data-tab='notebook']\").click()")
    assert wait_for(lambda: selected() == "notebook", 5), selected()
    assert wait_for(lambda: "No notebook yet" in js("return document.querySelector('.project-panel').innerText"), 10)
    text = js("return document.querySelector('.project-panel').innerText")
    assert "Write it" in text and "Update now" in text and "soon" not in text.lower(), text
    assert "Create the project vault" in text, text
    assert "Project agents can read matching glossary entries and rule findings" in text, text
    texts.append(text.splitlines()[0])
    js("document.querySelector(\".project-tabs [data-tab='decisions']\").click()")
    assert wait_for(lambda: selected() == "decisions", 5), selected()
    assert wait_for(lambda: "No decisions yet" in js("return document.querySelector('.project-panel').innerText"), 10)
    text = js("return document.querySelector('.project-panel').innerText")
    assert "Mark as decision" in text and "soon" not in text.lower(), text
    assert js("return !!document.querySelector('.project-decisions .memory-add input')"), "no field to record one"
    assert "Rules" in js("return document.querySelector('.project-tabs [data-tab=decisions]').innerText")
    assert "Check rules" in text and "Decisions" in text, text
    assert "The glossary and rules use the project vault" in text, text
    assert "Choose project vault" not in text and "Detach" not in text, text
    click("Check rules", ".project-decisions")
    assert wait_for(lambda: "Could not check rules." in js("return document.querySelector('.project-panel').innerText"), 5)
    texts.append("No decisions yet")
    return " / ".join(texts)


@step("the task created from a decision links back to the same decision")
def _():
    box = d.find_element(By.CSS_SELECTOR, ".project-decisions .memory-add input")
    box.send_keys("Use raised beds", Keys.RETURN)
    assert wait_for(lambda: js("return !!document.querySelector('[data-decision-id]')"), 5)
    key = js("return document.querySelector('[data-decision-id]').dataset.decisionId")
    click("Create note", ".decision-row")
    assert wait_for(lambda: js("return !!document.querySelector('.dialog-small select')"), 5)
    assert "Vision note" in js("return document.querySelector('.dialog-small select').textContent")
    js("const s = document.querySelector('.dialog-small select'); s.value = 'rule'; s.dispatchEvent(new Event('change'))")
    assert "Use raised beds" in js("return document.querySelector('.dialog-small textarea').value")
    click("Cancel", ".dialog-small")
    assert wait_for(lambda: js("return !document.querySelector('.dialog-small select')"), 5)
    click("Create task", ".decision-row")
    assert wait_for(lambda: js("return !!document.querySelector('.ptask-row.open')"), 5)
    task = invoke("chat_tasks", {"projectId": state["id"]})["tasks"][-1]
    assert task["decisionId"] == key and task["status"] == "open"
    click("Decisions", ".ptask-row.open")
    assert wait_for(lambda: selected() == "decisions", 5)


@step("Notes offers to attach a folder in a project without one")
def _():
    js("document.querySelector(\".project-tabs [data-tab='notes']\").click()")
    assert wait_for(lambda: selected() == "notes" and js("return !!document.querySelector('.project-panel .project-work button')"), 5)
    assert "Choose folder" in js("return document.querySelector('.project-panel').innerText")


@step("tabs switch from the keyboard: arrows move the focus, Enter opens, the row wraps")
def _():
    js("document.querySelector(\".project-tabs [data-tab='chats']\").click()")
    assert wait_for(lambda: selected() == "chats", 5)
    js("document.querySelector(\".project-tabs [aria-selected=true]\").focus()")
    press(Keys.ARROW_RIGHT)
    assert focused() == "memories", focused()
    assert selected() == "chats", "moving the focus must not open the tab"
    press(Keys.RETURN)
    assert wait_for(lambda: selected() == "memories", 5), selected()
    assert focused() == "memories", f"the focus left the tab: {focused()!r}"
    assert js("return document.querySelector('.project-panel').getAttribute('aria-labelledby')") == "project-tab-memories"
    press(Keys.ARROW_RIGHT)
    assert focused() == "overview", f"→ on the last tab went to {focused()!r}"
    press(Keys.END)
    assert focused() == "memories"
    press(Keys.HOME)
    assert focused() == "overview"
    ring = js("return getComputedStyle(document.activeElement).boxShadow")
    assert ring and ring != "none", "no focus ring"
    return "→, Enter, wrap, Home, End; focus ring shown"


@step("Back and Forward walk the tabs")
def _():
    js("document.querySelector(\".project-tabs [data-tab='files']\").click()")
    assert wait_for(lambda: selected() == "files", 5)
    js("document.querySelector(\".sidebar button[title='Back']\").click()")
    assert wait_for(lambda: selected() == "memories", 5), f"Back opened {selected()!r}"
    js("document.querySelector(\".sidebar button[title='Forward']\").click()")
    assert wait_for(lambda: selected() == "files", 5), f"Forward opened {selected()!r}"
    return "files → Back → memories → Forward → files"


@step("a reference file's name has room beside its button")
def _():
    js("document.querySelector(\".project-tabs [data-tab='files']\").click()")
    assert wait_for(lambda: js("return !!document.querySelector('.project-references .doc-list')"), 10), "no reference list"
    # Drawn as project-files.ts draws a row: choosing a file needs the system's window.
    width = js("""const row = document.createElement('div');
                  row.className = 'doc-row compact';
                  row.innerHTML = '<svg width="15" height="15"></svg><span class="doc-name">Orcamento-da-cozinha.pdf</span><button class="btn">Use with</button>';
                  document.querySelector('.project-references .doc-list').append(row);
                  const width = row.querySelector('.doc-name').getBoundingClientRect().width;
                  row.remove();
                  return width""")
    assert width > 200, f"the name is {width}px wide"
    return f"name {width:.0f}px"


@step("editing the instructions saves them")
def _():
    text = "We are planning a vegetable garden.\nKeep answers short."
    click("Add instructions", ".project-instructions")
    assert wait_for(lambda: js("return !!document.querySelector('.project-instructions textarea')"), 5), "no editor"
    box = d.find_element(By.CSS_SELECTOR, ".project-instructions textarea")
    # Enter (without Ctrl) is a new line in the instructions; the driver drops a "\n" in the text.
    first, second = text.split("\n")
    box.send_keys(first, Keys.ENTER, second)
    # Switching tabs keeps an edit in progress.
    js("document.querySelector(\".project-tabs [data-tab='chats']\").click()")
    assert wait_for(lambda: selected() == "chats", 5)
    assert js("return document.querySelector('.project-instructions textarea')?.value") == text, "the draft was lost"
    click("Save", ".project-instructions")
    assert wait_for(lambda: js("return document.querySelector('.project-instructions-text')?.textContent") == text, 5), "the page does not show the saved text"
    saved = next(p for p in invoke("chat_list_projects") if p["id"] == state["id"])["instructions"]
    assert saved == text, saved
    # Escape cancels an edit.
    click("Edit", ".project-instructions")
    box = d.find_element(By.CSS_SELECTOR, ".project-instructions textarea")
    box.send_keys(" Not this.")
    box.send_keys(Keys.ESCAPE)
    assert wait_for(lambda: js("return document.querySelector('.project-instructions-text')?.textContent") == text, 5), "Escape did not cancel"
    return "saved, read back from the store; Escape cancels"


@step("a fact added on the Memories tab applies to this project only")
def _():
    js("document.querySelector(\".project-tabs [data-tab='memories']\").click()")
    assert wait_for(lambda: js("return !!document.querySelector('.project-memories .memory-add input')"), 10), "no add field"
    box = d.find_element(By.CSS_SELECTOR, ".project-memories .memory-add input")
    box.send_keys("We plant tomatoes in April")
    box.send_keys(Keys.RETURN)
    assert wait_for(lambda: "We plant tomatoes in April" in js("return document.querySelector('.project-memories').innerText"), 10), "the fact is not listed"
    fact = next(m for m in invoke("chat_get_memories")["items"] if m["text"] == "We plant tomatoes in April")
    assert fact.get("scope") == f"project:{state['id']}", fact
    count = js("return document.querySelector(\".project-tabs [data-tab='memories'] .tab-count\")?.textContent")
    assert count == "1", count
    # Not on another project's page.
    js("[...document.querySelectorAll('.sidebar .conv-link.project')].find(e => e.textContent.includes('Lisbon trip')).click()")
    assert wait_for(lambda: heading() == "Lisbon trip", 10), heading()
    js("document.querySelector(\".project-tabs [data-tab='memories']\").click()")
    time.sleep(1)
    assert "We plant tomatoes" not in js("return document.querySelector('.project-panel').innerText")
    # Leave the profile as it was.
    invoke("chat_delete_memory", {"id": fact["id"]})
    return f"scope {fact['scope']}"


@step("the Chats tab lists the project's chats and no other; a chat opens and Back returns")
def _():
    js("[...document.querySelectorAll('.sidebar .conv-link.project')].find(e => e.textContent.includes('Lisbon trip')).click()")
    assert wait_for(lambda: heading() == "Lisbon trip", 10)
    assert wait_for(lambda: selected() == "overview", 5), selected()
    js("document.querySelector(\".project-tabs [data-tab='chats']\").click()")
    assert wait_for(lambda: selected() == "chats", 5), selected()
    assert wait_for(lambda: chat_rows() == ["Hotels in Alfama", "Where to eat"], 10), chat_rows()
    assert js("return document.querySelector(\".project-tabs [data-tab='chats'] .tab-count\")?.textContent") == "2"
    js("document.querySelector(\".project-chat-row[data-chat-id='trip-food']\").click()")
    assert wait_for(lambda: not js("return !!document.querySelector('.project-page')"), 10), "the chat did not open"
    js("document.querySelector(\".sidebar button[title='Back']\").click()")
    assert wait_for(lambda: heading() == "Lisbon trip" and selected() == "chats", 10), "Back did not return to the page"
    return f"{chat_rows()}"


@step("New chat starts a chat in the project")
def _():
    click("New chat", ".project-title")
    assert wait_for(lambda: "Lisbon trip" in (js("return document.querySelector('.greeting')?.textContent") or ""), 10), "not a new chat in the project"
    return js("return document.querySelector('.greeting').textContent")


@step("the page in a narrow window")
def _():
    d.set_window_size(640, 800)
    js("[...document.querySelectorAll('.sidebar .conv-link.project')].find(e => e.textContent.includes('Lisbon trip'))?.click()")
    time.sleep(1)
    overflow = js("const p = document.querySelector('.project-page'); return p ? p.scrollWidth - p.clientWidth : -1")
    d.set_window_size(1280, 840)
    assert overflow == 0, f"the page scrolls sideways by {overflow}px"


@step("light and dark themes keep the overview and visible tab strip")
def _():
    for theme in ("dark", "light"):
        js("localStorage.setItem('theme', arguments[0]); location.reload()", theme)
        assert wait_for(lambda: js("return document.documentElement.dataset.theme") == theme and js("return !!document.querySelector('.sidebar [data-nav=projects]')"), 15)
        close_model_setup()
        js("document.querySelector('.sidebar [data-nav=projects]').click()")
        assert wait_for(lambda: js("return !!document.querySelector('.project-row')"), 5)
        js("[...document.querySelectorAll('.project-row')].find(e => e.textContent.includes('Lisbon trip')).click()")
        assert wait_for(lambda: selected() == "overview" and "Hotels in Alfama" in chat_rows(), 5)
        screenshot(d, OUT / f"projects-{theme}.png")


def library_scope():
    return js("return document.querySelector('.library-scope select')?.value ?? null")


def library_text():
    return js("return document.querySelector('.library-body')?.innerText || ''")


def library_tab(tab):
    js(f"document.querySelector(\".library-tabs [data-tab='{tab}']\").click()")
    assert wait_for(lambda: js(f"return document.querySelector(\".library-tabs [data-tab='{tab}']\")?.getAttribute('aria-selected')") == "true", 10), f"the {tab} tab did not open"


@step("View in Library opens the Library scoped to the project, with its counts")
def _():
    invoke("chat_add_memory", {"text": "We travel in May", "projectId": TRIP})
    invoke("chat_add_memory", {"text": "I live in Porto", "projectId": None})
    js("[...document.querySelectorAll('.sidebar .conv-link.project')].find(e => e.textContent.includes('Lisbon trip')).click()")
    assert wait_for(lambda: heading() == "Lisbon trip", 10), heading()
    js("document.querySelector(\".project-title button[title='View in Library']\").click()")
    assert wait_for(lambda: js("return !!document.querySelector('.library-page')"), 10), "the Library did not open"
    assert library_scope() == TRIP, library_scope()
    assert js("return document.querySelector('.library-scope-all').getAttribute('aria-pressed')") == "false"
    count = lambda: js("return document.querySelector(\".library-tabs [data-tab='memories'] .tab-count\")?.textContent")
    assert wait_for(lambda: count() == "1", 10), f"Memories counts {count()!r}"
    # A kind with no project scope says so on its card, with no count.
    card = js("return document.querySelector(\".library-card[data-section='pages']\").innerText")
    assert "not kept per project" in card, card
    return f"scope {library_scope()}, Memories {count()}"


@step("in the project scope Memories lists only the project's facts, and Pages says it has no project scope")
def _():
    library_tab("memories")
    assert wait_for(lambda: "We travel in May" in library_text(), 10), library_text()[:300]
    assert "I live in Porto" not in library_text(), "a fact of everywhere is listed in the project scope"
    library_tab("pages")
    assert wait_for(lambda: "not kept per project" in library_text(), 10), library_text()[:300]
    assert js("return [...document.querySelectorAll('.library-body button')].some(b => b.textContent.trim() === 'Show everything')")
    return "1 fact; Pages: not kept per project"


@step("Everything shows every fact again")
def _():
    js("document.querySelector('.library-scope-all').click()")
    assert wait_for(lambda: library_scope() == "", 10), library_scope()
    library_tab("memories")
    assert wait_for(lambda: "I live in Porto" in library_text() and "We travel in May" in library_text(), 10), library_text()[:300]
    return "both facts listed"


@step("Memories keeps manual controls and offers automatic learning only in opt-in builds")
def _():
    enabled = js("return (window.cortexFeatures || []).includes('self-improvement')")
    assert wait_for(lambda: "What the assistant made" in library_text(), 10), "missing artifacts"
    assert "Edit cases…" in library_text(), "missing manual evaluations"
    labels = ["Review my knowledge weekly", "Agents learn skills from their work", "Run my eval suites daily"]
    if enabled:
        assert wait_for(lambda: all(label in library_text() for label in labels), 10), "missing learning switches"
    for label in [*labels, "Unused ones are retired after a month"]:
        assert (label in library_text()) == enabled, label
    return f"self-improvement: {enabled}"


@step("the scope chosen is remembered after a reload")
def _():
    js("const s = document.querySelector('.library-scope select'); s.value = arguments[0]; s.dispatchEvent(new Event('change'));", TRIP)
    assert wait_for(lambda: library_scope() == TRIP, 10), library_scope()
    d.refresh()
    # The shell mounts before the navigation entries are ready.
    assert wait_for(lambda: js("return !!document.querySelector('.sidebar [data-nav=library]')"), 30), "Library navigation did not reload"
    close_model_setup()
    js("document.querySelector(\".sidebar [data-nav='library']\").click()")
    assert wait_for(lambda: js("return !!document.querySelector('.library-page')"), 10), "the Library did not open"
    assert wait_for(lambda: library_scope() == TRIP, 10), f"the Library opened at {library_scope()!r}"
    # Leave the profile as it was.
    js("document.querySelector('.library-scope-all').click()")
    for m in invoke("chat_get_memories")["items"]:
        if m["text"] in ("We travel in May", "I live in Porto"):
            invoke("chat_delete_memory", {"id": m["id"]})
    return f"reopened at {TRIP}"


def chats_page():
    # A profile without a configured model can reopen Settings after the reload.
    if js("return !!document.querySelector('.settings')"):
        d.find_element(By.TAG_NAME, 'body').send_keys(Keys.ESCAPE)
        assert wait_for(lambda: not js("return !!document.querySelector('.settings')"), 5)
    js("document.querySelector('.sidebar [data-nav=chat]').click()")
    # Let the previous Chats entry save its filters before opening a fresh one.
    assert wait_for(lambda: js("return !document.querySelector('.chats-page')"), 10)
    button = ".sidebar button[title='All chats, by status']"
    assert wait_for(lambda: js('return !!document.querySelector(arguments[0])', button), 10)
    js('document.querySelector(arguments[0]).click()', button)
    assert wait_for(lambda: js("return !!document.querySelector('.chats-page [data-chat-id=loose]')"), 10)


def press_selector(selector):
    assert wait_for(lambda: js('return !!document.querySelector(arguments[0])', selector), 5), selector
    js('document.querySelector(arguments[0]).click()', selector)


@step('Enter creates a project from a chat and cancelling sharing leaves the chat alone')
def _():
    chats_page()
    press_selector('.chats-page [data-chat-id=loose] [title=More]')
    click('Add to project…', '.popover:not(.leaving)')
    search = d.find_element(By.CSS_SELECTOR, '.modal-backdrop:not(.leaving) input')
    search.send_keys('Greenhouse')
    assert js("return document.querySelector('.modal-backdrop:not(.leaving) .menu-item').textContent") == 'Create “Greenhouse”'
    search.send_keys(Keys.RETURN)
    assert wait_for(lambda: js("return !!document.querySelector('.modal-backdrop:not(.leaving) .btn-primary')"), 5)
    click('Cancel', '.modal-backdrop:not(.leaving)')
    assert len([p for p in invoke('chat_list_projects') if p['name'] == 'Greenhouse']) == 1
    assert not next(c for c in invoke('chat_list_conversations') if c['id'] == 'loose')['projectId']
    return 'Project created once'


@step('assign a chat and retrieve its original ID from Chat, the project and filtered Chats')
def _():
    # Both navigations can arrive in one frame. A fresh Chats visit must own its filters.
    js("""document.querySelector('.sidebar [data-nav=chat]').click();
          document.querySelector('.sidebar button[title="All chats, by status"]').click();""")
    d.execute_async_script('const done = arguments[0]; requestAnimationFrame(() => done(true))')
    assert wait_for(lambda: js("return !!document.querySelector('.chats-page [data-chat-id=loose]')"), 10)
    more = '.chats-page [data-chat-id=loose] [title=More]'
    blocked = pathlib.Path(os.environ['XDG_CONFIG_HOME']) / 'io.github.morgadoo.cortex-desktop' / 'chat' / 'conversations' / 'loose.json.tmp'
    for failure in [True, False]:
        if failure:
            blocked.mkdir()
        press_selector(more)
        click('Add to project…', '.popover:not(.leaving)')
        if failure:
            # Rebuild the rows while the dialog is open, as a late group load would.
            js("document.querySelector('.chats-page .search-wrap input').dispatchEvent(new Event('input'))")
        # The picker shows the sharing policy below the name and applies the choice immediately.
        assert js("""const option = [...document.querySelectorAll('.modal-backdrop:not(.leaving) .menu-item')]
            .find(b => b.querySelector('.conv-title')?.textContent === 'Work');
            if (!option?.querySelector('.muted')?.textContent) return false;
            option.click(); return true;"""), 'missing Work option or sharing policy'
        assert not js("return !!document.querySelector('.modal-backdrop:not(.leaving)')")
        if failure:
            try:
                assert wait_for(lambda: js("return document.querySelector('.toast-error')?.textContent.includes('Could not save the project change')"), 5)
                assert js('return document.activeElement === document.querySelector(arguments[0])', more), 'project picker lost its More button'
                js("document.querySelector('.chats-page .search-wrap input').dispatchEvent(new Event('input'))")
                assert js('return document.activeElement === document.querySelector(arguments[0])', more), 'refresh moved focus off More'
                assert not js("return !!document.querySelector('.chats-page [data-chat-id=loose] .chat-project')")
            finally:
                blocked.rmdir()
    assert wait_for(lambda: js("return document.querySelector('.sidebar [data-chat-id=loose] .chat-project')?.textContent === 'Work'"), 10)
    assert js("return [...document.querySelectorAll('.toast button')].some(b => b.textContent.trim() === 'Undo')"), 'missing Undo after assignment'
    owners = [c['projectId'] for c in invoke('chat_list_conversations') if c['id'] == 'loose']
    assert owners == [WORK], f'persisted assignment: {owners!r}'
    press_selector('.chats-page .toolbar .chat-scope button')
    click('Work', '.modal-backdrop:not(.leaving)')
    press_selector('.chats-page [data-chat-id=loose] .chat-project')
    assert wait_for(lambda: heading() == 'Work', 10)
    press_selector('.project-tabs [data-tab=chats]')
    press_selector('.project-chat-row[data-chat-id=loose]')
    assert wait_for(lambda: js("return document.querySelector('.crumb-title')?.textContent.includes('A chat in no project')"), 10)
    press_selector('.sidebar button[title=Back]')
    assert wait_for(lambda: selected() == 'chats' and heading() == 'Work', 5)
    press_selector('.sidebar button[title=Back]')
    assert wait_for(lambda: selected() != 'chats', 5)
    press_selector('.sidebar button[title=Back]')
    assert wait_for(lambda: js("return !!document.querySelector('.chats-page')"), 5)
    scope = js("return document.querySelector('.chats-page .toolbar .chat-scope button')?.textContent")
    assert scope == 'Work', f'Back restored the wrong project filter: {scope!r}'
    assert js("return document.querySelectorAll('.chats-page [data-chat-id]').length") == 2, 'expected exactly two Work chats'
    press_selector('.chats-page [data-chat-id=loose] .run-title')
    assert wait_for(lambda: js("return !!document.querySelector('.crumb-title')"), 5)
    press_selector('.sidebar button[title=Back]')
    assert wait_for(lambda: js("return document.activeElement?.closest('[data-chat-id]')?.dataset.chatId === 'loose'"), 5)


@step('groups in both layouts and themes: cancel a drag, drop, then move by keyboard and recover focus')
def _():
    chats_page()
    click('Groups', '.chat-groups')
    click('Create group', '.chat-groups')
    d.find_element(By.CSS_SELECTOR, '.modal-backdrop:not(.leaving) input[placeholder="Group name"]').send_keys('Reading')
    click('Create', '.modal-backdrop:not(.leaving)')
    handle = '.chats-page [data-chat-id=loose] .group-handle'
    assert wait_for(lambda: js('return !!document.querySelector(arguments[0])', handle), 5)
    for theme in ['light', 'dark']:
        # Reload so the app applies the full palette and reads membership from disk.
        js("localStorage.setItem('theme', arguments[0])", theme)
        d.refresh()
        assert wait_for(lambda: js("return !!document.querySelector('.sidebar [data-nav=chat]') && document.documentElement.dataset.theme === arguments[0]", theme), 15)
        close_model_setup()
        chats_page()
        assert wait_for(lambda: js('return !!document.querySelector(arguments[0])', handle), 5)
        for layout in ['List', 'Cards']:
            press_selector(f'.chats-page .view-switch [title={layout}]')
            assert js('return document.querySelector(arguments[0]).getBoundingClientRect().width > 0', handle)
            screenshot(d, OUT / f'groups-{theme}-{layout}.png')
    # Make the atomic writer's temporary path unwritable without changing permissions.
    chat_dir = pathlib.Path(os.environ['XDG_CONFIG_HOME']) / 'io.github.morgadoo.cortex-desktop' / 'chat'
    blocked = chat_dir / 'groups.json.tmp'
    for outcome in ['cancel', 'failure', 'success']:
        if outcome == 'failure':
            blocked.mkdir()
        js('''const handle = document.querySelector(arguments[0]), target = document.querySelector('.chat-groups .group-label').closest('button');
              const dataTransfer = new DataTransfer();
              const fire = (el, type) => el.dispatchEvent(new DragEvent(type, {bubbles:true, cancelable:true, dataTransfer}));
              fire(handle, 'dragstart'); fire(target, 'dragover');
              if (arguments[1]) handle.dispatchEvent(new KeyboardEvent('keydown', {key:'Escape'}));
              fire(target, 'drop'); fire(handle, 'dragend');''', handle, outcome == 'cancel')
        if outcome == 'failure':
            try:
                assert wait_for(lambda: js("return document.querySelector('.toast-error[role=status]')?.textContent.includes('Could not save chat groups')"), 5)
                assert not js("return !!document.querySelector('.chats-page [data-chat-id=loose] .group-label')")
            finally:
                blocked.rmdir()
        if outcome != 'success':
            assert 'loose' not in invoke('chat_groups', {'edit': None})['membership']
    assert wait_for(lambda: js("return document.querySelector('.toast[role=status]')?.textContent.includes('Reading')"), 5)
    press_selector('.chat-groups .group-label')
    press_selector('.chats-page .view-switch [title=List]')
    d.find_element(By.CSS_SELECTOR, '.chats-page [data-chat-id=loose] [title=More]').send_keys(Keys.ENTER)
    click('Move to group…', '.popover:not(.leaving)')
    d.switch_to.active_element.send_keys(Keys.ARROW_DOWN, Keys.ENTER)
    assert wait_for(lambda: js("return document.activeElement === document.querySelector('.chats-page .search-wrap input')"), 5)
    assert 'loose' not in invoke('chat_groups', {'edit': None})['membership']
    assert js("return document.querySelector('.toast[role=status]')?.textContent.includes('Ungrouped')")
    click('Undo', '.toast')
    assert wait_for(lambda: js('return !!document.querySelector(arguments[0])', handle), 5)


d.quit()
sys.exit(1 if any(r[1] == "FAIL" for r in results) else 0)
