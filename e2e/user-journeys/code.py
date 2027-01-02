"""The Code pillar end to end, as a user drives it (roadmap R3.12): one repository, three tasks that
work at once, each in its own worktree and branch, from the request to review, PR, merge, cleanup
and archive.

    python3 code.py OUT model     three short model turns run at once and ask to run commands
    python3 code.py OUT offline   no model: the journey writes the tasks' changes itself

run.sh makes the world first (code_fixture.py): a repository with a bare remote, a fake `gh` on
PATH and the repository approved for Code. Steps that depend on the model wait for the state they
need (a badge, a card), never for a fixed time. Each step prints `pass` or `FAIL`, with a
screenshot after it in OUT."""
import json
import os
import pathlib
import subprocess
import sys
import time

from selenium.webdriver.common.by import By
from selenium.common.exceptions import StaleElementReferenceException
from selenium.webdriver.common.keys import Keys

import code_fixture as world
from common import connect, screenshot, wait_for

OUT = pathlib.Path(sys.argv[1])
VARIANT = sys.argv[2] if len(sys.argv) > 2 else "model"
MODEL = VARIANT == "model"
GREET, NOTES, LOG = "Add a greeting script", "Count the notes", "Write a changelog"
results = []

d = connect()
js = d.execute_script
qs = lambda css: d.find_elements(By.CSS_SELECTOR, css)


def step(name, model_only=False):
    def wrap(fn):
        if model_only and not MODEL:
            return fn
        try:
            detail = fn() or ""
            results.append((name, "pass", detail))
        except Exception as e:  # noqa: BLE001 — a journey reports, it does not raise
            results.append((name, "FAIL", f"{type(e).__name__}: {str(e)[:300]}"))
        print(f"{results[-1][1]:5} code-{VARIANT}: {name}: {results[-1][2]}", flush=True)
        try:
            screenshot(d, OUT / f"code-{VARIANT}-{len(results):02d}.png")
        except Exception:  # noqa: BLE001
            pass
        return fn
    return wrap


def git(*args, cwd=world.REPO):
    return subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, check=False).stdout.strip()


def invoke(command, args=None):
    """A backend command, to check what the page shows against the record; never to act."""
    d.set_script_timeout(30)
    out = d.execute_async_script(
        "const done = arguments[arguments.length - 1];"
        "window.__TAURI__.core.invoke(arguments[0], arguments[1]).then(done, (e) => done({ error: String(e) }));",
        command, args or {})
    assert not (isinstance(out, dict) and "error" in out), out
    return out


def task(title):
    return next(t for t in invoke("chat_task_list", {}) if t["title"] == title)


def click(text, scope="body"):
    """The last visible button reading `text` inside the last `scope`."""
    ok = js("""const scopes = [...document.querySelectorAll(arguments[1])]; const scope = scopes[scopes.length - 1];
               const b = scope && [...scope.querySelectorAll('button')].filter((b) => b.offsetParent && b.textContent.trim() === arguments[0]).pop();
               if (!b || b.disabled) return false; b.scrollIntoView({ block: 'center' }); b.click(); return true;""", text, scope)
    assert ok, f"no button {text!r} in {scope}"


def confirm():
    """The dialog on top's action: the last of its buttons, after Cancel."""
    assert wait_for(lambda: js("const m = [...document.querySelectorAll('.modal')].pop(); return !!m?.querySelector('.dialog-actions button:last-child')"), 10), "no dialog"
    js("const m = [...document.querySelectorAll('.modal')].pop(); m.querySelector('.dialog-actions button:last-child').click();")


def dialog_text():
    return js("const m = [...document.querySelectorAll('.modal')].pop(); return m ? m.innerText : ''") or ""


def palette(label):
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, "k")
    time.sleep(1)
    box = d.switch_to.active_element  # Ctrl+K focuses its search; a page can have other inputs
    box.send_keys(label)
    time.sleep(1)
    box.send_keys(Keys.RETURN)
    time.sleep(1)


def nav():
    return js("return [...document.querySelectorAll('.sidebar [data-nav]')].map(e => e.dataset.nav)")


def open_code_home():
    js("document.querySelector(\".sidebar [data-nav='code']\").click()")
    assert wait_for(lambda: js("return !!document.querySelector('.code-home-actions')"), 10), "the Code home did not open"


def badges():
    """Each task's badge in the sidebar, by title."""
    return js("""const out = {}; for (const r of document.querySelectorAll('.sidebar .code-task-row'))
                 out[r.querySelector('.conv-title').textContent] = r.querySelector('.task-badge')?.textContent || '';
                 return out;""")


def open_task(title):
    js("[...document.querySelectorAll('.sidebar .code-task-row')].find((r) => r.querySelector('.conv-title').textContent === arguments[0]).click()", title)
    assert wait_for(lambda: js("return document.querySelector('.code-crumbs .crumb-text')?.textContent") == task(title)["worktree"].rstrip("/").split("/")[-1], 10), f"{title} did not open"
    time.sleep(1)


def board():
    """The board of the repository: each column's task titles."""
    js("const b = document.querySelector('.sidebar .code-repo-board'); b.click();")
    assert wait_for(lambda: qs(".repo-board .board-column"), 10), "the board did not open"
    time.sleep(1)
    return js("""const out = {}; for (const c of document.querySelectorAll('.repo-board .board-column'))
                 out[c.classList[1]] = [...c.querySelectorAll('.board-card-title')].map((t) => t.textContent);
                 return out;""")


def send(text):
    c = d.find_element(By.CSS_SELECTOR, "textarea.composer-input")
    c.click()
    c.send_keys(text)
    c.send_keys(Keys.RETURN)


def card_command():
    return js("const c = document.querySelector('.approval-card'); return c ? c.querySelector('pre').innerText : null")


def changes_panel():
    js("[...document.querySelectorAll('.code-actions button')].find((b) => b.textContent.trim().startsWith('Changes')).click()")
    assert wait_for(lambda: js("return !!document.querySelector('.task-pr-bar')"), 10), "the Changes panel did not open"
    time.sleep(1)


def close_panel():
    js("document.querySelector('.changes-modal .modal-close')?.click()")
    assert wait_for(lambda: not qs(".changes-modal"), 5), "Changes panel still open"


@step("Code shows once advanced options are on")
def _():
    before = "code" in nav()
    palette("Show advanced options")
    assert "code" in nav(), nav()
    open_code_home()
    assert js("return document.querySelector('.code-home-head .btn-secondary')?.textContent.trim()") == "Import sessions"
    assert js("return document.querySelector('.code-tasks .code-home-actions .btn-primary')?.textContent.trim()") == "Add a repository"
    assert not qs(".code-tasks .project-repository"), "an empty repository list has nothing to filter"
    assert qs(".code-home-quick .folder-pick"), "missing folder picker"
    if MODEL:
        assert qs(".code-home-quick .composer"), "missing folder chat composer"
    else:
        # The offline profile has no model. HomeView replaces the composer once models load.
        assert wait_for(lambda: qs(".code-home-quick .home-setup .btn-primary"), 10), "missing model setup action"
        assert not qs(".code-home-quick .composer"), "folder chat cannot send without a model"
    return f"Code entry before: {before}; after: True"


@step("add the approved repository")
def _():
    click(f"Add {world.REPO.name}")
    assert wait_for(lambda: js("return [...document.querySelectorAll('.code-repo strong')].some((s) => s.textContent === arguments[0])", world.REPO.name), 10)
    assert qs(".code-tasks .project-repository")
    assert js("return document.querySelector('.code-home-actions .btn-primary')?.textContent.trim()") == "New task"
    return js("return document.querySelector('.code-repo-head').innerText.replace(/\\n/g, ' ')")


def type_into_dialog(text):
    """Types `text` and Enter in the open dialog's visible input; False if it redrew meanwhile."""
    try:
        box = [i for i in qs(".modal input") if i.is_displayed()][0]
        box.clear()
        box.send_keys(text)
        # Check in the same event turn, even if the test worktree is ready immediately.
        assert js("""
            const input = arguments[0];
            const button = input.closest('.task-new-dialog').querySelector('.btn-primary');
            input.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', bubbles: true, cancelable: true}));
            return button.isConnected && button.disabled && button.getAttribute('aria-busy') === 'true'
                && button.textContent.includes('Preparing task…');
        """, box), "no progress while creating the task"
        return True
    except (StaleElementReferenceException, IndexError):
        return False


def no_model_yet(title):
    """With no model a new task keeps its words and does not start. Only the first one opens
    Settings, and closing it leaves the person in that task."""
    words = lambda: js("return document.querySelector('textarea.composer-input')?.value || ''")
    line = lambda: js("return document.querySelector('.task-queued')?.textContent || ''")
    assert wait_for(lambda: words().startswith(title), 10), f"the words are not in {title}'s box: {words()!r}"
    if title == GREET:
        assert wait_for(lambda: qs(".modal .settings"), 10), "Settings did not open"
        js("document.querySelector('.modal .modal-close').click()")
    time.sleep(1)
    assert not qs(".modal .settings"), f"Settings is over {title}"
    assert wait_for(lambda: badges().get(title) == "Not started", 10), badges()
    assert "a model is missing" in line(), f"no line says a model is missing: {line()!r}"
    assert words().startswith(title), words()


@step("save a repository runner and reload Code")
def _():
    # Discovery only. Even if selected by mistake this fixture cannot run a real agent.
    runner = world.BIN / "codex"
    runner.write_text("#!/bin/sh\nexit 1\n")
    runner.chmod(0o755)
    js("document.querySelector('.code-repo-head [aria-label=\"More actions\"]').click()")
    click("Default agent for this repository")
    assert wait_for(lambda: qs(".task-new-dialog select"), 10), "no runner picker"
    js("""const s = document.querySelector('.task-new-dialog select');
          s.value = 'agentcli/codex'; s.dispatchEvent(new Event('change'));
          document.querySelector('.task-new-dialog .btn-primary').click()""")
    assert wait_for(lambda: not qs(".task-new-dialog"), 5)
    d.refresh()
    assert wait_for(lambda: "code" in nav(), 15)
    open_code_home()


# Listen after reload so the page keeps the approval history for every task.
js("""window.__approvals = [];
      window.__TAURI__.event.listen('tool:approval_request', (e) => window.__approvals.push({
        id: e.payload.request_id, chat: e.payload.conversation_id, input: JSON.stringify(e.payload.input),
        reason: e.payload.reason ? e.payload.reason.kind : null }));""")


@step("three tasks, each in its own worktree and branch")
def _():
    for title in (GREET, NOTES, LOG):
        # A new task opens its chat; the next one is made from the Code home again.
        open_code_home()
        js("[...document.querySelectorAll('.code-home-actions button')].find((b) => b.textContent.trim() === 'New task').click()")
        wait_for(lambda: [i for i in qs(".modal input") if i.is_displayed()], 10)
        if not MODEL and title == GREET:
            js("document.querySelector('.repo-map summary').click()")
            assert wait_for(lambda: qs(".repo-map-results label"), 10), "repository map is empty"
            qs(".repo-map input[type=search]")[0].send_keys(".ts")
            rows = qs(".repo-map-results label")
            references = [row.text for row in rows]
            assert references == ["cart.ts · Cart · → ./money", "currency.ts · Currency", "money.ts · Money · → ./currency"], references
            for row in rows:
                row.click()
        # A one-task override must leave the repository default intact for the next dialog.
        assert js("return document.querySelector('.task-new-dialog select')?.value") == 'agentcli/codex', title
        js("const s = document.querySelector('.task-new-dialog select'); s.value = ''; s.dispatchEvent(new Event('change'))")
        # The dialog can redraw while it settles (the previous task's chat opening behind it):
        # find the box again and retry if the old one went stale.
        assert wait_for(lambda: type_into_dialog(title), 10), f"could not type {title} in the New task dialog"
        assert wait_for(lambda: title in badges(), 15), f"{title} is not in the sidebar"
        if not MODEL:
            no_model_yet(title)
        if not MODEL and title == GREET:
            assert wait_for(lambda: js("return [...document.querySelectorAll('textarea')].some(t => t.value.endsWith(arguments[0]))", "\n".join(references)), 10), "references missing from draft"
    tasks = [task(t) for t in (GREET, NOTES, LOG)]
    assert all(not t.get("agent") for t in tasks), "a task is run by an external agent"
    trees = {t["worktree"] for t in tasks}
    listed = git("worktree", "list")
    assert len(trees) == 3 and all(pathlib.Path(w).is_dir() and w in listed for w in trees), listed
    assert all(not w.startswith(str(world.REPO.parent)) for w in trees), "a worktree is beside the repository"
    assert len({t["branch"] for t in tasks}) == 3 and all(git("rev-parse", "--verify", "-q", t["branch"]) for t in tasks)
    assert git("status", "--porcelain") == "", "the repository's own checkout changed"
    return ", ".join(t["branch"] for t in tasks)


@step("the sidebar and the board show each task")
def _():
    b = badges()
    assert set(b) == {GREET, NOTES, LOG} and all(b.values()), b
    cols = board()
    assert sorted(sum(cols.values(), [])) == sorted([GREET, NOTES, LOG]), cols
    open_code_home()
    assert not qs(".repo-board"), "Code reopened the previous board"
    open_task(NOTES)
    js("document.querySelector('.code-actions button[aria-haspopup=menu]').click()")
    assert wait_for(lambda: js("return [...document.querySelectorAll('.code-header-menu button')].some(b => b.textContent.trim() === 'Run checks')"), 5), "missing checks action"
    js("document.body.click()")
    return f"sidebar {b}; board {json.dumps({k: len(v) for k, v in cols.items()})}"


# A command that only reads runs without a card in every mode (`cortex-kernel`'s read_only), so each
# one goes through `sh -c`, which the parser cannot see through: it asks and changes nothing more.
PROMPTS = {
    NOTES: "Add a line with the word four at the end of notes.txt, with your file tools. Then run exactly the shell command `sh -c 'wc -l notes.txt'` with your command tool, and reply with the number only.",
    LOG: "Create CHANGELOG.md with the heading '# Changelog' and one bullet '- Start the demo', with your file tools. Then run exactly the shell command `sh -c 'cat CHANGELOG.md'` with your command tool, and reply: done.",
    GREET: "Run exactly these two shell commands with your command tool, one after the other: `sh -c 'echo ready'`, then `sh -c 'sleep 20 && echo slept'`. Then reply: done.",
}


@step("three tasks run at once, each with its status", model_only=True)
def _():
    for title in (NOTES, LOG, GREET):
        open_task(title)
        # Edits on its own, in each task (a chat keeps its own mode): files change without
        # asking, every command asks first.
        js("[...document.querySelectorAll('.composer button')].find((b) => ['Automatic', 'Does it all', 'Edits on its own', 'Asks before editing', 'Only plans'].includes(b.textContent.trim())).click()")
        wait_for(lambda: qs(".menu"), 5)
        js("[...document.querySelectorAll('.menu button, .menu .menu-item')].find((b) => b.textContent.includes('Edits on its own')).click()")
        time.sleep(0.5)
        send(PROMPTS[title])
        assert wait_for(lambda: badges()[title] not in ("Queued", ""), 30), f"{title} did not start"
    seen = {t: set() for t in PROMPTS}
    together = []

    def all_asking():
        b = badges()
        for t, label in b.items():
            seen[t].add(label)
        busy = [t for t, label in b.items() if label in ("Working", "Needs you") or label.startswith("Queued")]
        if len(busy) == 3:
            together.append(dict(b))
        return all(label == "Needs you" for label in b.values())

    asking = wait_for(all_asking, 180, 1)
    assert together, f"never three at once: {seen}"
    assert asking, f"not every task reached Needs you: {badges()}"
    cols = board()
    assert sorted(cols["needsYou"]) == sorted(PROMPTS), cols
    return f"at once: {together[0]}; board Needs you: {len(cols['needsYou'])}"


def approve_until_done(title, timeout=240):
    """Approves each command card in `title`'s chat until its turn ends. After Continue the card
    must go away while the task works: a card that stays is a call asked about twice."""
    open_task(title)
    commands, stayed = [], []
    end = time.time() + timeout
    while time.time() < end:
        command = card_command()
        if command:
            commands.append(command)
            click("Continue", ".approval-card")
            gone = wait_for(lambda: card_command() != command, 15, 0.3)
            if not gone:
                stayed.append(command)
                click("Continue", ".approval-card")
            continue
        if not qs(".send-btn.stop") and badges()[title] not in ("Working", "Needs you"):
            break
        time.sleep(0.5)
    return commands, stayed


@step("approving a command: its card goes away while the task works", model_only=True)
def _():
    out = {}
    for title in (NOTES, LOG, GREET):
        commands, stayed = approve_until_done(title)
        assert commands, f"{title} asked nothing"
        assert not stayed, f"{title}: the card stayed after Continue for {stayed}"
        out[title] = len(commands)
    asked = js("return window.__approvals")
    twice = {}
    for a in asked:
        twice.setdefault((a["chat"], a["input"]), []).append(a["reason"])
    doubled = {k[1][:60]: v for k, v in twice.items() if len(v) > 1}
    assert not doubled, f"asked twice about one call: {doubled}"
    final = badges()
    assert not [t for t, b in final.items() if b in ("Working", "Needs you")], final
    return f"cards per task {out}; one request per call; badges now {final}"


@step("the tasks' changes stay in their own worktrees", model_only=False)
def _():
    if not MODEL:
        # What the agents would have written, in the two tasks' folders.
        notes = pathlib.Path(task(NOTES)["worktree"])
        (notes / "notes.txt").write_text("one\ntwo\nthree\nfour\n")
        (notes / "count.txt").write_text("4\n")
        (pathlib.Path(task(LOG)["worktree"]) / "CHANGELOG.md").write_text("# Changelog\n\n- Start the demo\n")
    notes, log, greet = (pathlib.Path(task(t)["worktree"]) for t in (NOTES, LOG, GREET))
    assert "four" in (notes / "notes.txt").read_text(), (notes / "notes.txt").read_text()
    assert (log / "CHANGELOG.md").is_file()
    assert "four" not in (log / "notes.txt").read_text() and not (notes / "CHANGELOG.md").exists(), "a change crossed into another task"
    assert "four" not in (world.REPO / "notes.txt").read_text() and not (greet / "CHANGELOG.md").exists()
    open_task(NOTES)
    label = js("return [...document.querySelectorAll('.code-actions button')].map((b) => b.textContent.trim()).find((t) => t.startsWith('Changes'))")
    return f"{NOTES}: {git('status', '--short', cwd=notes)!r}; {LOG}: {git('status', '--short', cwd=log)!r}; header {label!r}"


@step("a restore point, then going back to it")
def _():
    open_task(NOTES)
    changes_panel()
    click("Restore points")
    wait_for(lambda: js("return [...document.querySelectorAll('button')].some((b) => b.textContent.trim() === 'Create restore point')"), 10)
    before = len(qs(".cp-row"))
    click("Create restore point")
    assert wait_for(lambda: len(qs(".cp-row")) > before, 10), "no new restore point"
    toast = wait_for(lambda: js("return document.querySelector('.toast')?.innerText"), 5) or ""
    notes = pathlib.Path(task(NOTES)["worktree"]) / "notes.txt"
    kept = notes.read_text()
    notes.write_text(kept + "a line written after the point\n")
    # The newest point is first.
    js("document.querySelector('.cp-row .cp-back').click()")
    assert "Go back to this restore point?" in dialog_text(), dialog_text()
    confirm()
    assert wait_for(lambda: notes.read_text() == kept, 15), notes.read_text()
    close_panel()
    return f"toast {toast!r}; notes.txt is back to {kept.count(chr(10))} lines"


@step("a pull request asks where it goes before it stops a command")
def _():
    chat = task(NOTES)["conversations"][0]
    started = invoke("chat_terminal_start", {"conversationId": chat, "command": "sleep 120"})
    asked = d.execute_async_script("""const done = arguments[arguments.length - 1];
        window.__TAURI__.core.invoke('chat_code_pull_request', { conversationId: arguments[0], title: 'Count', to: null })
            .then(() => done('no question'), (e) => done(String(e)));""", chat)
    assert asked.startswith("[push-to]") and str(world.REMOTE) in asked, asked
    here = next(c for c in invoke("chat_terminal_list", {"conversationId": chat}) if c["id"] == started)
    assert here["status"] == "running", here
    invoke("chat_terminal_stop", {"id": started})


@step("with the keyboard, a menu does not stay over the dialog opened after it")
def _():
    open_task(NOTES)
    # Redrawn when the changes are counted: wait for the last button to be the one that stays.
    time.sleep(1)
    opened = lambda: len(qs(".popover:not(.leaving)"))
    more = "[...document.querySelectorAll('.code-actions button')].pop()"

    def open_menu():
        js(f"{more}.focus()")
        d.switch_to.active_element.send_keys(Keys.ENTER)
        assert wait_for(lambda: js("return !!document.activeElement.closest('.popover')"), 5), "the menu did not take the focus"

    open_menu()
    d.switch_to.active_element.send_keys(Keys.ESCAPE)
    assert opened() == 0 and js(f"return document.activeElement === {more}"), "Escape did not go back to the button"
    open_menu()
    for entries in range(1, 30):
        d.switch_to.active_element.send_keys(Keys.TAB)
        if not js("return !!document.activeElement.closest('.popover')"):
            break
    assert opened() == 0, "the menu is open after Tab left it"
    open_menu()
    changes_panel()
    assert opened() == 0, "the menu is over the dialog"
    close_panel()
    # Closed with Escape, the mode menu no longer takes the numbers that are typed.
    pill = "document.querySelector('.composer .mode-pill')"
    mode = js(f"{pill}.focus(); return {pill}.textContent")
    d.switch_to.active_element.send_keys(Keys.ENTER)
    assert wait_for(lambda: opened() == 1, 5), "no mode menu"
    d.switch_to.active_element.send_keys(Keys.ESCAPE)
    box = qs("textarea.composer-input")[0]
    draft = box.get_attribute("value")
    box.send_keys(Keys.CONTROL, Keys.END)
    box.send_keys("2 files")
    typed, now = box.get_attribute("value"), js(f"return {pill}.textContent")
    box.send_keys(Keys.BACKSPACE * (len(typed) - len(draft)))
    assert (typed, now) == (draft + "2 files", mode), (typed, now)
    return f"{entries} entries, then closed; mode {mode}"


def own_env(t):
    """An ignored file that the person writes in the task's folder, which no commit has."""
    exclude = world.REPO / ".git/info/exclude"
    if ".env" not in exclude.read_text().splitlines():
        exclude.write_text(exclude.read_text() + "\n.env\n")
    own = pathlib.Path(t["worktree"]) / ".env"
    own.write_text("KEY=mine\n")
    return own


@step("review the Changes, open a PR, merge it and clean up")
def _():
    t = task(NOTES)
    open_task(NOTES)
    changes_panel()
    click("Uncommitted")
    files = wait_for(lambda: js("return [...document.querySelectorAll('.diff-file-head strong')].map((e) => e.textContent.trim())"), 10)
    assert files and "notes.txt" in files, f"the Changes panel shows {files}"
    assert js("return !!document.querySelector('.commit-box input')?.value.trim()"), "missing suggested message"
    assert wait_for(lambda: js("return [...document.querySelectorAll('.task-pr-bar button')].some(b => b.textContent.trim() === 'Merge' && b.disabled)"), 10), "dirty task can merge"

    def message(text="Count the notes"):
        # The panel redraws as its lists load: type into the box that is there now.
        box = d.find_element(By.CSS_SELECTOR, ".commit-box input")
        box.clear()
        box.send_keys(text)
        return d.find_element(By.CSS_SELECTOR, ".commit-box input").get_attribute("value") == text

    committed = None
    # A click that lands while the panel redraws (its lists load in steps) is lost: try again.
    for _ in range(3):
        assert wait_for(message, 10), "no commit message box"
        assert js("""
            const input = document.querySelector('.commit-box input');
            return input.offsetWidth >= input.closest('.commit-box').clientWidth * 0.9;
        """), "commit message does not fill the column"
        click("Save changes")
        committed = wait_for(lambda: git("status", "--porcelain", cwd=t["worktree"]) == "", 6)
        if committed:
            break
    assert committed, f"nothing was committed; toast {js('return document.querySelector(\'.toast\')?.innerText')!r}"
    short = git("rev-parse", "--short", "HEAD", cwd=t["worktree"]).strip()
    receipt = wait_for(lambda: js("return document.querySelector('.commit-receipt')?.innerText"), 6)
    assert receipt and f"Committed {short}: Count the notes" in receipt and "View branch" in receipt, receipt
    click("View branch", ".commit-receipt")
    def branch_title():
        return js("return [...document.querySelectorAll('.changes-modal .modal-title')].find(t => t.offsetWidth)?.textContent || ''")

    assert wait_for(lambda: short in branch_title(), 10), (short, branch_title())
    # The bar is drawn after the title, once the branch's state is read.
    assert wait_for(lambda: js("return [...document.querySelectorAll('.task-pr-bar button')].some(b => b.textContent.trim() === 'Open PR' && !b.disabled)"), 10), "Open PR never appeared"
    click("Open PR", ".task-pr-bar")
    assert wait_for(lambda: "Open a pull request" in dialog_text(), 10), dialog_text()
    click("Push and open", ".modal")
    assert wait_for(lambda: "Push " in dialog_text() and "remote" in dialog_text(), 10), dialog_text()
    confirm()
    opened = wait_for(lambda: js("return document.querySelector('.task-pr-bar')?.innerText.toLowerCase().includes('pr open')"), 20)
    assert opened, js("return document.querySelector('.task-pr-bar')?.innerText")
    assert git("rev-parse", t["branch"]) == subprocess.run(["git", "--git-dir", str(world.REMOTE), "rev-parse", t["branch"]], capture_output=True, text=True).stdout.strip()
    pr_badge = wait_for(lambda: badges()[NOTES] if badges()[NOTES].startswith("CI") or badges()[NOTES] == "PR open" else None, 15)
    assert js("return document.querySelector('.task-pr-bar').innerText.includes('main')"), "missing merge target"
    assert wait_for(lambda: js("return [...document.querySelectorAll('.task-pr-bar button')].some(b => b.textContent.trim() === 'Merge' && !b.disabled)"), 10), "merge stayed disabled"
    click("Merge", ".task-pr-bar")
    assert wait_for(lambda: js("return document.querySelector('.task-pr-bar')?.innerText.toLowerCase().startsWith('merged')"), 20), "not merged"
    merged_badge = wait_for(lambda: badges()[NOTES] if badges()[NOTES] == "Merged" else None, 10)
    assert merged_badge, badges()
    click("Clean up", ".task-pr-bar")
    assert wait_for(lambda: "Clean up this merged task?" in dialog_text(), 10), dialog_text()
    # Git ignores this one, so no snapshot would have it: it is named before it goes.
    own = own_env(t)
    confirm()
    assert wait_for(lambda: "No copy of these is kept" in dialog_text(), 10), dialog_text()
    assert ".env" in dialog_text() and t["worktree"] in dialog_text(), dialog_text()
    assert own.exists(), "deleted before the answer"
    screenshot(d, OUT / "code-own-files-cleanup.png")
    confirm()
    assert wait_for(lambda: not pathlib.Path(t["worktree"]).exists(), 20), "the worktree is still there"
    remote_main = subprocess.run(["git", "--git-dir", str(world.REMOTE), "show", "main:notes.txt"], capture_output=True, text=True).stdout
    assert "four" in remote_main, remote_main
    # Cleanup removes the worktree before it deletes either branch.
    assert wait_for(lambda: not git("branch", "--list", t["branch"]), 10), "the branch is still here"
    assert wait_for(lambda: not git("branch", "--list", t["branch"], cwd=world.REMOTE), 10), "the branch is still on the remote"
    assert wait_for(lambda: not git("for-each-ref", f"refs/cortex/checkpoints/{t['id']}"), 10), "restore points are left"
    gh = (world.GH_STATE / "gh.log").read_text().splitlines()
    assert any(line.startswith("pr create") for line in gh) and any(line.startswith("pr merge 12") for line in gh), gh
    close_panel()
    return f"badges {pr_badge!r} then {merged_badge!r}; remote main has the change; branch, worktree and points removed"


@step("archive another task: its branch stays, and a commit on no branch gets one")
def _():
    t = task(LOG)
    open_code_home()
    row = "[...document.querySelectorAll('.code-task')].some((r) => r.querySelector('.code-task-name').textContent === arguments[0])"
    assert wait_for(lambda: js(f"return {row}", LOG), 10), "the task is not on the Code home"
    js("""const row = [...document.querySelectorAll('.code-task')].find((r) => r.querySelector('.code-task-name').textContent === arguments[0]);
          const group = row.closest('details.code-group');
          if (group && !group.open) group.querySelector('summary').click();
          row.querySelector('button[aria-label="More actions"]').click();""", LOG)
    click("Archive", ".popover .menu")
    assert "Archive this task?" in dialog_text(), dialog_text()
    own = own_env(t)
    # A commit that only the folder has: a branch is made for it, and the question names it.
    git("checkout", "-q", "--detach", cwd=t["worktree"])
    git("commit", "-q", "--allow-empty", "-m", "Work on no branch", cwd=t["worktree"])
    loose, kept = git("rev-parse", "HEAD", cwd=t["worktree"]).strip(), t["branch"] + "-kept"
    confirm()
    # Its uncommitted changelog is work that exists nowhere else: a second, explicit question. The
    # ignored file is told apart, as the snapshot does not have it.
    risky = wait_for(lambda: "not saved elsewhere" in dialog_text(), 10)
    assert risky and "No copy of these is kept" in dialog_text() and ".env" in dialog_text(), dialog_text()
    assert f"Cortex first makes the branch {kept} for it" in dialog_text(), dialog_text()
    assert own.exists() and not git("branch", "--list", kept), "done before the answer"
    screenshot(d, OUT / "code-own-files-archive.png")
    confirm()
    assert wait_for(lambda: task(LOG)["state"] == "archived", 15), task(LOG)["state"]
    assert not pathlib.Path(t["worktree"]).exists() and git("rev-parse", "--verify", "-q", t["branch"]), "the folder stayed or the branch went"
    assert git("rev-parse", kept).strip() == loose, "the commit on no branch was lost"
    snapshot = task(LOG).get("snapshot")
    assert wait_for(lambda: LOG not in badges(), 10), badges()
    return f"second warning: {bool(risky)}; snapshot {snapshot}; branch {t['branch']} kept"


@step("the board and the sidebar at the end")
def _():
    cols = board()
    left = sum(cols.values(), [])
    assert left == [GREET], cols
    archived = js("return [...document.querySelectorAll('.sidebar .code-archived-row')].map((r) => r.textContent.trim())")
    return f"board {json.dumps(cols)}; sidebar {badges()}; {archived}"


if not MODEL:
    @step("external agent consent restores focus after Escape, grant and revocation")
    def _():
        # Only advertise a saved key in the throwaway profile. No key is created or
        # resolved, no agent is launched, and the rest of the journey has no provider.
        path = pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop/chat/providers.json"
        runner = world.BIN / "codex"
        # One program that answers as an agent program and as an ACP agent: two rows, one name.
        both = world.BIN / "gemini"
        for program in (runner, both):
            program.write_text('#!/bin/sh\ntouch "$HOME/unexpected-agent-launch"\nexit 1\n')
            program.chmod(0o755)
        open_code_home()
        with path.open("x") as fixture:
            saved = {"enabled": True, "hasKey": True}
            json.dump({"providers": {"openai": saved, "gcp.gemini": saved}}, fixture)

        try:
            card = "#code-external-agents"
            assert wait_for(lambda: qs(f"{card} h4"), 10), "provider controls missing"
            js("document.querySelector(arguments[0]).open = true", card)
            click("Refresh", card)
            selector = 'button[data-agent="agentcli/codex"][data-provider="openai"]'

            def focused(label):
                return js("""const b = document.querySelector(arguments[0]);
                    return b && b === document.activeElement && b.textContent === arguments[1] && !b.closest('[inert]')""", selector, label)

            def choice():
                rows = invoke("chat_agent_providers", {"change": None})
                return next(row["choice"] for row in rows if row["reference"] == "agentcli/codex")

            label = "Use saved OpenAI key"
            assert wait_for(lambda: qs(selector) and not qs(f"{card} [inert]"), 10), "no provider choice"
            assert choice() == "login"
            named = js("""return Object.fromEntries([...document.querySelectorAll(arguments[0] + ' .hook-row[data-agent]')].map((row) =>
                [row.dataset.agent, document.getElementById(row.getAttribute('aria-labelledby')).innerText.split('\\n').filter(Boolean)]))""", card)
            assert named["agentcli/codex"] == ["Codex"], named
            assert named["agentcli/gemini"] == ["Gemini CLI", "Runs the program directly"], named
            assert named["acp/gemini"] == ["Gemini CLI", "Connects through an adapter (ACP)"], named
            # Some WebKitGTK versions end innerText with a line break, which is not part of a spoken name.
            spoken = js("""return [...document.querySelectorAll(arguments[0] + ' button[data-agent]')].map((b) =>
                b.getAttribute('aria-labelledby').split(' ').map((id) => document.getElementById(id).innerText.replaceAll('\\n', ' ')).join(' ').replace(/ +/g, ' ').trim())""", card)
            assert spoken == ["Use saved OpenAI key Codex", "Use saved Gemini key Gemini CLI Connects through an adapter (ACP)",
                              "Use saved Gemini key Gemini CLI Runs the program directly"], spoken
            for theme, allow in (("dark", False), ("light", True)):
                palette(f"Use the {theme} theme")
                assert wait_for(lambda: js("return document.documentElement.dataset.theme") == theme and not qs(".toast"), 15), f"no {theme} theme"
                js("document.querySelector(arguments[0]).scrollIntoView({ block: 'center' })", selector)
                screenshot(d, OUT / f"code-{VARIANT}-agent-access-{theme}.png")
                js("const b = document.querySelector(arguments[0]); b.focus(); b.click()", selector)
                assert wait_for(lambda: qs('.modal-backdrop:not(.leaving) .modal[role="dialog"] h2'), 10), "no consent dialog"
                assert str(runner.resolve()) in dialog_text(), "wrong executable"
                assert "Let Codex use your saved OpenAI key?" in dialog_text(), dialog_text()
                assert "agentcli" not in dialog_text(), dialog_text()
                assert js("return document.activeElement.textContent") == "Cancel"
                time.sleep(0.4)
                screenshot(d, OUT / f"code-{VARIANT}-agent-consent-{theme}.png")
                if allow:
                    click("Trust and allow", ".modal")
                    assert wait_for(lambda: focused("Revoke access"), 10), "focus lost after granting"
                    assert choice() == "openai"
                    click("Revoke access", card)
                else:
                    d.switch_to.active_element.send_keys(Keys.ESCAPE)
                assert wait_for(lambda: focused(label), 10), "focus lost after revocation" if allow else "focus lost after Escape"
                assert wait_for(lambda: not qs('.modal-backdrop'), 5), "consent dialog still present"
                assert focused(label), "focus lost when the dialog was removed"
                assert choice() == "login"
            assert not (world.HOME / "unexpected-agent-launch").exists()
        finally:
            path.unlink(missing_ok=True)
            both.unlink(missing_ok=True)


@step("a repository map reference joins the new task's draft")
def _():
    title = "Read the cart"
    open_code_home()
    click("New task", ".code-home-actions")
    assert wait_for(lambda: qs(".task-new-dialog .repo-map summary"), 10), "no repository map"
    js("const s = document.querySelector('.task-new-dialog select'); if (s) { s.value = ''; s.dispatchEvent(new Event('change')); }")
    qs(".task-new-dialog .repo-map summary")[0].click()
    assert wait_for(lambda: qs(".repo-map-results label"), 20), dialog_text()
    qs(".repo-map input[type=search]")[0].send_keys("cart")
    ref = wait_for(lambda: js("""const l = [...document.querySelectorAll('.repo-map-results label')];
                                 return l.length === 1 && l[0].textContent;"""), 10)
    assert ref and ref.startswith("cart.ts"), ref
    qs(".repo-map-results input")[0].click()
    screenshot(d, OUT / f"code-{VARIANT}-repo-map.png")
    assert wait_for(lambda: type_into_dialog(title), 10), "the dialog kept redrawing"
    assert wait_for(lambda: js("return document.querySelector('textarea.composer-input')?.value") == f"{title}\n\n{ref}", 30), js("return document.querySelector('textarea.composer-input')?.value")
    return ref


@step("no errors in the page")
def _():
    errors = js("return (window.__errors || []).length")
    assert not errors, js("return window.__errors")
    return f"window errors: {errors}"


d.quit()
(OUT / f"results-code-{VARIANT}.json").write_text(json.dumps(results, indent=1))
sys.exit(1 if any(status == "FAIL" for _, status, _ in results) else 0)
