"""Two code tasks at once, one waiting for an approval (change `parallel-work-clarity`), against the
test model: every view names the waiting task "Needs you" and the other "Working", the same way.

    python3 parallel.py OUT

run.sh makes the world first (code_fixture.py: a repository approved for Code). The test model
answers `[mock:slow]` over about twenty seconds and `[mock:command]` with a shell command, which
asks for approval in "Asks before editing". Then a chat in the repository's own folder: its commands
stay in it, and one that asks for this computer waits for the person. Each step prints `pass` or `FAIL`, with a screenshot."""
import pathlib
import sys
import time

from selenium.webdriver.common.by import By

import code_fixture as world
from code_ui import CodeUI
from common import connect, invoke as invoke_backend, screenshot, wait_for

OUT = pathlib.Path(sys.argv[1])
ASKS, SLOW = "Adicionar função de IVA", "Answer slowly"
results = []

d = connect()
ui = CodeUI(d)
task, badges, board = ui.task, ui.badges, ui.board
open_code_home, open_task, send = ui.open_code_home, ui.open_task, ui.send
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
    return invoke_backend(d, command, args)


def pill():
    return js("return document.querySelector('.composer .mode-pill')?.textContent.trim() || ''")


@step("two tasks; a new task opens its chat, its branch keeps its accents' letters")
def _():
    ui.add_demo()
    for title in (SLOW, ASKS):
        ui.new_task(title)
    branch = task(ASKS)["branch"]
    assert branch == "cortex/adicionar-funcao-de-iva", branch
    b = badges()
    assert b == {SLOW: "Completed", ASKS: "Completed"}, b
    return f"branch {branch}; badges once each answered its description {b}"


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
    assert nav == "1" and nav_title == "1 waiting for your approval, an answer or a decision after a limit", (nav, nav_title)
    states = invoke("chat_task_states")
    asks = next(s for s in states if s["taskId"] == task(ASKS)["id"])
    assert asks["activity"] == {"kind": "needsYou", "reason": "approval"}, asks
    cols = board()
    assert cols.get("needsYou") == [ASKS] and cols.get("working") == [SLOW], cols
    head = js("return document.querySelector('.board-column.needsYou .board-column-head').title")
    assert "approval or your answer" in head, head
    assert js("return document.querySelector('.board-column.needsYou .board-count').title") == nav_title
    # Each task keeps its own mode: asking first here left the other in Automatic.
    open_task(SLOW)
    assert pill() == "Automatic", pill()
    return f"sidebar {badges()}; Agents badge {nav} ({nav_title}); board {cols}; modes kept per task"


@step("Activity lists the waiting task under Needs you and the other under Working")
def _():
    ui.open_activity()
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
    # The command reads as a command: what it ran and what it printed. The raw result stays folded.
    js("document.querySelector('.turn-assistant details.activity:not([open]) > summary')?.click()")
    ran = js("return document.querySelector('.turn-assistant .run-card')?.innerText || ''")
    turn = js("return document.querySelector('.turn-assistant').innerText")
    assert "echo ready > ready.txt" in ran and "It printed nothing." in ran and "exit_code" not in turn, turn
    return f"badges now {badges()}; the command reads: {ran.splitlines()[0]}"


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
    d.refresh()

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


def folder_chat():
    """A new Code chat in the repository's own folder, with no task."""
    js("localStorage.setItem('workdir', arguments[0]); localStorage.setItem('cortex.worktree', 'off')", str(world.REPO))
    d.refresh()
    assert wait_for(lambda: qs(".sidebar [data-nav='code']"), 20)
    open_code_home()
    assert wait_for(lambda: qs(".composer-input"), 10)


def answer_or_card():
    """What a message leads to: the text of the approval card, or "" when the answer came without one."""
    def seen():
        if cards := qs(".approval-card"):
            return cards[0].text
        return "answered" if not qs(".turn.live") and qs(".turn") else None
    time.sleep(1)
    found = wait_for(seen, 60, 0.3)
    assert found, "neither a card nor an answer"
    return "" if found == "answered" else found


def press(label):
    js("[...document.querySelectorAll('.approval-card button')].find((b) => b.textContent.trim() === arguments[0]).click()", label)
    assert wait_for(lambda: not qs(".approval-card") and not qs(".turn.live"), 60), f"still busy after {label}"


ON_COMPUTER = "it runs on your computer, with access to your files and the internet"


@step("a chat in the repository's folder: its commands change that folder and nothing next to it")
def _():
    invoke("set_connector_enabled", {"connectorId": "bash", "enabled": True})
    # A project's own script: only running it shows what it writes.
    (world.REPO / "report.sh").write_text("echo in > inside.txt\necho out > ../outside.txt\necho Report ready.\n")
    folder_chat()
    send("Make the report. [mock:run sh report.sh]")
    card = answer_or_card()
    if card:
        # Nothing here isolates commands: the card says so, and nothing has run.
        assert "Cortex cannot isolate its work here" in card, card
        assert not (world.REPO / "inside.txt").exists(), "it ran before the answer"
        press("Decline")
        (world.REPO / "inside.txt").write_text("in\n")
        return "no isolation on this computer: it asks first"
    assert (world.REPO / "inside.txt").read_text() == "in\n"
    assert not (world.REPO.parent / "outside.txt").exists(), "it wrote next to the folder"
    js("document.querySelectorAll('.turn details:not([open]) > summary').forEach((s) => s.click())")
    return "no card; the folder changed and nothing beside it"


@step("Stop ends a running command and what it started in the background")
def _():
    beat = world.REPO / "beat.txt"
    # It writes four times a second, from a session of its own, for as long as it lives.
    (world.REPO / "watch.sh").write_text(
        "setsid sh -c 'while :; do date +%s%N > beat.txt; sleep 0.25; done' &\necho Watching.\nsleep 300\n")
    send("Watch it. [mock:run sh watch.sh]")
    assert wait_for(lambda: beat.exists() or qs(".approval-card"), 60, 0.1), "neither a card nor the command"
    if not beat.exists():
        press("Decline")
        return "no isolation on this computer: it asks first"
    js("[...document.querySelectorAll('.composer button')].find((b) => /stop/i.test(b.title + b.ariaLabel) && b.offsetParent).click()")
    assert wait_for(lambda: not qs(".turn.live"), 5, 0.1), "still working after Stop"
    time.sleep(0.5)
    last = beat.read_text()
    time.sleep(1)
    assert beat.read_text() == last, "it goes on after Stop"
    js("document.querySelectorAll('.turn details:not([open]) > summary').forEach((s) => s.click())")
    said = js("return [...document.querySelectorAll('.turn-assistant')].at(-1).innerText")
    assert "Stopped before it finished" in said and "exit_code" not in said, said
    for name in ("beat.txt", "watch.sh"):
        (world.REPO / name).unlink()
    return said.replace("\n", " | ")


@step("a card that asks because something is deleted also says where the command runs")
def _():
    (world.REPO / "build").mkdir()
    send("Clean up. [mock:run on-computer: rm -rf build]")
    card = answer_or_card()
    assert ON_COMPUTER in card.lower() and "deletes" in card, card
    screenshot(d, OUT / "parallel-delete.png")
    press("Decline")
    assert (world.REPO / "build").is_dir()
    return "both reasons on the card, and nothing deleted"


@step("a command on this computer waits for the person, who allows it for this chat")
def _():
    commit = "git -c user.name=Journey -c user.email=journey commit"
    send(f"Commit it. [mock:run on-computer: touch asked.txt; git add inside.txt report.sh asked.txt; {commit} -qm Asked]")
    card = answer_or_card()
    assert ON_COMPUTER in card, card
    assert not (world.REPO / "asked.txt").exists()
    screenshot(d, OUT / "parallel-on-computer.png")
    press("Always allow")
    log = lambda: world.git_out("log", "-1", "--format=%s", cwd=world.REPO)
    assert log() == "Asked", log()
    send(f"Again. [mock:run on-computer: {commit} -q --allow-empty -m Again]")
    assert not answer_or_card(), "it asked again"
    assert log() == "Again", log()
    return "one card, then the chat's next command ran without one"


@step("a push asks each time, and its card also says where it runs")
def _():
    send("Publish it. [mock:run on-computer: git push origin HEAD]")
    card = answer_or_card()
    assert ON_COMPUTER in card.lower() and "publishes" in card, card
    assert "Always allow" not in card, card
    screenshot(d, OUT / "parallel-push.png")
    press("Decline")
    return "asked again after Always allow, with both reasons"


d.quit()
sys.exit(1 if any(r[1] == "FAIL" for r in results) else 0)
