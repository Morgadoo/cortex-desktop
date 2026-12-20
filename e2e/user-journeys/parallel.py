"""Two code tasks at once, one waiting for an approval (change `parallel-work-clarity`), against the
test model: every view names the waiting task "Needs you" and the other "Working", the same way.

    python3 parallel.py OUT

run.sh makes the world first (code_fixture.py: a repository approved for Code). The test model
answers `[mock:slow]` over about twenty seconds and `[mock:command]` with a shell command, which
asks for approval in "Asks before editing". Each step prints `pass` or `FAIL`, with a screenshot."""
import pathlib
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

import code_fixture as world
from common import connect, screenshot, wait_for

OUT = pathlib.Path(sys.argv[1])
ASKS, SLOW = "Adicionar função de IVA", "Answer slowly"
results = []

d = connect()
js = d.execute_script
qs = lambda css: d.find_elements(By.CSS_SELECTOR, css)


def step(name):
    def wrap(fn):
        try:
            detail = fn() or ""
            results.append((name, "pass", detail))
        except Exception as e:  # noqa: BLE001 — a journey reports, it does not raise
            results.append((name, "FAIL", f"{type(e).__name__}: {str(e)[:300]}"))
        print(f"{results[-1][1]:5} parallel: {name}: {results[-1][2]}", flush=True)
        try:
            screenshot(d, OUT / f"parallel-{len(results):02d}.png")
        except Exception:  # noqa: BLE001
            pass
        return fn
    return wrap


def invoke(command, args=None):
    d.set_script_timeout(30)
    out = d.execute_async_script(
        "const done = arguments[arguments.length - 1];"
        "window.__TAURI__.core.invoke(arguments[0], arguments[1]).then(done, (e) => done({ error: String(e) }));",
        command, args or {})
    assert not (isinstance(out, dict) and "error" in out), out
    return out


def task(title):
    return next(t for t in invoke("chat_task_list", {}) if t["title"] == title)


def palette(label):
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, "k")
    time.sleep(1)
    box = d.switch_to.active_element
    box.send_keys(label)
    time.sleep(1)
    box.send_keys(Keys.RETURN)
    time.sleep(1)


def open_code_home():
    js("document.querySelector(\".sidebar [data-nav='code']\").click()")
    assert wait_for(lambda: js("return !!document.querySelector('.code-home-actions')"), 10), "the Code home did not open"


def badges():
    return js("""const out = {}; for (const r of document.querySelectorAll('.sidebar .code-task-row'))
                 out[r.querySelector('.conv-title').textContent] = r.querySelector('.task-badge')?.textContent || '';
                 return out;""")


def open_task(title):
    js("[...document.querySelectorAll('.sidebar .code-task-row')].find((r) => r.querySelector('.conv-title').textContent === arguments[0]).click()", title)
    assert wait_for(lambda: js("return document.querySelector('.code-crumbs .crumb-text')?.textContent") == task(title)["worktree"].rstrip("/").split("/")[-1], 10), f"{title} did not open"
    time.sleep(1)


def send(text):
    c = d.find_element(By.CSS_SELECTOR, "textarea.composer-input")
    c.click()
    c.send_keys(text)
    c.send_keys(Keys.RETURN)


def pill():
    return js("return document.querySelector('.composer .mode-pill')?.textContent.trim() || ''")


def board():
    js("document.querySelector('.sidebar .code-repo-board').click()")
    assert wait_for(lambda: qs(".repo-board .board-column"), 10), "the board did not open"
    time.sleep(1)
    return js("""const out = {}; for (const c of document.querySelectorAll('.repo-board .board-column'))
                 out[c.classList[1]] = [...c.querySelectorAll('.board-card-title')].map((t) => t.textContent);
                 return out;""")


@step("two tasks; a new task opens its chat, its branch keeps its accents' letters")
def _():
    palette("Show advanced options")
    open_code_home()
    add = "const b = [...document.querySelectorAll('button')].filter((b) => b.offsetParent).find((b) => b.textContent.trim() === 'Add ' + arguments[0]); if (b) b.click(); return !!b;"
    assert wait_for(lambda: js(add, world.REPO.name), 15), f"no Add {world.REPO.name}"
    assert wait_for(lambda: js("return [...document.querySelectorAll('.code-repo strong')].some((s) => s.textContent === arguments[0])", world.REPO.name), 10)
    for title in (SLOW, ASKS):
        open_code_home()
        js("[...document.querySelectorAll('.code-home-actions button')].find((b) => b.textContent.trim() === 'New task').click()")
        box = wait_for(lambda: [i for i in qs(".modal input") if i.is_displayed()][0], 10)
        js("const s = document.querySelector('.task-new-dialog select'); if (s) { s.value = ''; s.dispatchEvent(new Event('change')); }")
        box.send_keys(title)
        box.send_keys(Keys.RETURN)
        assert wait_for(lambda: title in badges(), 15), f"{title} is not in the sidebar"
        chat = task(title)["conversations"][0]
        assert wait_for(lambda: js("return document.querySelector('.composer-input') && !document.querySelector('.code-home-actions')"), 10), "the task's chat did not open"
        assert wait_for(lambda: js("return document.querySelector('.sidebar .code-task-row.active .conv-title')?.textContent") == title, 10), f"{title} is not the open task ({chat})"
    branch = task(ASKS)["branch"]
    assert branch == "cortex/adicionar-funcao-de-iva", branch
    b = badges()
    assert b == {SLOW: "Queued", ASKS: "Queued"}, b
    return f"branch {branch}; badges before a message {b}"


@step("one task works while the other waits for an approval: Needs you everywhere, each with its own mode")
def _():
    open_task(SLOW)
    send("[mock:slow] Say something, slowly.")
    assert wait_for(lambda: badges()[SLOW] == "Working", 30), badges()
    open_task(ASKS)
    # Asks before editing, in this task only: every command asks first, with a sandbox or without.
    js("""const modes = ['Automatic', 'Does it all', 'Edits on its own', 'Asks before editing', 'Only plans'];
          [...document.querySelectorAll('.composer button')].find((b) => modes.includes(b.textContent.trim()))?.click()""")
    wait_for(lambda: qs(".menu"), 5)
    js("[...document.querySelectorAll('.menu button, .menu .menu-item')].find((b) => b.textContent.includes('Asks before editing'))?.click()")
    time.sleep(0.5)
    assert pill() == "Asks before editing", pill()
    send("[mock:command] Run echo ready.")
    both = wait_for(lambda: badges() if badges() == {SLOW: "Working", ASKS: "Needs you"} else None, 30, 0.5)
    assert both, f"never one working and one waiting: {badges()}"
    title = js("return [...document.querySelectorAll('.sidebar .code-task-row')].find((r) => r.innerText.includes(arguments[0])).querySelector('.task-badge').title", ASKS)
    assert "approve" in title, title
    nav = js("return document.querySelector(\".sidebar [data-nav='agents'] .nav-badge\")?.textContent || ''")
    nav_title = js("return document.querySelector(\".sidebar [data-nav='agents'] .nav-badge\")?.title || ''")
    assert nav == "1" and "approval or your answer" in nav_title, (nav, nav_title)
    states = invoke("chat_task_states")
    asks = next(s for s in states if s["taskId"] == task(ASKS)["id"])
    assert asks["activity"] == {"kind": "needsYou", "reason": "approval"}, asks
    cols = board()
    assert cols.get("needsYou") == [ASKS] and cols.get("working") == [SLOW], cols
    head = js("return document.querySelector('.board-column.needsYou .board-column-head').title")
    assert "approval or your answer" in head, head
    # Each task keeps its own mode: asking first here left the other in Automatic.
    open_task(SLOW)
    assert pill() == "Automatic", pill()
    return f"sidebar {badges()}; Agents badge {nav} ({nav_title}); board {cols}; modes kept per task"


@step("Activity lists the waiting task under Needs you and the other under Working")
def _():
    js("document.querySelector(\".sidebar [data-nav='agents']\").click()")
    time.sleep(1)
    js("[...document.querySelectorAll('.sidebar button')].find((b) => b.textContent.trim().startsWith('Activity'))?.click()")
    assert wait_for(lambda: qs(".activity-page .activity-group"), 10), "Activity did not open"
    groups = js("""return [...document.querySelectorAll('.activity-page .activity-group')].map((g) => [
                   g.querySelector('.activity-heading span').textContent,
                   [...g.querySelectorAll('.activity-title strong')].map((s) => s.textContent)]);""")
    by = dict((h, t) for h, t in groups)
    assert by.get("Needs you") == [ASKS], groups
    assert by.get("Working") == [SLOW], groups
    return str(groups)


@step("approving the card: the task goes on, and nothing waits any more")
def _():
    open_code_home()
    open_task(ASKS)
    assert wait_for(lambda: qs(".approval-card"), 10), "no card"
    js("[...document.querySelector('.approval-card').querySelectorAll('button')].find((b) => b.textContent.trim() === 'Continue').click()")
    assert wait_for(lambda: badges()[ASKS] not in ("Needs you", "Working"), 60, 0.5), badges()
    assert wait_for(lambda: badges()[SLOW] not in ("Working",), 60, 1), badges()
    nav = js("return document.querySelector(\".sidebar [data-nav='agents'] .nav-badge\")?.textContent || ''")
    assert nav == "", nav
    return f"badges now {badges()}"


@step("each review identifies its own task, worktree and branch revision")
def _():
    for title in (SLOW, ASKS):
        source = task(title)
        review = invoke("chat_code_changes", {"conversationId": source["conversations"][0], "mode": "branch"})
        assert review["task"]["id"] == source["id"]
        assert review["task"]["worktree"] == source["worktree"]
        assert review["branch"] == source["branch"] and review["revision"]
    return "both reviews stayed on their source branches"


@step("a decision becomes a project task, delegated to the chosen repository and reviewed from Overview")
def _():
    pid, role, title = "garden", "garden-dev", "Document planting dates"
    invoke("chat_save_project", {"project": {"id": pid, "name": "Garden"}})
    agent = invoke("chat_agent_templates")[0]
    agent.update(id=role, name="Garden developer", title="Developer", model="openai/test-model", tools=["filesystem"])
    invoke("chat_save_agent", {"agent": agent})
    repo = task(ASKS)["repoId"]
    other = world.REPO / "api"
    world.git("clone", "-q", str(world.REPO), str(other))
    api = invoke("chat_repo_add", {"path": str(other)})
    for resource in ({"repository": repo}, {"repository": api["id"]}, {"agent": role}):
        invoke("chat_project_assign", {"resource": resource, "to": pid})
    decision = invoke("chat_add_decision", {"projectId": pid, "text": title})["decisions"][0]
    js("location.reload()")

    def garden():
        assert wait_for(lambda: qs('.sidebar [data-nav=projects]'), 10)
        js("document.querySelector('.sidebar [data-nav=projects]').click()")
        assert wait_for(lambda: qs('.project-row'), 10)
        js("[...document.querySelectorAll('.project-row')].find(e=>e.textContent.includes('Garden')).click()")
        assert wait_for(lambda: qs('.project-work'), 10)

    def click(scope, text):
        assert wait_for(lambda: js("const b=[...document.querySelectorAll(arguments[0]+' button')].find(b=>b.textContent.trim()===arguments[1]&&!b.disabled); if(b)b.click();return !!b", scope, text), 10), text

    garden()
    js("document.querySelector('[data-tab=decisions]').click()")
    click('.decision-row', 'Create task')
    click('.ptask-row.open', 'Delegate')
    click('.popover', 'Garden developer')
    assert wait_for(lambda: qs('.task-new-dialog textarea'), 10)
    picker = '.task-new-dialog select[aria-label="Which repository?"]'
    assert js("return [...document.querySelector(arguments[0]).options].map(o=>o.value)", picker)[0] == ''
    assert js("return document.querySelector('.task-new-dialog .btn-primary').disabled")
    js("const s=document.querySelector(arguments[0]);s.value=arguments[1];s.dispatchEvent(new Event('input'))", picker, api['id'])
    click('.task-new-dialog', 'Send')
    assert wait_for(lambda: any(t['title'] == title for t in invoke('chat_task_list')), 15)
    source = task(title)
    assert wait_for(lambda: any(s['taskId'] == source['id'] and s['activity']['kind'] in ('idle', 'toReview') for s in invoke('chat_task_states')), 30)
    assert source['repoId'] == api['id']
    chat = source['conversations'][0]
    run = next(c for c in invoke('chat_list_conversations') if c['id'] == chat)['runStart']['attribution']
    linked = invoke('chat_tasks', {'projectId': pid})['tasks'][0]
    assert linked['decisionId'] == decision['id'] and linked['status'] == 'open'
    assert run['projectTaskId'] == linked['id'] and run['taskId'] == source['id'] and run['agentId'] == role
    # The stand-in model answers in text. Supply a real branch commit for the review.
    folder = pathlib.Path(source['worktree'])
    (folder / 'dates.txt').write_text('Spring planting\n')
    world.git('add', 'dates.txt', cwd=folder)
    world.git('commit', '-qm', title, cwd=folder)
    garden()
    click('.project-repository:has(.project-chat-row)', 'api → ' + title)
    click('.changes-modal', 'Branch')
    assert wait_for(lambda: 'Spring planting' in js("return document.querySelector('.changes-diff')?.innerText || ''"), 10)
    assert source['branch'] in js("return document.querySelector('.changes-modal').innerText")
    assert not task(title).get('merged')


d.quit()
sys.exit(1 if any(r[1] == "FAIL" for r in results) else 0)
