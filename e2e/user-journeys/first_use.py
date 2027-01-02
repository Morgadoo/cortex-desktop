"""What a person meets in the first minutes, in European Portuguese: choosing a model of a
compatible server, a chat continued after it stopped with a search that failed, and a code task.

    python3 first_use.py OUT

run.sh makes the world first (code_fixture.py, a profile not yet set up, the test model). The chat
is written to the profile as the app saves one. Each step prints `pass` or `FAIL`."""
import json
import os
import pathlib
import sys
import time

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys
from selenium.webdriver.remote.file_detector import UselessFileDetector
from selenium.webdriver.support.ui import Select

import code_fixture as world
from code_ui import CodeUI
from common import Journey, click_text, connect, invoke, model_calls, skip_welcome, text_of, until, untranslated

d = connect(skip=False)
j = Journey('first-use', sys.argv[1], d)
js = d.execute_script
CHAT = 'first-use-chat'


def language(code):
    js("localStorage.setItem('cortex.uiLanguage', arguments[0]); window.before = true; location.reload()", code)
    until(lambda: js("return !window.before && !!document.querySelector('.sidebar')"), 'the page in ' + code)


def field(selector):
    return d.find_element(By.CSS_SELECTOR, '.welcome ' + selector)


def search(call, query, text, failed):
    return [
        {'role': 'assistant', 'content': [{'type': 'toolcall', 'id': {'provider': call}, 'function': {'name': 'web_search', 'arguments': {'query': query}}}]},
        {'role': 'user', 'content': [{'type': 'toolresult', 'call': {'provider': call}, 'name': 'web_search', 'is_error': failed, 'content': [{'type': 'text', 'text': text}]}]},
    ]


def said(role, text):
    return {'role': role, 'content': [{'type': 'text', 'text': text}]}


def seed():
    """A reply that searched twice, once in vain, stopped, and was continued."""
    home = pathlib.Path(os.environ['XDG_CONFIG_HOME']) / 'io.github.morgadoo.cortex-desktop' / 'chat' / 'conversations'
    home.mkdir(parents=True, exist_ok=True)
    now = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
    found = json.dumps({'query': 'serra alta', 'results': [{'url': 'https://example.org/serras', 'title': 'Serras', 'snippet': 'Serra alta.'}]})
    messages = [
        said('user', 'Qual é a serra mais alta?'),
        *search('a', 'serra alta', found, False),
        *search('b', 'serra alta altitude', '[web-search-failed] The web search did not work: Bing asked for a robot check.', True),
        said('assistant', 'A serra mais alta, de memória, é a da Estrela.\n\n:::writing\nOlá, envio a altitude.\n:::'),
        said('user', 'Continue.'),
        said('assistant', 'Tem perto de dois mil metros.'),
    ]
    chat = dict(schema=2, id=CHAT, title='Serra mais alta', createdAt=now, updatedAt=now, messages=messages, times=[[0, now]])
    (home / f'{CHAT}.json').write_text(json.dumps(chat))
    links = [
        said('user', 'Onde leio sobre serras?'),
        *search('c', 'serras', found, False),
        said('assistant', 'Lê [Serras](https://example.org/serras) ou [Outro](https://outro.example/serras).'),
    ]
    chat.update(id='links-chat', title='Leituras', messages=links)
    (home / 'links-chat.json').write_text(json.dumps(chat))


seed()


@j.step('A compatible server offers chat models only, one chosen, in view, and said to be on this computer')
def _():
    language('pt')
    base = os.environ['CORTEX_MOCK_URL'] + '/many/v1'
    until(lambda: field('.welcome-foot .btn-primary'), 'first step').send_keys(Keys.RETURN)
    until(lambda: field('input[value=cloud]'), 'service step').send_keys(Keys.SPACE)
    Select(until(lambda: field('.welcome-panel select'), 'service list')).select_by_value('compatible')
    address = field('input[name=baseUrl]')
    address.clear()
    address.send_keys(base)
    key = field('input[type=password]')
    key.send_keys('synthetic-welcome')
    key.send_keys(Keys.RETURN)
    until(lambda: field('.welcome-suggestion').is_displayed(), 'the suggested model')
    assert 'gpt-5-mini' in text_of(d, '.welcome-suggestion')
    assert not field('select[name=model]').is_displayed()
    click_text(d, 'Outros modelos', '.welcome-suggestion')
    time.sleep(1)
    j.shot('models')
    notice = text_of(d, '.welcome-notice')
    assert 'neste computador' in notice and 'enviados para' not in notice, notice
    model = field('select[name=model]')
    offered = js("return [...arguments[0].options].slice(1).map((o) => [o.value, o.textContent])", model)
    assert [v for v, _ in offered] == ['lab/gpt-5-mini', 'lab/alpha-chat', 'lab/zeta-chat'], offered
    assert offered[0][1] == 'gpt-5-mini · Lab', offered
    assert model.get_property('value') == 'lab/gpt-5-mini', model.get_property('value')
    above = js("const m = arguments[0].getBoundingClientRect(), f = document.querySelector('.welcome-foot').getBoundingClientRect(); return m.bottom <= f.top && m.top >= 0", model)
    assert above, 'the model field is under the footer'
    # The profile already names an OpenAI server, so replacing it is confirmed.
    field('input[type=checkbox]').send_keys(Keys.SPACE)
    field('.welcome-foot .btn-primary').click()
    until(lambda: not js("return !!document.querySelector('.welcome select[name=model]')?.offsetParent"), 'saved')
    skip_welcome(d)
    return ', '.join(label for _, label in offered)


@j.step('A continued reply has no words of the person, and everything on it is in Portuguese')
def _():
    skip_welcome(d, 2)
    until(lambda: js("const l = [...document.querySelectorAll('.sidebar .conv-title')].find((t) => t.textContent === 'Serra mais alta'); if (l) l.click(); return !!l"), 'the chat in the list')
    until(lambda: 'dois mil metros' in text_of(d, '.chat'), 'the reply')
    time.sleep(1)
    bubbles = js("return [...document.querySelectorAll('.chat .bubble')].map((b) => b.textContent)")
    j.shot('chat')
    assert not any('Continue.' in b for b in bubbles), bubbles
    assert 'Continuaste' in text_of(d, '.chat'), 'no line saying the reply was continued'
    js("document.querySelectorAll('.chat details, .chat .activity').forEach((e) => (e.open = true)); document.querySelectorAll('.chat [aria-expanded=false]').forEach((b) => { if (!b.closest('.composer, header')) b.click(); })")
    time.sleep(1)
    j.shot('steps')
    left = untranslated(d)
    assert not left, f'still in English: {left}'
    return 'no words put in the person’s name; nothing left in English'


@j.step('The search that failed leads to its setting, and the other one’s pages are not the sources')
def _():
    line = text_of(d, '.chat .search-quiet')
    assert '1 pesquisa na Web não funcionou' in line, line
    assert js("return !!document.querySelector('.chat .search-quiet button')")
    assert not js("return !!document.querySelector('.chat .sources-chip')"), 'unused pages listed as sources'
    return line


@j.step('A link outside the sources of a reply looks the same, and only a source is asked for its icon and preview')
def _():
    js('''const api = window.__TAURI_INTERNALS__, invoke = api.invoke;
        window.iconsAsked = {};
        window.pagesRead = [];
        api.invoke = (command, args, ...rest) => {
            if (command === 'chat_link_preview') {
                window.pagesRead.push(args.url);
                return Promise.resolve({title: 'Serras', description: 'Serra alta.', image: null});
            }
            if (command !== 'chat_favicon') return invoke.call(api, command, args, ...rest);
            window.iconsAsked[args.host] = args.source;
            return Promise.resolve(null);
        };
        window.restoreInvoke = () => { api.invoke = invoke; };''')
    try:
        until(lambda: js("const l = [...document.querySelectorAll('.sidebar .conv-title')].find((t) => t.textContent === 'Leituras'); if (l) l.click(); return !!l"), 'the chat in the list')
        links = until(lambda: js("const all = [...document.querySelectorAll('.chat a.cite')]; return all.length === 2 && all.map((a) => [a.getAttribute('href'), a.querySelector('.cite-icon').textContent])"), 'both links')
        assert links == [['https://example.org/serras', 'E'], ['https://outro.example/serras', 'O']], links
        asked = js('return window.iconsAsked')
        assert asked == {'example.org': True, 'outro.example': False}, asked
        for name, shown in (('outro', 'https://outro.example/serras'), ('example', 'Serra alta.')):
            link = d.find_element(By.CSS_SELECTOR, f'.chat a.cite[href*="{name}"]')
            ActionChains(d).move_to_element(link).perform()
            until(lambda: shown in text_of(d, '.cite-card'), 'the card of ' + name, 10)
            j.shot('link-' + name)
        read = js('return window.pagesRead')
        assert read == ['https://example.org/serras'], read
    finally:
        js('window.restoreInvoke()')
    return str(asked)


def badges():
    return code.badges()


code = CodeUI(d)


@j.step('A new code task starts with what was written for it')
def _():
    language('en')
    code.add_demo()
    language('pt')
    js("document.querySelector(\".sidebar [data-nav='code']\").click()")
    until(lambda: js("return !!document.querySelector('.code-home-actions .btn-primary')"), 'the Code home')
    js("document.querySelector('.code-home-actions .btn-primary').click()")
    box = until(lambda: d.find_element(By.CSS_SELECTOR, '.task-new-dialog input'), 'the task field')
    before = len(model_calls())
    box.send_keys('Escrever a nota', Keys.RETURN)
    until(lambda: any('Escrever a nota' in r['user'] for r in model_calls()[before:]), 'the description sent to the model', 30)
    until(lambda: 'Hello from the test model' in text_of(d, '.chat'), 'its answer')
    j.shot('task-started')
    return badges().get('Escrever a nota', '')


@j.step('A task nothing has run in reads the same everywhere and starts with one button')
def _():
    repo = invoke(d, 'chat_repo_add', {'path': str(world.REPO)})
    invoke(d, 'chat_task_create', {'repoId': repo['id'], 'title': 'Rever as contas'})
    js("document.querySelector(\".sidebar [data-nav='code']\").click()")
    until(lambda: badges().get('Rever as contas'), 'the task in the sidebar')
    sidebar = badges()['Rever as contas']
    row = "return [...document.querySelectorAll('.code-task')].find((r) => r.textContent.includes('Rever as contas'))"
    until(lambda: js(row), 'its row on the Code home')
    labels = js(row.replace('return ', 'const r = ') + "; return [...r.querySelectorAll(':scope > button')].map((b) => b.textContent.trim())")
    j.shot('not-started-home')
    assert 'Iniciar' in labels, labels
    js("document.querySelector('.sidebar .code-repo [title=Quadro], .code-home [data-return-row] ~ * [title=Quadro], [data-return-row][title=Quadro]')?.click()")
    until(lambda: js("return !!document.querySelector('.board-card')"), 'the board')
    card = js("return [...document.querySelectorAll('.board-card')].find((c) => c.textContent.includes('Rever as contas')).querySelector('.task-badge').textContent")
    j.shot('not-started-board')
    assert sidebar == card == 'Por iniciar', (sidebar, card)
    start = "const c = [...document.querySelectorAll('.board-card')].find((c) => c.textContent.includes('Rever as contas')); const b = [...c.querySelectorAll('button')].filter((b) => b.textContent.trim() === 'Iniciar'); if (b.length === 1) b[0].click(); return b.length"
    before = len(model_calls())
    assert js(start) == 1, 'no single button to start it'
    until(lambda: any('Rever as contas' in r['user'] for r in model_calls()[before:]), 'its title sent to the model', 30)
    return f'sidebar and board: {sidebar}'


@j.step('The first message of a new chat leaves the keyboard in the message box')
def _():
    js("document.querySelector(\".sidebar [data-nav='new']\").click()")
    until(lambda: js("return !document.querySelector('.turn-assistant') && !!document.querySelector('textarea.composer-input')"), 'the new chat')
    before = len(model_calls())
    d.find_element(By.CSS_SELECTOR, 'textarea.composer-input').send_keys('Primeira pergunta', Keys.RETURN)
    until(lambda: len(model_calls()) > before and 'Hello from the test model' in text_of(d, '.chat'), 'the answer', 30)
    time.sleep(2)
    where = js("return document.activeElement.className || document.activeElement.tagName")
    assert 'composer-input' in where, f'the keyboard went to {where!r}'
    return where


@j.step('A list in an answer is ticked there, and is still ticked after coming back to the chat')
def _():
    ticks = "return [...document.querySelectorAll('.turn-assistant .task-box')].map((b) => [b.checked, b.disabled])"
    js("document.querySelector(\".sidebar [data-nav='new']\").click()")
    until(lambda: js("return !!document.querySelector('textarea.composer-input') && !document.querySelector('.turn')"), 'the new chat')
    d.find_element(By.CSS_SELECTOR, 'textarea.composer-input').send_keys('[mock:list] Lista de compras', Keys.RETURN)
    until(lambda: js(ticks) == [[False, False], [True, False], [False, False]], 'three boxes that can be ticked', 30)
    chat = js("return document.querySelector('.sidebar .conv-link.active').dataset.chatId")
    d.find_elements(By.CSS_SELECTOR, '.turn-assistant .task-box')[0].click()
    d.find_elements(By.CSS_SELECTOR, '.turn-assistant .task-box')[1].send_keys(Keys.SPACE)
    saved = lambda: json.dumps(invoke(d, 'chat_get_conversation', {'id': chat}), ensure_ascii=False)
    until(lambda: '- [x] Leite\\n- [ ] Pão\\n- [ ] Ovos' in saved(), 'both changes saved', 10)
    j.shot('list')
    js("document.querySelector(\".sidebar [data-nav='new']\").click()")
    until(lambda: not js("return !!document.querySelector('.turn')"), 'another chat')
    js("document.querySelector(`.sidebar .conv-link[data-chat-id='${arguments[0]}']`).click()", chat)
    until(lambda: js(ticks) == [[True, False], [False, False], [False, False]], 'the list as it was left', 15)


@j.step('While one chat waits for an answer, a new chat still has its message box')
def _():
    shown = "const e = document.querySelector('textarea.composer-input'); return !!e && e.offsetParent !== null"
    js("document.querySelector(\".sidebar [data-nav='new']\").click()")
    until(lambda: js(shown + " && !document.querySelector('.turn')"), 'the new chat')
    d.find_element(By.CSS_SELECTOR, 'textarea.composer-input').send_keys('[mock:ask] Marca a viagem', Keys.RETURN)
    until(lambda: js("return !!document.querySelector('.question-card')"), 'the question', 30)
    assert not js(shown), 'the message box beside the question'
    js("document.querySelector(\".sidebar [data-nav='new']\").click()")
    until(lambda: js("return !document.querySelector('.turn, .question-card')"), 'the other new chat')
    until(lambda: js(shown), 'the message box of the other chat', 10)
    # The chat that asked still waits, and goes on once it is answered.
    js("[...document.querySelectorAll('.sidebar .conv-link[data-chat-id]')][0].click()")
    until(lambda: js("return !!document.querySelector('.question-card')"), 'the question again', 10)
    js("document.querySelector('button.question-option').click()")
    until(lambda: js(shown) and not js("return !!document.querySelector('.send-btn.stop')"), 'the reply to end', 30)


@j.step('Choosing a file leaves the keyboard in the message box')
def _():
    js("document.querySelector(\".sidebar [data-nav='new']\").click()")
    until(lambda: js("return !document.querySelector('.turn-assistant') && !!document.querySelector('textarea.composer-input')"), 'the new chat')
    note = world.HOME / 'nota.txt'
    note.write_text('Uma nota.', encoding='utf-8')
    # By keyboard, from the message box, which stays: the bar's buttons are made again when it is drawn.
    js("document.querySelector('textarea.composer-input').focus()")
    ActionChains(d).send_keys(Keys.TAB, Keys.RETURN).perform()
    until(lambda: js("return document.activeElement.classList.contains('menu-item')"), 'the + menu')
    d.switch_to.active_element.send_keys(Keys.RETURN)
    d.file_detector = UselessFileDetector()  # the path itself: the driver has no upload
    until(lambda: d.find_element(By.CSS_SELECTOR, 'input[type=file]'), 'the file field').send_keys(str(note))
    until(lambda: 'nota.txt' in text_of(d, '.composer'), 'the file in the message box', 20)
    where = js("return document.activeElement.className || document.activeElement.tagName")
    assert 'composer-input' in where, f'the keyboard went to {where!r}'
    js("document.querySelector('.composer .chip-x')?.click()")
    return where


@j.step('Shift+Tab goes back from an empty message box in a chat, and says the mode when it changes it')
def _():
    js("document.querySelector(\".sidebar [data-nav='new']\").click()")
    box = until(lambda: d.find_element(By.CSS_SELECTOR, 'textarea.composer-input'), 'the message box')
    pill = lambda: js("return document.querySelector('.composer .mode-pill').textContent")
    before = pill()
    box.send_keys(Keys.SHIFT, Keys.TAB)
    until(lambda: js("return !document.activeElement.classList.contains('composer-input')"), 'the focus to move back', 10)
    assert pill() == before, (before, pill())
    box.send_keys('Olá')
    box.send_keys(Keys.SHIFT, Keys.TAB)
    until(lambda: pill() != before, 'the mode to change', 10)
    after = pill()
    said = until(lambda: after in js("return document.getElementById('cortex-announcer')?.textContent || ''") and js("return document.getElementById('cortex-announcer').textContent"), 'the mode to be said', 10)
    assert js("return !!document.querySelector('.composer .mode-pill.mode-said')")
    box.send_keys(Keys.SHIFT, Keys.TAB)
    until(lambda: pill() == before, 'the mode it had', 10)
    box.send_keys(Keys.BACKSPACE * 3)
    return said


@j.step('With Private on and no model here, the card and the model button both offer to get one')
def _():
    js("document.querySelector(\".sidebar [data-nav='new']\").click()")
    box = until(lambda: d.find_element(By.CSS_SELECTOR, 'textarea.composer-input'), 'the message box')
    invoke(d, 'chat_set_private', {'on': True})
    js("window.dispatchEvent(new Event('cortex:private-changed'))")
    until(lambda: js("return !!document.querySelector('.composer .model-btn.no-local')"), 'no local model', 30)
    before = len(model_calls())
    # Every sentence the card shows, the one before it knows what is on this computer too.
    js("window.cardSaid = new Set(); new MutationObserver(() => document.querySelectorAll('.private-card').forEach((c) => window.cardSaid.add(c.textContent))).observe(document.body, { childList: true, subtree: true, characterData: true })")
    box.send_keys('Um segredo', Keys.RETURN)
    until(lambda: text_of(d, '.private-card'), 'the card saying it was not sent', 30)
    time.sleep(3)
    j.shot('private-card')
    buttons = js("return [...document.querySelectorAll('.private-card button')].map((b) => b.textContent.trim())")
    here = invoke(d, 'chat_model_profiles')['here']
    assert any(b.startswith('Transferir ') and 'GB' in b or b.startswith('Transferir ') and 'MB' in b for b in buttons), (buttons, text_of(d, '.private-card'), here)
    assert any('Privado' in b for b in buttons), buttons
    said = js("return [...window.cardSaid]")
    assert not any('Usa o modelo local' in c for c in said), f'the card offered a model that is not here: {said}'
    js("document.querySelector('.composer .model-btn.no-local').click()")
    until(lambda: js("return !!document.querySelector('.private-explain')"), 'its explanation')
    j.shot('private-button')
    popup = js("return [...document.querySelectorAll('.private-explain button')].map((b) => b.textContent.trim())")
    assert popup and popup[0].startswith('Transferir '), popup
    assert not model_calls()[before:], 'Private sent a request to the service'
    return ', '.join(buttons)


d.quit()
sys.exit(1 if j.failed() else 0)
