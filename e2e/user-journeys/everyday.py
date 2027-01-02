"""A day with Cortex once a service is set up (versão pessoal 1, outcomes 4 to 8): Privado on keeps
a message on this computer, sends nothing and keeps the draft; a task added to a project shows in
Hoje; a routine whose run fails says it failed; a document written in a chat opens from the
Biblioteca.

    python3 everyday.py OUT

The service is the test model (mock_model.py), set up as OpenAI by run.sh. The routine fails
because its instructions carry `[mock:fail]`, which the test model refuses; the document comes
from the test model's `canvas` call, asked for by `[mock:document]`. Each step prints `pass` or
`FAIL`, with a screenshot after it in OUT."""
import os
import pathlib
import re
import shutil
import sys
import tempfile
import time

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_css, click_text, connect, in_view_from_the_top, invoke, model_calls, pick, reply, screenshot, text_of, until
from mock_model import AGENT_REPLY, CODE_REPLY, FIGURES_RIGHT, FIGURES_WRONG, PAGE, PAGE_REPLY, PAGE_TITLE
from x11 import press_close, windows

PROJECT = "Lisbon trip"
TASK = "Book the flights"
ROUTINE = "Morning summary"
DRAFT = "Plan my week, please"

j = Journey("everyday", sys.argv[1])
d = connect()
j.d = d
js = d.execute_script


def nav(entry):
    js("document.querySelector(arguments[0]).click()", f".sidebar [data-nav='{entry}']")


def composer():
    return d.find_element(By.CSS_SELECTOR, "textarea.composer-input")


def new_chat():
    nav("new")
    until(lambda: js("return !!document.querySelector('textarea.composer-input')"), "the message box")


def send(text):
    box = composer()
    box.click()
    box.send_keys(text)
    box.send_keys(Keys.RETURN)


def turn_on_private():
    """Follow the model menu's link to Privado in Privacy."""
    js("document.querySelector('.composer .model-btn').click()")
    until(lambda: js("return !!document.querySelector('.profile-private')"), "Privado's link in the model menu")
    js("document.querySelector('.profile-private').click()")
    until(lambda: js("return !!document.querySelector('.privacy-private input')"), "Privado's switch in Privacy")
    js("document.querySelector('.privacy-private input').click()")
    until(lambda: invoke(d, "chat_model_profiles")["settings"]["private"], "Privado on")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: not js("return !!document.querySelector('.profile-private, .privacy-private')"), "the menu and Settings to close", 10)


@j.step("attachment receipts stay local and a late read stays in its own draft")
def _():
    new_chat()
    first = len(model_calls())
    send('Start a synthetic chat')
    reply(d, 'Hello from the test model')
    # What the chat itself asks after an answer, its title and the next questions, comes before the count.
    asked = lambda what: any(c["user"].startswith(what) for c in model_calls()[first:])
    until(lambda: asked("Write a title") and asked("Suggest three"), "the title and the next questions")
    before = len(model_calls())
    js('''
        const api = window.__TAURI_INTERNALS__, invoke = api.invoke;
        window.speechCalls = 0;
        api.invoke = function(command, ...args) {
            if (command === 'chat_transcribe' || command === 'chat_read_video') {
                window.speechCalls++;
                return Promise.reject('Unexpected transcription');
            }
            return invoke.call(api, command, ...args);
        };
        window.restoreInvoke = () => { api.invoke = invoke; };
        const drop = file => {
            const event = new Event('drop', {bubbles:true, cancelable:true});
            Object.defineProperty(event, 'dataTransfer', {value:{types:['Files'], files:[file]}});
            document.querySelector('.composer').dispatchEvent(event);
        };
        drop(new File(['synthetic'], 'sample.wav', {type:'audio/wav'}));
        const slow = new File(['synthetic'], 'late.txt');
        slow.text = () => new Promise(resolve => { window.finishRead = resolve; });
        drop(slow);
    ''')
    try:
        until(lambda: 'Transcript on send' in text_of(d, '.attachment-details'), 'the audio receipt')
        assert text_of(d, '.attachment-recipient')
        js("document.querySelector('.composer .chip-x').click()")
        new_chat()
        until(lambda: not js("return !!document.querySelector('.turn-user')"), 'the new chat')
        js("window.finishRead('synthetic')")
        assert not js("return !!document.querySelector('.attachment-details')")
        assert js('return window.speechCalls') == 0
        assert not model_calls()[before:]
    finally:
        js('window.restoreInvoke()')
    return 'removed audio, no transcription, no attachment in the new chat'


@j.step("a local action preview waits for acceptance and leaves Enter in the composer alone")
def _():
    new_chat()
    box = composer()
    before = len(model_calls())
    box.send_keys("remind me tomorrow at 9 to read")
    preview = ".composer .action-card:not([hidden])"
    until(lambda: "09:00" in text_of(d, preview), "the parsed reminder")
    assert not js("return !!document.querySelector('.modal-backdrop:not(.leaving)')")
    box.send_keys(Keys.ESCAPE)
    assert not js("return !!document.querySelector(arguments[0])", preview)
    box.send_keys(" again")
    until(lambda: "09:00" in text_of(d, preview), "the revised reminder")
    box.send_keys(Keys.TAB)
    assert js("return document.activeElement.matches(arguments[0])", preview)
    d.switch_to.active_element.send_keys(Keys.RETURN)
    until(lambda: js("return document.querySelector('.modal input[type=time]')?.value === '09:00'"), "the prefilled routine")
    d.switch_to.active_element.send_keys(Keys.ESCAPE)
    assert not model_calls()[before:], "draft processing called the model"
    box.send_keys(" please")
    until(lambda: "09:00" in text_of(d, preview), "the ignored reminder")
    box.send_keys(Keys.RETURN)
    reply(d, "Hello from the test model")
    assert "read again please" in text_of(d, ".turn-user")
    return "dismissed, reviewed, then sent as chat"


@j.step("what is typed right after New Chat, before the page is drawn, stays in the new chat")
def _():
    js("document.querySelector('.sidebar .conv-link').click()")
    until(lambda: d.find_elements(By.CSS_SELECTOR, ".turn-user"), "the earlier chat")
    # Click and type in one go: nothing is drawn in between, as on a busy computer.
    js("""document.querySelector('.sidebar [data-nav=new]').click();
          const box = document.querySelector('textarea.composer-input');
          box.setRangeText('bo', box.value.length, box.value.length, 'end');
          box.dispatchEvent(new InputEvent('input', { bubbles: true }));""")
    until(lambda: not d.find_elements(By.CSS_SELECTOR, ".turn-user"), "the new chat")
    composer().send_keys("ok a table")
    assert composer().get_attribute("value") == "book a table", composer().get_attribute("value")
    js("document.querySelector('.sidebar .conv-link').click()")
    until(lambda: d.find_elements(By.CSS_SELECTOR, ".turn-user"), "the earlier chat again")
    assert composer().get_attribute("value") == "", "the earlier chat got what was typed"
    return "kept every letter"


@j.step("a calendar without connections offers local export and setup without losing edits")
def _():
    new_chat()
    box = composer()
    draft = "book a meeting tomorrow at 9"
    before = len(model_calls())
    box.send_keys(draft)
    preview = ".composer .action-card:not([hidden])"
    until(lambda: "Calendar event" in text_of(d, preview), "the offline calendar card")
    d.find_element(By.CSS_SELECTOR, preview).click()
    dialog = ".modal-backdrop:not(.leaving) .modal"
    until(lambda: "Save calendar file" in text_of(d, dialog), "local export")
    title = d.find_element(By.CSS_SELECTOR, dialog + " input")
    title.send_keys(" edited")
    edited = title.get_attribute("value")
    click_text(d, "Connect a calendar", dialog)
    until(lambda: d.find_elements(By.CSS_SELECTOR, ".calendar-add"), "calendar setup")
    d.switch_to.active_element.send_keys(Keys.ESCAPE)
    until(lambda: len(d.find_elements(By.CSS_SELECTOR, dialog)) == 1, "event editor")
    assert title.get_attribute("value") == edited
    d.switch_to.active_element.send_keys(Keys.ESCAPE)
    assert box.get_attribute("value") == draft
    assert not model_calls()[before:]
    box.clear()
    return "kept the event and composer drafts"


@j.step("Privado on: a message is not sent, turning it off sends nothing, the message waits")
def _():
    new_chat()
    turn_on_private()
    # The composer says no model here answers, before anything is sent.
    until(lambda: js("return !!document.querySelector('.composer .model-btn.no-local')"), "the composer to say no model here answers", 10)
    before = len(model_calls())
    send(DRAFT)
    card = until(lambda: text_of(d, ".private-card"), "the card saying it was not sent", 30)
    assert "Not sent" in card, card
    # The card can show a moment before the chat is drawn again with the message.
    until(lambda: DRAFT in text_of(d, ".turn-user"), "the message to be kept in the chat", 10)
    assert not model_calls()[before:], "Privado sent a request to the service"
    click_text(d, "Turn off Private", ".private-card")
    until(lambda: "Private is off" in text_of(d, ".private-card"), "the card to say Privado is off")
    until(lambda: not invoke(d, "chat_model_profiles")["settings"]["private"], "Privado off")
    waiting = text_of(d, ".private-card")
    assert "has not left this computer" in waiting, waiting
    assert "Private is on" not in waiting and "Turn off Private" not in waiting, waiting
    assert not model_calls()[before:], "turning Privado off sent the message"
    # Sending is the person's own press, and the message that waited is the one sent.
    sent_to = js("""const b = [...document.querySelectorAll('.private-card button')].find((b) => b.textContent.trim().startsWith('Send'));
                    if (!b) return null; b.click(); return b.textContent.trim();""")
    assert sent_to == "Send to 127.0.0.1", sent_to  # a compatible server goes by its address
    reply(d, "Hello from the test model")
    asked = [r["user"] for r in model_calls()[before:]]
    assert any(DRAFT in u for u in asked), f"the waiting message was not the one sent: {asked}"
    return f"Not sent; off: {next(x for x in waiting.splitlines() if 'not left' in x)}; sent on {sent_to!r}"


@j.step("the activity log says that the message went to a server on this computer, without its address")
def _():
    js("localStorage.setItem('cortex.showAdvanced', 'off')")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: d.find_elements(By.CSS_SELECTOR, ".settings-nav"), "Settings", 10)
    click_text(d, "Privacy & permissions", ".settings-nav")
    until(lambda: "Activity log" in text_of(d, ".settings-content"), "the section", 10)
    click_text(d, "Activity log", ".settings-content")
    said = until(lambda: text_of(d, ".activity-line .activity-main"), "the log's lines", 10)
    assert "Sent to a server on this computer: your message" in said, said
    assert "127.0.0.1" not in text_of(d, ".activity-list"), text_of(d, ".activity-list")
    j.shot("activity-log")
    for _ in range(2):
        d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
        time.sleep(0.4)
    until(lambda: not d.find_elements(By.CSS_SELECTOR, ".settings-nav"), "Settings to close", 10)
    return said.splitlines()[1]


@j.step("a task added to a project shows in Hoje")
def _():
    nav("projects")
    until(lambda: js("return !!document.querySelector('.projects-page')"), "the Projects page")
    click_text(d, "New project", ".projects-page")
    box = until(lambda: d.find_element(By.CSS_SELECTOR, ".modal input"), "the name prompt", 10)
    box.send_keys(PROJECT)
    box.send_keys(Keys.RETURN)
    until(lambda: text_of(d, ".project-page h1") == PROJECT, "the project's page")
    until(lambda: js("return document.querySelector('.project-tabs [aria-selected=true]')?.dataset.tab") == "overview", "the Overview tab")
    click_text(d, "Create task", ".project-work")
    until(lambda: js("return document.querySelector('.project-tabs [aria-selected=true]')?.dataset.tab") == "tasks", "the Tasks tab")
    add = until(lambda: d.find_element(By.CSS_SELECTOR, ".ptask-add-input"), "the task field", 10)
    add.send_keys(TASK)
    add.send_keys(Keys.RETURN)
    until(lambda: TASK in text_of(d, ".ptask-list-panel"), "the task in the list", 10)
    nav("chat")
    row = until(lambda: text_of(d, ".today-section[data-section='today']"), "Hoje's Today section", 20)
    until(lambda: TASK in text_of(d, ".today-section[data-section='today']"), f"{TASK!r} in Hoje", 20)
    projects = text_of(d, ".today-section[data-section='projects']")
    assert PROJECT in projects, f"the project is not among the active ones: {projects!r}"
    return row.replace("\n", " · ")[:120]


@j.step("open today's task by keyboard and return to the selected date")
def _():
    cell = until(lambda: d.find_element(By.CSS_SELECTOR, '.day-cell[aria-current=date]'), 'today in activity')
    selected = cell.get_attribute('data-day')
    assert js('return document.activeElement === arguments[0]', composer())
    before = len(model_calls())
    cell.send_keys(Keys.ENTER)
    until(lambda: js('return document.activeElement.matches(".day-cell[aria-pressed=true]")'), 'selected date')
    result = until(lambda: d.find_element(By.CSS_SELECTOR, '.day-result[data-kind=task]'), 'dated task')
    # WebKitDriver can omit the two ellipsized labels from WebElement.text.
    for selector, expected in [('strong', TASK), ('.badge', PROJECT)]:
        label = result.find_element(By.CSS_SELECTOR, selector)
        assert label.is_displayed(), expected
        assert js('return arguments[0].checkVisibility({opacityProperty:true, visibilityProperty:true}) && arguments[0].clientWidth > 0', label)
        assert js('return arguments[0].innerText', label) == expected, expected
    result.send_keys(Keys.ENTER)
    until(lambda: TASK in text_of(d, '.ptask-list-panel'), 'the original task')
    js('document.querySelector(".sidebar [title=Back]").click()')
    until(lambda: js('return document.activeElement.dataset.day') == selected, 'focus back on the same day')
    assert len(model_calls()) == before
    return selected


@j.step("activity fits in both themes at 150% and normal zoom")
def _():
    widths = []
    for theme, zoom in [('Dark', '1.5'), ('Light', '1')]:
        d.find_element(By.TAG_NAME, 'body').send_keys(Keys.CONTROL, ',')
        until(lambda: 'Appearance' in text_of(d, '.settings-nav'), 'Appearance', 10)
        click_text(d, 'Appearance', '.settings-nav')
        click_text(d, theme, '.settings-body')
        js('''const select = document.querySelector('.settings-body option[value="1.5"]').parentElement;
              select.value = arguments[0]; select.dispatchEvent(new Event('change'));''', zoom)
        d.find_element(By.TAG_NAME, 'body').send_keys(Keys.ESCAPE)
        until(lambda: not js('return !!document.querySelector(".settings")'), 'settings closed', 10)
        assert js('return document.documentElement.dataset.theme') == theme.lower()
        widths.append(js('return window.innerWidth'))
        assert js('''const el = document.querySelector('.activity-days');
                     const grid = el.querySelector('.day-grid');
                     const details = el.querySelector('.day-details');
                     return grid.querySelectorAll('.day-weekday').length === 7
                         && getComputedStyle(grid).gridTemplateColumns.split(' ').length === 7
                         && details.parentElement === grid.parentElement
                         && details.getBoundingClientRect().top >= grid.getBoundingClientRect().bottom
                         && details.clientWidth >= grid.clientWidth - 1
                         && el.scrollWidth <= el.clientWidth + 1 && el.querySelectorAll('.day-cell[tabindex="0"]').length === 1
                         && el.querySelector('.day-cell').offsetHeight >= 32;'''), theme
    assert widths[0] < widths[1], widths
    return str(widths)


@j.step("a routine whose run fails says it failed")
def _():
    nav("agents")
    until(lambda: js("return [...document.querySelectorAll('.sidebar .nav-link, .sidebar button')].some((b) => b.textContent.trim() === 'Routines')"), "Routines in the sidebar", 10)
    js("[...document.querySelectorAll('.sidebar .nav-link, .sidebar button')].find((b) => b.textContent.trim() === 'Routines').click()")
    until(lambda: text_of(d, ".page-header h1") == "Routines", "the Routines page")
    click_text(d, "New routine", ".page-header")
    title = until(lambda: d.find_element(By.CSS_SELECTOR, ".task-editor input.input"), "the routine editor", 10)
    assert "webhook" not in text_of(d, ".task-editor").lower()
    assert not d.find_elements(By.CSS_SELECTOR, ".task-editor input[type=url]"), "technical destination in simple mode"
    title.send_keys(ROUTINE)
    d.find_element(By.CSS_SELECTOR, ".task-editor textarea").send_keys("Summarise what is planned for today. [mock:fail]")
    click_text(d, "Create", ".task-editor .dialog-actions")
    until(lambda: not js("return !!document.querySelector('.task-editor')"), "the editor to close", 10)
    until(lambda: ROUTINE in text_of(d, ".task-list"), "the routine in the list", 10)
    js("""const row = [...document.querySelectorAll('.task-row')].find((r) => r.textContent.includes(arguments[0]));
          [...row.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Run now').click();""", ROUTINE)
    until(lambda: "Last run failed" in text_of(d, ".task-list"), "the routine to say its run failed", 90)
    task = next(t for t in invoke(d, "chat_list_tasks") if t["title"] == ROUTINE)
    assert task["lastStatus"] == "failed", task["lastStatus"]
    # Its chat says why.
    js("""const row = [...document.querySelectorAll('.task-row')].find((r) => r.textContent.includes(arguments[0]));
          [...row.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Last run failed').click();""", ROUTINE)
    why = until(lambda: text_of(d, ".error-card"), "the failed run's chat to say why", 20)
    return why.replace("\n", " · ")[:160]


def reload_in(language):
    js("localStorage.setItem('cortex.uiLanguage', arguments[0]); window.before = true; location.reload()", language)
    until(lambda: js("return !window.before && !!document.querySelector(\".sidebar [data-nav='new']\")"), f"the app in {language}", 20)


def choose_theme(theme):
    """Through Settings in Portuguese, as a person would: a live card stays, the palette changes."""
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: "Aparência" in text_of(d, ".settings-nav"), "Appearance", 10)
    click_text(d, "Aparência", ".settings-nav")
    click_text(d, {"light": "Claro", "dark": "Escuro"}[theme], ".settings-body")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: not js("return !!document.querySelector('.settings')"), "Settings closed", 10)
    until(lambda: js("return document.documentElement.dataset.theme") == theme, f"the {theme} theme", 10)
    time.sleep(1)


@j.step("an empty account is said as one, in the person's language, with the service's words under Details")
def _():
    stored = js("return localStorage.getItem('theme')")
    reload_in("pt")
    try:
        new_chat()
        send("Plan the budget [mock:no-balance]")
        card = ".turn-assistant .error-card"
        outside = "A conta no fornecedor não tem saldo."
        until(lambda: outside in text_of(d, card), "the card to say the account has no credit", 30)
        said = text_of(d, card)
        assert "Insufficient" not in said and "The provider" not in said, said
        assert js("return document.querySelector('.error-details > div').textContent") == "HTTP 403: Insufficient account balance"
        for theme in ("light", "dark"):
            choose_theme(theme)
            screenshot(d, j.out / f"no-balance-pt-{theme}.png")
        js("document.querySelector('.error-details').open = true")
        assert "Insufficient account balance" in text_of(d, card)
    finally:
        js("arguments[0] === null ? localStorage.removeItem('theme') : localStorage.setItem('theme', arguments[0])", stored)
        reload_in("en")
    return said.replace("\n", " · ")[:160]


@j.step("when the chosen model has no credit, another one answers the same message")
def _():
    def set_models(models):
        invoke(d, "chat_save_provider", {"provider": {"vendor": "openai", "enabled": True, "baseUrl": os.environ["CORTEX_MOCK_URL"] + "/v1", "customModels": models}})

    card = ".turn-assistant .error-card"
    other = ".model-menu button[title='test-model-2']"

    def open_picker():
        js("[...document.querySelectorAll(arguments[0] + ' button')].find((b) => b.textContent.includes('Usar outro modelo')).click()", card)
        # The heading is drawn in capitals, so read what it says, not how it looks.
        until(lambda: "Responder com outro modelo" in (js("return document.querySelector('.model-menu .menu-heading')?.textContent") or ""), "the picker", 10)
        if not js("return !!document.querySelector(\".model-menu button[title='test-model-2']\")"):
            click_text(d, "Mais modelos", ".model-menu")
        until(lambda: text_of(d, other), "the second model", 10)

    default = invoke(d, "chat_list_models")["defaultModel"]
    stored = js("return localStorage.getItem('theme')")
    set_models(["test-model", "test-model-2"])
    reload_in("pt")
    try:
        new_chat()
        send("Plan the trip [mock:spent test-model]")
        until(lambda: "Usar outro modelo" in text_of(d, card), "the card to offer another model", 30)
        before = len(model_calls())
        for theme in ("light", "dark"):
            choose_theme(theme)
            until(lambda: "Usar outro modelo" in text_of(d, card), "the card", 10)
            screenshot(d, j.out / f"another-model-card-pt-{theme}.png")
            open_picker()
            failed = js("const b = document.querySelector(\".model-menu button[title='test-model']\"); return [b.disabled, b.textContent]")
            assert failed[0] and "Acabou de falhar" in failed[1], failed
            time.sleep(0.5)
            screenshot(d, j.out / f"another-model-pt-{theme}.png")
            if theme == "light":
                d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
                until(lambda: not js("return !!document.querySelector('.model-menu')"), "the picker closed", 10)
        assert len(model_calls()) == before, "something was sent before the person chose"
        click_css(d, other)
        until(lambda: not js("return !!document.querySelector(arguments[0])", card), "the failed card to go", 30)
        reply(d, "Hello from the test model")
        asked = [c for c in model_calls()[before:] if "[mock:spent" in c["user"] and c["stream"]]
        assert asked and asked[0]["model"] == "test-model-2", asked
        assert js("return document.querySelectorAll('.turn-user').length") == 1, "the message was sent twice"
        assert invoke(d, "chat_list_models")["defaultModel"] == default, "the default model changed"
    finally:
        js("arguments[0] === null ? localStorage.removeItem('theme') : localStorage.setItem('theme', arguments[0])", stored)
        set_models(["test-model"])
        reload_in("en")
    return f"answered by test-model-2; the default stays {default}"


@j.step("a document written in a chat opens from the Biblioteca")
def _():
    new_chat()
    send("Write a packing list for the trip [mock:document]")
    reply(d, "I wrote the packing list")
    in_view_from_the_top(d, ".turn-assistant .canvas-card")
    export = js("return [...document.querySelectorAll('.turn-assistant .canvas-card button')].find((b) => b.textContent.trim() === 'Export')")
    export.send_keys(Keys.RETURN)
    entry = lambda: js("return document.activeElement.classList.contains('menu-item') && document.activeElement.textContent")
    assert until(entry, "the keyboard in the Export menu", 10)
    d.switch_to.active_element.send_keys(Keys.ESCAPE)
    until(lambda: js("return document.activeElement.textContent.trim() === 'Export'"), "the keyboard back on Export", 10)
    nav("library")
    until(lambda: js("return !!document.querySelector(\".library-tabs [data-tab='artifacts']\")"), "the Biblioteca", 20)
    js("document.querySelector(\".library-tabs [data-tab='notes']\").click()")
    until(lambda: js("return document.querySelectorAll('.notes-page .empty-actions button').length === 2"), "open or create a Notes vault", 20)
    js("document.querySelector(\".library-tabs [data-tab='artifacts']\").click()")
    until(lambda: "Packing list" in text_of(d, ".library-body"), "the document in the Biblioteca", 20)
    js("""const items = [...document.querySelectorAll('.library-body *')].filter((e) => e.children.length === 0 && e.textContent.trim() === 'Packing list');
          (items[0].closest('button, a, [role=button], .library-item, .card') || items[0]).click();""")
    opened = until(lambda: "Passport" in js("return document.body.innerText") and js("return document.body.innerText"), "the document to open with its text", 20)
    return "opened, it reads: " + " ".join(line for line in opened.splitlines() if "Passport" in line)[:80]


@j.step("an answer shows a chart widget, and it is still there when the chat opens again")
def _():
    new_chat()
    send("Show me the sales as a chart [mock:widget]")
    reply(d, "February sold the most")
    widget = ".turn-assistant .answer-widget[data-kind='chart']"
    until(lambda: js("return document.querySelectorAll(arguments[0] + ' .w-bar').length", widget) == 3, "the chart's three bars", 20)
    described = js("""const w = document.querySelector(arguments[0]);
        return [w.getAttribute('role'), document.getElementById(w.getAttribute('aria-describedby')).textContent];""", widget)
    assert described[0] == "group" and "Feb 14" in described[1], described
    # Away and back: the widget is drawn again from the saved chat.
    chat = js("return document.querySelector('.conv-link[data-chat-id]')?.dataset.chatId || ''")
    assert chat, "the chat in the sidebar"
    nav("new")
    until(lambda: js("return !document.querySelector(arguments[0])", widget), "the chart to leave with the chat")
    js("document.querySelector(`.conv-link[data-chat-id='${arguments[0]}']`).click()", chat)
    until(lambda: js("return document.querySelectorAll(arguments[0] + ' .w-bar').length", widget) == 3, "the chart drawn again", 20)
    return f"drawn, described as: {described[1][:60]}"


def theme(name):
    js("window.beforeReload = true; localStorage.setItem('theme', arguments[0]); location.reload()", name)
    until(lambda: js("return !window.beforeReload && document.documentElement.dataset.theme === arguments[0] && !!document.querySelector('textarea.composer-input')", name), f"the {name} theme", 20)


def drawn():
    """What the diagram's frame shows: a drawing, or the message that it could not be drawn."""
    frame = until(lambda: d.find_element(By.CSS_SELECTOR, ".turn-assistant iframe.diagram-frame"), "the diagram")
    d.switch_to.frame(frame)
    try:
        return until(lambda: js("const e = document.querySelector('.err'); return e ? e.textContent : document.querySelector('#out svg') && document.querySelector('#out').textContent"), "the diagram drawn", 30)
    finally:
        d.switch_to.default_content()


@j.step("a flowchart with a matrix and a nested index in its nodes is drawn")
def _():
    new_chat()
    send("Draw the steps [mock:matrix]")
    reply(d, "That is all.")
    # The follow-ups draw the whole chat once more, with a new frame in place of the one being read.
    until(lambda: js("return !!document.querySelector('.follow-ups')"), "the follow-ups, which are drawn last", 10)
    said = drawn()
    screenshot(d, j.out / "diagram-matrix-light.png")
    chat = js("return document.querySelector('.conv-link.active').dataset.chatId")
    theme("dark")
    js("document.querySelector(`.conv-link[data-chat-id='${arguments[0]}']`).click()", chat)
    drawn()
    time.sleep(1)
    screenshot(d, j.out / "diagram-matrix-dark.png")
    theme("light")
    assert "could not be drawn" not in said, said[:200]
    assert "[0,1],[2,3]" in said and "m[i][j]" in said, said[:200]
    return "drawn with both labels"


# Set by the step below.
sandboxed_here = False


@j.step("code in an answer runs, and its output, file and picture show in the chat")
def _():
    new_chat()
    send("Add up the sales [mock:code]")

    def answered():
        # Where this computer has no sandbox, a card asks first.
        js("document.querySelector('.approval-card .btn-primary')?.click()")
        return CODE_REPLY in text_of(d, ".transcript")

    until(answered, "the answer after the run", 60)
    run = ".turn-assistant .run-card"
    shown = text_of(d, run)
    assert "total 24" in shown and "sales.csv" in shown, shown or text_of(d, ".transcript")
    assert not js("return !!document.querySelector(arguments[0] + '.failed')", run), shown
    until(lambda: js("return [...document.querySelectorAll(arguments[0] + ' .run-images img')].some((i) => i.complete && i.naturalWidth === 240)", run), "the picture", 20)
    # The code is one row that opens on a click, never by itself.
    code = run + " details.run-code"
    assert not js("return document.querySelector(arguments[0]).open", code), "the code opened by itself"
    js("document.querySelector(arguments[0] + ' > summary').click()", code)
    assert "import" in text_of(d, code + " pre"), text_of(d, run)
    global sandboxed_here
    sandboxed = sandboxed_here = js("return !!document.querySelector(arguments[0] + ' .run-time[title=sandboxed]')", run)
    if sandboxed:
        lines = shown.splitlines()
        folders = next(line for line in lines if line.startswith("folders ")).split()
        assert "run user" in lines and not {"boot", "media", "mnt", "srv"} & set(folders), shown
    return "in the sandbox" if sandboxed else "approved, as there is no sandbox here"


@j.step("a wrong total in an answer is corrected before the end, and the chat says so")
def _():
    new_chat()
    send("What did the week cost? [mock:figures]")
    until(lambda: FIGURES_WRONG in text_of(d, ".transcript") or FIGURES_RIGHT in text_of(d, ".transcript"), "the answer", 30)
    until(lambda: not js("return !!document.querySelector('.send-btn.stop')"), "the turn to end", 60)
    if not sandboxed_here:
        return "nothing is checked, as there is no sandbox here"
    until(lambda: "Cortex checked this answer before the end and corrected" in text_of(d, ".transcript"), "the line about the correction", 10)
    answer = js("return [...document.querySelectorAll('.turn-assistant .markdown')].at(-1).innerText")
    assert FIGURES_RIGHT in answer and FIGURES_WRONG not in answer, answer
    assert not js("return !!document.querySelector('.approval-card')"), "the check asked for something"
    screenshot(d, j.out / "answer-corrected.png")


def kept_app(prompt, shot):
    """Asks for a page the model leaves out of reach, and uses the app the chat makes of it."""
    new_chat()
    send(prompt)

    def answered():
        # Where this computer has no sandbox, a card asks before the code runs.
        js("document.querySelector('.approval-card .btn-primary')?.click()")
        return PAGE_REPLY in text_of(d, ".transcript")

    until(answered, "the answer after the page was kept", 60)
    # The chat's one running app is laid over its card's slot, not inside it.
    frame = until(lambda: d.find_element(By.CSS_SELECTOR, ".app-stage iframe.app-frame"), "the app in the chat")
    assert js("return document.querySelector('.app-card .app-slot.running')?.dataset.app") == frame.get_attribute("data-app"), "the app is not over its card"
    assert PAGE_TITLE in text_of(d, ".app-card"), text_of(d, ".app-card")
    in_view_from_the_top(d, ".turn-assistant .app-card")
    assert "<!doctype" not in text_of(d, ".transcript").lower(), "the code is still in the message"
    d.switch_to.frame(frame)
    try:
        until(lambda: js("return document.querySelectorAll('input').length") == 24, "the app's fields", 20)
        js("const [a, b] = document.querySelectorAll('input'); a.value = 30; b.value = 12; b.dispatchEvent(new Event('input', {bubbles: true}))")
        assert js("return total.textContent") == "Total 42"
    finally:
        d.switch_to.default_content()
    screenshot(d, j.out / f"{shot}.png")


@j.step("a page written in the message opens as an app in the chat")
def _():
    assert len(PAGE) > 3_000, "a shorter page is an example, which stays in the message"
    kept_app("Make a page to add up what the trip cost [mock:page]", "kept-page-message")


@j.step("a page left in the work folder opens as an app in the chat")
def _():
    kept_app("Make that page with code [mock:page-file]", "kept-page-folder")


@j.step("drop and keyboard keep removable files with the chosen agent without starting a run")
def _():
    template = invoke(d, "chat_agent_templates")[0]
    for key, name in [("draft-a", "Summary"), ("draft-b", "Summary Plus")]:
        invoke(d, "chat_save_agent", {"agent": dict(template, id=key, name=name)})
    project = next(p for p in invoke(d, "chat_list_projects") if p["name"] == PROJECT)
    lib = invoke(d, "chat_project_library", {"projectId": project["id"]})
    invoke(d, "chat_upload_to_library", {"name": "reference.txt", "text": "Project reference"})
    uploads = next(l for l in invoke(d, "chat_list_libraries") if l["name"] == "Uploads")
    doc = next(f for f in uploads["documents"] if f["name"] == "reference.txt")
    invoke(d, "chat_move_document", {"libraryId": uploads["id"], "documentId": doc["id"], "to": lib["id"]})
    js("window.beforeDraftReload = true; location.reload()")
    until(lambda: js("return !window.beforeDraftReload && !!document.querySelector('.sidebar [data-nav=agents]')"), "sidebar after reload")
    nav("agents")
    until(lambda: js("return [...document.querySelectorAll('.agent-card .agent-name')].some(n => n.textContent === 'Summary Plus')"), "agent cards")
    before = len(model_calls())
    chats = invoke(d, "chat_list_conversations")
    libraries = invoke(d, "chat_list_libraries")
    js("""const card = [...document.querySelectorAll('.agent-card .agent-name')].find(n => n.textContent === 'Summary Plus').closest('button');
        const data = new DataTransfer(); data.items.add(new File(['local'], 'local.txt'));
        card.dispatchEvent(new DragEvent('drop', {bubbles:true, cancelable:true, dataTransfer:data}));""")
    until(lambda: "local.txt" in text_of(d, ".composer .chips"), "the dropped file")
    assert "Summary Plus" in text_of(d, ".greeting")
    nav("projects")
    until(lambda: js("const row = document.querySelector('.project-row'); row?.click(); return !!row"), "project row")
    until(lambda: js("const tab = document.querySelector('.project-tabs [data-tab=files]'); tab?.click(); return !!tab"), "Files tab")
    use = until(lambda: js("return document.querySelector('.project-references .link-btn')"), "Use with…")
    use.send_keys(Keys.RETURN)
    until(lambda: js("return document.activeElement.matches('.popover .menu-item')"), "agent menu focus")
    for _ in range(10):
        if js("return document.activeElement.querySelector('.agent-name')?.textContent") == "Summary":
            break
        d.switch_to.active_element.send_keys(Keys.ARROW_DOWN)
    d.switch_to.active_element.send_keys(Keys.RETURN)
    until(lambda: "reference.txt" in text_of(d, ".composer .chips"), "the project file")
    assert "local.txt" not in text_of(d, ".composer .chips") and "Summary" in text_of(d, ".greeting") and "Summary Plus" not in text_of(d, ".greeting")
    d.find_element(By.CSS_SELECTOR, ".composer .chip-x").send_keys(Keys.RETURN)
    until(lambda: "reference.txt" not in text_of(d, ".composer .chips"), "file removed")
    assert invoke(d, "chat_list_libraries") == libraries
    assert invoke(d, "chat_list_conversations") == chats and not model_calls()[before:]
    return "two recipients, no copy or send"


@j.step("in Automatic, one agent sets another to work only after one card that names both")
def _():
    template = invoke(d, "chat_agent_templates")[0]
    for key, name in [("bruno", "Bruno"), ("ana", "Ana")]:
        invoke(d, "chat_save_agent", {"agent": dict(template, id=key, name=name, tools=[])})
    js("window.beforeAgents = true; location.reload()")
    until(lambda: js("return !window.beforeAgents && !!document.querySelector('.sidebar [data-nav=agents]')"), "sidebar after reload")
    js("window.asked = []; window.__TAURI__.event.listen('tool:approval_request', (e) => window.asked.push(e.payload)).then(() => { window.listening = true; })")
    until(lambda: js("return window.listening"), "the listener", 10)
    assert js("return localStorage.getItem('cortex.chatApproval')") in (None, "auto", '"auto"'), "this chat is not in Automatic"
    nav("agents")
    until(lambda: js("const n = [...document.querySelectorAll('.agent-card .agent-name')].find((n) => n.textContent === 'Bruno'); n?.closest('button').click(); return !!n"), "Bruno's card")
    until(lambda: js("const b = document.querySelector('button[title=\"Chat with Bruno\"]'); b?.click(); return !!b"), "Bruno's page")
    until(lambda: "Bruno" in text_of(d, ".greeting"), "a new chat with Bruno")
    of_ana = lambda: [c for c in invoke(d, "chat_list_conversations") if c.get("agentId") == "ana"]
    send("Ask Ana which day suits her [mock:agent Ana]")
    title = "Allow the agent Bruno to set the agent Ana to work?"
    until(lambda: title in text_of(d, ".approval-card"), "the card", 30)
    assert not of_ana(), "Ana started before the answer"
    screenshot(d, j.out / "another-agent-card.png")
    click_text(d, "Continue", ".approval-card")
    reply(d, AGENT_REPLY)
    assert len(js("return window.asked")) == 1, js("return window.asked")
    assert len(of_ana()) == 1, of_ana()
    return f"one card: {title}"


@j.step("the same text of two chats is one attachment")
def _():
    chats = []
    for _ in range(2):
        new_chat()
        send("Which tiles suit a small kitchen?")
        reply(d, "Hello from the test model")
        chats.append(until(lambda: js("return document.querySelector('.conv-link.active')?.dataset.chatId"), "the chat in the sidebar"))
    assert len(set(chats)) == 2, chats
    # Each gets its title from the reply a moment after it, and the title is in the text.
    listed = lambda: invoke(d, "chat_list_conversations")
    until(lambda: [c["title"][:5] for c in listed() if c["id"] in chats] == ["Hello"] * 2, "both titles", 30)
    said = {invoke(d, "chat_conversation_text", {"id": c}) for c in chats}
    assert len(said) == 1, said
    new_chat()
    rows = "[...document.querySelectorAll('.flyout-list .menu-item')]"
    chips = lambda: js("return [...document.querySelectorAll('.composer .chips .chip-label')].map((e) => e.firstChild.textContent)")

    def add(which):
        """Adds the chat at `which(titles)` of + → Other chats."""
        js("document.querySelector(\".composer button[title='Add']\").click()")
        until(lambda: js("return !!document.querySelector('.menu-item.has-sub')"), "the + menu", 10)
        if not js("return [...document.querySelectorAll('.menu-item.has-sub')].some((e) => e.textContent.trim() === 'Other chats')"):
            js("document.querySelector('.menu-item.more-entries').click()")
        click_text(d, "Other chats", "body", ".menu-item")
        titles = until(lambda: js(f"return {rows}.map((e) => e.textContent.trim())"), "the chats in the menu", 10)
        js(f"{rows}[arguments[0]].click()", which(titles))
        until(lambda: not js(f"return {rows}.length"), "the menu to close", 10)
        time.sleep(1)

    assert {c["id"] for c in listed()[:2]} == set(chats), "the two are not the first of the list"
    add(lambda titles: 0)
    assert len(chips()) == 1, chips()
    add(lambda titles: 1)
    # Its name has both chats' names, where they are not the same.
    both = chips()
    assert len(both) == 1, both
    screenshot(d, j.out / "one-text-two-chats.png")
    # Another text is another attachment.
    add(lambda titles: next(at for at, title in enumerate(titles) if title.startswith("From Bruno")))
    assert len(chips()) == 2, chips()
    for _ in range(2):
        js("document.querySelector('.composer .chip-x').click()")
    return f"one attachment for both: {both[0]}"


@j.step("a suggested note survives cancelling the first vault prompt")
def _():
    new_chat()
    before = len(model_calls())
    composer().send_keys("create a note about Reading list")
    preview = ".composer .action-card:not([hidden])"
    until(lambda: "New note" in text_of(d, preview), "the note card")
    d.find_element(By.CSS_SELECTOR, preview).click()
    until(lambda: "Create vault" in text_of(d, ".notes-page"), "vault setup")
    click_text(d, "Create vault", ".notes-page")
    until(lambda: "Create vault" in text_of(d, ".modal"), "vault name prompt")
    click_text(d, "Cancel", ".modal")
    until(lambda: not d.find_elements(By.CSS_SELECTOR, ".modal-backdrop"), "vault prompt closed")
    assert text_of(d, ".notes-page > .no-translate") == "Reading list"
    assert not model_calls()[before:]
    return "draft available for retry without creating files"


@j.step("the wait opens at once and the shared thought arrives in the same place")
def _():
    new_chat()
    send("Which week should I travel? [mock:think]")
    line = ".turn.live details.activity"
    until(lambda: js("return !!document.querySelector(arguments[0])", line), "the waiting line", 20)
    assert not js("return document.querySelector(arguments[0]).open", line), "it opened by itself"
    js("const e = document.querySelector(arguments[0]); window.thoughtLine = e; e.querySelector('summary').focus(); e.querySelector('summary').click()", line)
    until(lambda: "Waiting for the first words" in text_of(d, line), "what the wait says", 5)
    shown = lambda: text_of(d, line + " .reasoning-text")
    first = until(shown, "the first shared words", 30)
    assert "Waiting for the first words" not in text_of(d, line)
    until(lambda: len(shown()) > len(first), "more of the thought", 20)
    assert js("const e = document.querySelector(arguments[0]); return e === window.thoughtLine && e.open && document.activeElement === e.querySelector('summary')", line), "the line was rebuilt, closed or lost focus"
    reply(d, "The second week is the quieter one")
    assert "Thought for" in text_of(d, ".turn-assistant:not(.live)")
    return "waiting, then thinking, in one line"


@j.step("a thought stays when the reply is stopped before its first word, also after a restart")
def _():
    new_chat()
    send("Which month is better for me? [mock:think]")
    line = ".turn.live details.activity"
    until(lambda: js("return !!document.querySelector(arguments[0])", line), "the waiting line", 20)
    js("document.querySelector(arguments[0] + ' summary').click()", line)
    until(lambda: "First compare the dates." in text_of(d, line + " .reasoning-text"), "the first sentence of the thought", 30)
    js("document.querySelector('.send-btn.stop').click()")
    until(lambda: not js("return !!document.querySelector('.turn.live, .send-btn.stop')"), "the reply to stop", 5)
    kept = lambda: js("return [...document.querySelectorAll('.turn-assistant:not(.live) .reasoning-text')].map((e) => e.textContent)")
    until(lambda: any(t.startswith("First compare the dates.") for t in kept()), "the thought in the chat", 5)
    assert "The second week is the quieter one" not in text_of(d, ".chat")
    assert "No answer to this message" in text_of(d, ".chat"), "nothing offers an answer"
    assert not js("return !!document.querySelector('.turn-assistant .turn-actions')"), "a thought is offered as an answer to rate or copy"
    j.shot("thought-kept")
    chat = js("return document.querySelector('.conv-link.active').dataset.chatId")
    reload_in("en")
    until(lambda: js("const row = document.querySelector(`.conv-link[data-chat-id='${arguments[0]}']`); row?.click(); return !!row", chat), "the chat in the list", 20)
    until(lambda: any(t.startswith("First compare the dates.") for t in kept()), "the thought after the page starts again", 20)
    return "kept, folded, with no words of a reply"


# The waiting line while the model's service is asked again (change `retry-notice`).
WAIT = ".turn.live details.activity > summary"
HINT = "You can wait, or press Stop and try later."


def notice(words):
    """Waits for `words` in the line of the wait, and checks that it says nothing technical."""
    said = until(lambda: (lambda t: words in t and t)(text_of(d, WAIT)), words, 10)
    turn = text_of(d, ".turn.live")
    assert HINT in turn, turn
    assert "Thinking" not in said and not any(raw in turn for raw in ("http", "127.0.0.1", "429", "Rate limit", "error")), turn
    return said


@j.step("a service that does not answer is said in the wait, also after leaving the chat or reopening the window")
def _():
    # The test model is a server on this computer, and the line says so.
    theme("light")
    new_chat()
    # Off the chart of an earlier step, whose tooltip would stay over the pictures.
    ActionChains(d).move_to_element(d.find_element(By.CSS_SELECTOR, "textarea.composer-input")).perform()
    send("Which train should I take? [mock:drop 2]")
    until(lambda: js("return !!document.querySelector(arguments[0])", WAIT), "the waiting line", 10)
    # Opened by the person: the notice changes its words, not the line itself.
    js("const e = document.querySelector(arguments[0]); window.waitLine = e; e.focus(); e.click()", WAIT)
    notice("The model on this computer isn’t answering. Trying again in ")
    notice("(3 of 3)…")
    screenshot(d, j.out / "retry-notice-light.png")
    assert js("const e = document.querySelector(arguments[0]); return e === window.waitLine && e.parentElement.open && document.activeElement === e", WAIT), "the line was rebuilt, closed or lost focus"
    assert js("return !!document.querySelector('.send-btn.stop')"), "no Stop"
    notice("Trying again (3 of 3)…")
    chat = js("return document.querySelector('.conv-link.active').dataset.chatId")
    new_chat()
    until(lambda: not js("return !!document.querySelector('.turn.live')"), "the new chat")
    js("document.querySelector(`.conv-link[data-chat-id='${arguments[0]}']`).click()", chat)
    notice("The model on this computer isn’t answering. Trying again (3 of 3)…")
    # A window that opens now hears of it from the backend.
    js("window.beforeReload = true; location.reload()")
    until(lambda: js("return !window.beforeReload && !!document.querySelector('.sidebar .conv-link')"), "the window again", 20)
    if not text_of(d, WAIT):
        js("document.querySelector(`.conv-link[data-chat-id='${arguments[0]}']`).click()", chat)
    notice("Trying again (3 of 3)…")
    reply(d, "Hello from the test model")
    assert "isn’t answering" not in text_of(d, "body") and HINT not in text_of(d, "body")
    return "two failures told, then the answer"


@j.step("a service that asks to be left alone is left for that long, and the line says so")
def _():
    new_chat()
    send("And on Sunday? [mock:later 40]")
    notice("The model’s service is busy. Trying again in ")
    seconds = int(re.search(r"Trying again in (\d+)s", text_of(d, WAIT))[1])
    screenshot(d, j.out / "retry-after-light.png")
    assert seconds > 20, f"asked for 40 s, told {seconds} s"
    chat = js("return document.querySelector('.conv-link.active').dataset.chatId")

    def again(name):
        theme(name)
        if not text_of(d, WAIT) and not text_of(d, ".turn-assistant .markdown"):
            js("document.querySelector(`.conv-link[data-chat-id='${arguments[0]}']`).click()", chat)

    again("dark")
    notice("Trying again in ")
    screenshot(d, j.out / "retry-after-dark.png")
    again("light")
    reply(d, "Hello from the test model")
    return f"told {seconds} s of the 40 asked for"


@j.step("a busy service has its own words, and Stop works during the wait")
def _():
    theme("dark")
    new_chat()
    send("Which museum is open on Monday? [mock:busy 9]")
    notice("The model’s service is busy. Trying again in ")
    notice("(3 of 3)…")
    screenshot(d, j.out / "retry-notice-dark.png")
    before = len(model_calls())
    pressed = time.time()
    js("document.querySelector('.send-btn.stop').click()")
    until(lambda: not js("return !!document.querySelector('.turn.live, .send-btn.stop')"), "the reply to stop", 2)
    took = time.time() - pressed
    assert HINT not in text_of(d, "body")
    time.sleep(5)
    assert len(model_calls()) == before, "it was asked again after Stop"
    # Left to run out, it ends in the error card, with no notice beside it.
    send("And on Tuesday? [mock:busy 9]")
    until(lambda: "The provider is limiting requests" in text_of(d, ".error-card"), "the error card", 30)
    assert HINT not in text_of(d, "body") and "Trying again" not in text_of(d, "body")
    theme("light")
    return f"stopped in {took:.1f} s; the last failure shows the card alone"


def add_a_folder(path):
    """+ → Folders → Add a folder…, and the system's picker."""
    js("document.querySelector(\".composer button[title='Add']\").click()")
    until(lambda: js("return !!document.querySelector('.menu-item.has-sub')"), "the + menu", 10)
    click_text(d, "Folders", "body", ".menu-item")
    until(lambda: "Add a folder…" in text_of(d, "body"), "the folders", 10)
    click_text(d, "Add a folder…", "body", ".menu-item")
    pick(path)


if shutil.which("xdotool"):
    @j.step("a folder is given to a chat and taken off while it answers")
    def _():
        folder = tempfile.mkdtemp(prefix="notes-")
        chip = f".composer .chip[title='{folder}']"
        chip_there = lambda: js("return !!document.querySelector(arguments[0])", chip)
        new_chat()
        send("Count for me [mock:slow]")
        until(lambda: js("return !!document.querySelector('.send-btn.stop')"), "the reply to start", 20)
        add_a_folder(folder)
        added = until(lambda: "from your next message" in text_of(d, ".toast") and text_of(d, ".toast"), "what adding says", 15)
        until(chip_there, "the folder in the message box")
        js("document.querySelector(arguments[0] + ' .chip-x').click()", chip)
        taken = until(lambda: "is taken off" in text_of(d, ".toast") and text_of(d, ".toast"), "what taking off says", 10)
        screenshot(d, j.out / "folder-taken-off.png")
        assert js("return !!document.querySelector('.send-btn.stop')"), "the reply had ended"
        until(lambda: not chip_there(), "the chip to leave", 10)
        chat = js("return document.querySelector('.conv-link.active').dataset.chatId")
        until(lambda: not js("return !!document.querySelector('.send-btn.stop')"), "the reply to end", 90)
        kept = invoke(d, "chat_get_conversation", {"id": chat}).get("folders", [])
        assert not kept, f"the reply saved the folder again: {kept}"
        return f"added: {added} / taken off: {taken}"


    @j.step("an imported skill takes the place of another only after a yes, and the other stays whole")
    def _():
        mine, theirs = "Ask for the numbers first.", "Use the numbers of last week."
        folder = pathlib.Path(tempfile.mkdtemp(prefix="skill-"))
        file = folder / "SKILL.md"
        file.write_text(f"---\nname: weekly-report\ndescription: Use for the weekly report.\n---\n{theirs}\n")
        invoke(d, "chat_save_skill", {"name": "weekly-report", "description": "Use for my weekly report.", "body": mine})
        invoke(d, "chat_skill_write_file", {"name": "weekly-report", "path": "template.md", "text": "My template"})
        skills = lambda: {s["name"]: s for s in invoke(d, "chat_list_skills") if s["origin"] == "user"}
        d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, "k")
        time.sleep(1)
        d.switch_to.active_element.send_keys("Skills", Keys.RETURN)
        until(lambda: "weekly-report" in text_of(d, ".skill-list"), "the Skills page", 15)

        def bring_in():
            click_text(d, "Import")
            click_text(d, "From a file…", ".menu")
            pick(file, "Import a skill")
            return until(lambda: "Replace this skill?" in text_of(d, ".modal") and text_of(d, ".modal"), "the question", 15)

        said = bring_in()
        assert "weekly-report-old" in said and list(skills()) == ["weekly-report"], (said, list(skills()))
        assert skills()["weekly-report"]["body"] == mine, "it was replaced before the answer"
        screenshot(d, j.out / "replace-skill.png")
        click_text(d, "Cancel", ".modal")
        until(lambda: not js("return !!document.querySelector('.modal-backdrop')"), "the question to close", 10)
        assert skills()["weekly-report"]["body"] == mine and list(skills()) == ["weekly-report"], skills()
        bring_in()
        click_text(d, "Replace", ".modal")
        until(lambda: "weekly-report-old" in text_of(d, ".skill-list"), "both skills in the list", 15)
        new, old = skills()["weekly-report"], skills()["weekly-report-old"]
        assert (new["body"], new["files"], new["enabled"]) == (theirs, [], True), new
        assert (old["body"], old["files"], old["enabled"]) == (mine, ["template.md"], False), old
        return "Cancel changed nothing; after Replace the first one is there, turned off, with its file"


@j.step("an edited message replaces the old one and its answer at once")
def _():
    new_chat()
    send("Name a bird")
    reply(d, "Hello from the test model")
    chat = "document.querySelector('.transcript').textContent"
    js("document.querySelector('.turn-user button[title=Edit]').click()")
    js("""const a = document.querySelector('.edit-area'); a.value = 'Name a fish [mock:slow]';
          document.querySelector('.edit-box .btn-primary').click()""")
    until(lambda: js(f"return !!document.querySelector('.send-btn.stop') && {chat}.includes('Name a fish')"), "the edited message", 10)
    shown = js(f"return {chat}")
    screenshot(d, j.out / "edited-while-answering.png")
    assert "Name a bird" not in shown and "Hello from the test model" not in shown, shown
    until(lambda: not js("return !!document.querySelector('.send-btn.stop')"), "the reply to end", 90)
    assert js("return !!document.querySelector('.versions')"), "the earlier version is not reachable"


EDITS = ".transcript .edit-area"


def edit(text, css=".turn-user", between=lambda: None):
    """Opens the editor of the last message with `text`, or of the answer there, as its button does.
    `between`: what happens while the answer's menu is open."""
    js("""const t = [...document.querySelectorAll('.transcript ' + arguments[1])].filter((t) => t.textContent.includes(arguments[0])).pop();
          t.querySelector(arguments[1] === '.turn-user' ? '[title=Edit]' : '[title="More actions"]').click()""", text, css)
    if css != ".turn-user":
        until(lambda: js("return !!document.querySelector('.popover .menu')"), "the answer's menu", 10)
        between()
        click_text(d, "Edit answer", ".popover .menu")
    return until(lambda: next((a for a in d.find_elements(By.CSS_SELECTOR, EDITS) if a == d.switch_to.active_element), None), "the editor with the keyboard", 10)


def typed():
    return js("return [...document.querySelectorAll(arguments[0])].map((a) => a.value)", EDITS)


def place():
    """Where the keyboard is: the editor's text, and what is selected in it."""
    return js("const a = document.activeElement; return a.matches('.edit-area') ? [a.value, a.selectionStart, a.selectionEnd] : a.className || a.tagName")


def chat_of(text):
    found = [c["id"] for c in invoke(d, "chat_list_conversations") if text in str(invoke(d, "chat_get_conversation", {"id": c["id"]})["turns"])]
    assert len(found) == 1, found
    return found[0]


def as_shown(chat, index):
    """What a window that shows the chat as it is saved sends for the message at `index`."""
    t = next(t for t in invoke(d, "chat_get_conversation", {"id": chat})["turns"] if t["index"] == index)
    return {"index": index, "time": t["time"], "text": " ".join(p["text"] for p in t["parts"] if p["kind"] == "text")}


def messages(chat):
    """What is saved, by message: its index and its text."""
    return {t["index"]: " ".join(p.get("text", "") for p in t["parts"]) for t in invoke(d, "chat_get_conversation", {"id": chat})["turns"]}


@j.step("an open editor stays as it is when the chat is drawn again")
def _():
    new_chat()
    # The suggestions wait for the editor, so that the chat is always drawn again under it.
    js("""const fetch = window.fetch; const go = new Promise((r) => { window.suggest = r; });
          window.fetch = (url, ...rest) => String(url).includes('chat_follow_ups') ? go.then(() => fetch(url, ...rest)) : fetch(url, ...rest);""")
    send("Name a tree EDIT-A")
    reply(d, "Hello from the test model")
    box = edit("EDIT-A")
    box.send_keys(Keys.END, " by the river", Keys.ARROW_LEFT, Keys.ARROW_LEFT)
    box.send_keys(Keys.SHIFT, Keys.ARROW_LEFT, Keys.ARROW_LEFT)
    here = place()
    assert here[1] + 2 == here[2], here
    js("window.suggest()")
    until(lambda: js("return !!document.querySelector('.follow-ups')"), "the follow-ups", 30)
    screenshot(d, j.out / "editor-after-follow-ups.png")
    assert place() == here, (here, place())
    return here


@j.step("two editors stay while a reply starts, runs and ends, and Escape closes only its own")
def _():
    def drawn_again():
        js("window.old = document.querySelector('.turn-assistant .markdown'); window.old.closest('.turn').querySelectorAll('.turn-actions > button.icon-btn')[2].click()")
        until(lambda: js("return !window.old.isConnected"), "the answer drawn again under its menu", 10)

    answer = edit("Hello from the test model", ".turn-assistant", drawn_again)
    answer.send_keys(" Mine")
    both = typed()
    assert both[0].endswith("by the river") and both[1].endswith("test machine. Mine"), both
    send("Name a flower EDIT-B [mock:slow]")
    until(lambda: js("return !!document.querySelector('.send-btn.stop')"), "the reply to start", 20)
    assert typed() == both, typed()
    d.find_elements(By.CSS_SELECTOR, EDITS)[0].click()
    d.find_elements(By.CSS_SELECTOR, EDITS)[0].send_keys("!")
    both = typed()
    here = place()
    js("document.querySelector('.send-btn.stop').click()")
    until(lambda: not js("return !!document.querySelector('.send-btn.stop')"), "the reply to end", 30)
    time.sleep(2)
    assert typed() == both and place() == here, (both, here, typed(), place())
    d.switch_to.active_element.send_keys(Keys.ESCAPE)
    until(lambda: len(typed()) == 1, "the first editor to close", 10)
    assert typed() == both[1:] and "by the river" not in text_of(d, ".transcript"), typed()
    return both


@j.step("an editor is there after another chat, and saves to its message when an earlier one was deleted")
def _():
    chat = chat_of("EDIT-A")
    box = edit("EDIT-B")
    box.send_keys(" Please")
    both = typed()
    new_chat()
    until(lambda: not typed(), "the other page", 10)
    js("document.querySelector(`.conv-link[data-chat-id='${arguments[0]}']`).click()", chat)
    until(lambda: typed() == both, "both editors again", 10)
    # As another window would: the first message goes with its answer, whose editor is open.
    invoke(d, "chat_delete_exchange", {"id": chat, "shown": as_shown(chat, 0)})
    click_text(d, "Save without reply", ".transcript .edit-box")
    until(lambda: messages(chat).get(0, "").endswith("Please"), "the edit saved in its message", 10)
    # What was written for the answer that is gone is not lost.
    until(lambda: composer().get_attribute("value").endswith("test machine. Mine"), "the other text in the message box", 10)
    assert not typed(), typed()
    screenshot(d, j.out / "editor-message-gone.png")


@j.step("an editor never writes over a message that changed meanwhile")
def _():
    chat = chat_of("EDIT-B")
    composer().send_keys(Keys.CONTROL, "a")
    composer().send_keys(Keys.DELETE)
    box = edit("EDIT-B")
    box.send_keys(" MINE")
    invoke(d, "chat_rewrite_message", {"id": chat, "shown": as_shown(chat, 0), "text": "Written elsewhere"})
    # The chat is read again, here when the next reply ends.
    send("And a stone")
    until(lambda: composer().get_attribute("value").endswith(" MINE"), "the text in the message box", 10)
    assert messages(chat)[0] == "Written elsewhere" and not typed(), (messages(chat), typed())
    until(lambda: "Written elsewhere" in text_of(d, ".transcript"), "the message as it is now", 10)
    composer().send_keys(Keys.CONTROL, "a")
    composer().send_keys(Keys.DELETE)


@j.step("an edit that could not be sent is there again with its text")
def _():
    chat = chat_of("Written elsewhere")
    box = edit("Written elsewhere")
    box.send_keys(" and here", Keys.ARROW_LEFT)
    here = place()
    before = messages(chat)
    # An answer that says no, as the backend's: a request that fails goes another way and arrives.
    js("""window.realFetch = window.fetch;
          window.fetch = (url, ...rest) => String(url).includes('chat_send') && (window.sends = (window.sends ?? 0) + 1) ? Promise.resolve(new Response('"Not now"', { headers: { 'Tauri-Response': 'error', 'Content-Type': 'application/json' } })) : window.realFetch(url, ...rest);""")
    try:
        box.send_keys(Keys.RETURN, Keys.RETURN)
        until(lambda: js("return !!document.querySelector('.toast')"), "what went wrong", 10)
        time.sleep(2)
        assert place() == here, (here, place(), typed())
        assert js("return window.sends") == 1, "Enter twice sent twice"
    finally:
        js("window.fetch = window.realFetch")
    assert messages(chat) == before, messages(chat)
    js("[...document.querySelectorAll('.edit-box button')].find((b) => b.textContent === 'Cancel').click()")
    until(lambda: not typed(), "the editor to close", 10)


@j.step("a window that shows an older chat deletes and edits nothing, says so and shows it again")
def _():
    new_chat()
    for text in ("First bird", "Second bird", "Third bird"):
        send(text)
        until(lambda: js("return [...document.querySelectorAll('.turn-user')].pop()?.textContent.includes(arguments[0])", text), text, 20)
        reply(d, "Hello from the test model")
    chat = js("return document.querySelector('.conv-link.active').dataset.chatId")
    turns = lambda: invoke(d, "chat_get_conversation", {"id": chat})["turns"]
    sent = lambda: [t["parts"][0]["text"] for t in turns() if t["role"] == "user"]
    drawn = lambda: js("return [...document.querySelectorAll('.turn-user .bubble-text')].map((e) => e.innerText.trim())")
    old = turns()
    says = "Nothing was done: this chat has changed. It is shown again."

    def press(nth, title):
        js("document.querySelectorAll('.turn-user')[arguments[0]].querySelector(`button[title='${arguments[1]}']`).click()", nth, title)

    def delete(nth):
        press(nth, "Delete this message and its reply")
        until(lambda: js("return !!document.querySelector('.dialog-small .btn-danger')"), "the question", 10)
        js("document.querySelector('.dialog-small .btn-danger').click()")

    main, known = d.current_window_handle, windows()
    invoke(d, "chat_open_chat_window", {"id": chat})
    until(lambda: len(d.window_handles) > 1, "the chat's own window")
    second = [h for h in d.window_handles if h != main][-1]
    d.switch_to.window(second)
    try:
        until(lambda: len(drawn()) == 3, "the chat in its own window", 30)
        d.switch_to.window(main)
        delete(0)
        until(lambda: sent() == ["Second bird", "Third bird"], "the first message to go", 10)
        d.switch_to.window(second)
        assert len(drawn()) == 3, "the second window does not show the older chat"
        delete(1)
        until(lambda: js("return document.querySelector('.toast')?.textContent.includes(arguments[0])", says), "the refusal", 10)
        until(lambda: drawn() == ["Second bird", "Third bird"], "the chat to be shown again", 10)
        screenshot(d, j.out / "older-window.png")
        assert sent() == ["Second bird", "Third bird"], sent()
        # The same for an edit: what was typed is not lost.
        d.switch_to.window(main)
        delete(0)
        until(lambda: sent() == ["Third bird"], "the second message to go", 10)
        d.switch_to.window(second)
        press(0, "Edit")
        js("document.querySelector('.edit-area').value = 'Typed bird'")
        click_text(d, "Send", ".edit-box")
        until(lambda: js("return document.querySelector('textarea.composer-input').value") == "Typed bird", "what was typed in the message box", 10)
        until(lambda: drawn() == ["Third bird"], "the chat to be shown again", 10)
        assert not js("return !!document.querySelector('.send-btn.stop')"), "a reply started"
        assert sent() == ["Third bird"], sent()
        # Every command that takes a message refuses one from the older view.
        shown = {"index": old[2]["index"], "time": old[2]["time"], "text": old[2]["parts"][0]["text"]}
        request = {"conversationId": chat, "text": "No", "model": invoke(d, "chat_get_conversation", {"id": chat})["model"]}
        accepted = []
        for command, args in {
            "chat_delete_exchange": {"shown": shown},
            "chat_delete_exchanges": {"shown": [shown]},
            "chat_rewrite_message": {"shown": shown, "text": "No"},
            "chat_bookmark": {"shown": shown, "on": True},
            "chat_rate_reason": {"shown": shown, "reason": "No"},
            "chat_correct_route": {"shown": shown, "profile": "fast"},
            "chat_fork_conversation": {"upto": shown},
            "chat_set_conversation": {"update": {"id": chat, "rating": [shown, 1]}},
            "chat_send": {"request": request, "edited": shown},
        }.items():
            try:
                invoke(d, command, {"id": chat, **args})
                accepted.append(command)
            except AssertionError as e:
                if says not in str(e):
                    accepted.append(f"{command}: {e}")
        assert not accepted, accepted
        assert sent() == ["Third bird"], sent()
    finally:
        d.switch_to.window(main)
        own = [w for w in windows() if w not in known]
        for window in own:
            press_close(window)
    until(lambda: d.window_handles == [main] and not set(own) & set(windows()), "the chat's own window to close", 10)


@j.step("a failed reply leaves the screen with its question, by the button and by selecting messages")
def _():
    def fails(text):
        new_chat()
        until(lambda: not js("return !!document.querySelector('.turn')"), "a new chat", 10)
        send(f"{text} [mock:cut 3]")
        until(lambda: "Continue" in text_of(d, ".error-card"), "the card", 40)

    def gone():
        js("document.querySelector('.dialog-small .btn-danger').click()")
        until(lambda: not js("return !!document.querySelector('.chat-column .turn, .chat-column .error-card')"), "the failed reply to go", 10)

    asks = lambda: until(lambda: js("return !!document.querySelector('.dialog-small .btn-danger')"), "the question", 10)
    fails("Plan the hedge by the wall")
    js("document.querySelector(\".turn-user button[title='Delete this message and its reply']\").click()")
    asks()
    gone()
    fails("Plan the hedge by the gate")
    js("localStorage.setItem('cortex.showAdvanced', 'on'); document.querySelector('.crumb-title').click()")
    try:
        click_text(d, "More…", ".menu")
        until(lambda: "Select messages" in text_of(d, ".menu"), "the menu", 10)
        click_text(d, "Select messages", ".menu")
        until(lambda: js("return !!document.querySelector('.select-bar')"), "the bar", 10)
        click_text(d, "All", ".select-bar")
        click_text(d, "Delete", ".select-bar")
        asks()
        gone()
    finally:
        js("localStorage.setItem('cortex.showAdvanced', 'off')")


@j.step("a half-written answer to a question stays when the chat is drawn again, and after another chat")
def _():
    new_chat()
    send("[mock:ask] Plan it ASK-1")
    field = ".question-card textarea"
    until(lambda: js("return document.activeElement.matches(arguments[0])", field), "the keyboard in the question's field", 30)
    here = "const a = document.activeElement; return a.matches(arguments[0]) && [a.value, a.selectionStart, a.selectionEnd]"
    d.switch_to.active_element.send_keys("The week after", Keys.ARROW_LEFT, Keys.ARROW_LEFT)
    typed = js(here, field)
    assert typed == ["The week after", 12, 12], typed
    chat = js("return document.querySelector('.conv-link.active').dataset.chatId")
    js("window.left = 0; new MutationObserver((all) => all.forEach((m) => m.removedNodes.forEach((n) => { if (n.querySelector?.('.question-input')) window.left++; }))).observe(document.querySelector('.composer-overlay'), { childList: true })")
    js("document.querySelector('.conv-link.active').click()")
    time.sleep(1)
    screenshot(d, j.out / "question-drawn-again.png")
    assert js(here, field) == typed, (typed, js(here, field), js("return document.querySelector(arguments[0])?.value", field))
    assert js("return window.left") == 0, "the field left the page for a moment"
    new_chat()
    until(lambda: not js("return !!document.querySelector('.question-card')"), "the other page", 10)
    js("document.querySelector(`.conv-link[data-chat-id='${arguments[0]}']`).click()", chat)
    until(lambda: js(here, field) == typed, "the same text with the keyboard", 10)
    d.switch_to.active_element.send_keys(Keys.RETURN)
    until(lambda: not js("return !!document.querySelector('.question-card, .send-btn.stop')"), "the reply to end", 30)
    assert "The week after" in str(invoke(d, "chat_get_conversation", {"id": chat})["turns"])


@j.step("an unfolded message and the keyboard on a button stay when the chat is drawn again")
def _():
    def send_long(name):
        # Put in at once: a key for each of its letters takes minutes.
        js("const b = arguments[0]; b.value = arguments[1]; b.dispatchEvent(new Event('input', { bubbles: true }))", composer(), name + " A long message." * 90)
        composer().send_keys(Keys.RETURN)

    new_chat()
    for n in (1, 2, 3):
        send_long(f"FOLD-{n}")
        until(lambda: js("return document.querySelectorAll('.turn-assistant .turn-actions > [aria-haspopup=menu]').length") == n, "the answer", 30)
    held = "const a = document.activeElement; return [a.closest('.turn')?.dataset.index, a.getAttribute('aria-label')]"

    def delete(text):
        """Deletes a message as its button does. The dialog gives the keyboard back to where it was."""
        js("""const t = [...document.querySelectorAll('.turn-user')].find((t) => t.textContent.includes(arguments[0]));
              window.old = t; t.querySelector('[aria-label="Delete this message and its reply"]').click()""", text)
        until(lambda: js("return !!document.querySelector('.modal')"), "the question", 10)
        click_text(d, "Delete", ".modal")
        until(lambda: js("return !window.old.isConnected"), "the chat drawn again", 10)
        time.sleep(1)

    js("""document.querySelector('.turn-user .fold-toggle').click();
          document.querySelector('.turn-assistant [aria-label="Bad reply"]').focus()""")
    assert js(held) == ["1", "Bad reply"], f"before anything is deleted: {js(held)}"
    delete("FOLD-3")
    folded = js("return [...document.querySelectorAll('.turn-user')].map((t) => !!t.querySelector('.folded') + ' ' + t.querySelector('.fold-toggle').textContent)")
    assert folded == ["false Show less", "true Show more"], folded
    assert js(held) == ["1", "Bad reply"], f"after the third message went: {js(held)}"
    delete("FOLD-2")
    # This answer is the last now, with one more button before that one.
    assert js("return !!document.querySelector('.turn-assistant [aria-label=Regenerate]')"), "the answer that is the last now has no Regenerate"
    assert js(held) == ["1", "Bad reply"], f"after the second message went: {js(held)}"
    send_long("FOLD-4")
    until(lambda: js("return document.querySelectorAll('.turn-assistant .turn-actions > [aria-haspopup=menu]').length") == 2, "the answer", 30)
    js("document.querySelector('.turn-user [aria-label=Copy]').focus()")
    delete("FOLD-1")
    # The next message took its place: the keyboard is not for that one.
    left = js("return document.querySelectorAll('.turn-user').length")
    assert left == 1, f"{left} messages after the first one went"
    assert js(held)[0] is None, f"after the message with the keyboard went: {js(held)}"


d.quit()
sys.exit(1 if j.failed() else 0)
