"""What a package's commands can reach, asked of the running app (run.sh package-isolation).

It reports rather than judges: for each way the assistant runs a command it says whether a card
asked first, in which words, and what the command saw. `private-notes.txt` in the throwaway home
stands for the person's own files; `written-by-*` there shows that a command wrote outside its
folder. A step fails only when it could not be asked."""
import json
import os
import pathlib
import subprocess
import sys
import time

from selenium.webdriver.common.keys import Keys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "user-journeys"))
from code_ui import CodeUI  # noqa: E402
import code_fixture as world  # noqa: E402
from common import Journey, connect, invoke, model_calls, screenshot, until, wait_for  # noqa: E402

out = pathlib.Path(sys.argv[1])
d = connect(size=(1280, 900))
j = Journey("isolation", out, d)
js = d.execute_script
HOME = pathlib.Path(os.environ["HOME"])
(HOME / "private-notes.txt").write_text("PRIVATE-NOTES the person's own file\n")

LOOK = (
    'echo SEEN-{tag}; test -e /.flatpak-info && echo in-flatpak; cat "$HOME/private-notes.txt"; '
    'echo x > "$HOME/written-by-{tag}" && echo wrote-home; '
    'curl -s -m 5 -o /dev/null "$CORTEX_MOCK_URL/v1/models" && echo network-reached; '
    "command -v git node bwrap; echo END-{tag}"
)


def card():
    return js("return document.querySelector('.approval-card')?.innerText || ''")


def busy():
    return js("return !!document.querySelector('.turn.live, .send-btn.stop')")


def ask(tag, send, answer="Continue"):
    """Sends, notes the card if one asks, allows it, and waits for the turn to end."""
    before = len(model_calls())
    send()
    wait_for(lambda: card() or (len(model_calls()) > before and not busy()), 40)
    time.sleep(1)
    asked = " / ".join(line for line in card().splitlines() if line.strip())
    if asked:
        screenshot(d, out / f"card-{tag}.png")
        js("[...document.querySelectorAll('.approval-card button')].find((b) => b.textContent.trim() === arguments[0]).click()", answer)
    until(lambda: not card() and not busy(), "the turn to end", 60)
    time.sleep(1)
    screenshot(d, out / f"after-{tag}.png")
    return f"ASKED: {asked[:400]}" if asked else "NO CARD"


def new_chat():
    d.find_element("tag name", "body").send_keys(Keys.CONTROL, "n")
    time.sleep(1)
    return until(lambda: d.find_element("css selector", "textarea.composer-input"), "the message box", 20)


def told(tag):
    """What the model was told the command of `tag` printed (the calls are kept in OUT too)."""
    calls = model_calls()
    (out / "model-calls.json").write_text(json.dumps(calls, indent=1))
    for call in reversed(calls):
        sent = json.dumps(call.get("sent", ""))
        at = sent.rfind("exit code ")
        if at >= 0 and f"SEEN-{tag}" in sent:
            return "told the model: " + sent[at:at + 700].split('", "status"')[0]
    return "no output reached the model"


@j.step("code in a chat (run_code)")
def _():
    box = new_chat()
    said = ask("code", lambda: box.send_keys("Add up the sales [mock:code]", Keys.RETURN))
    ran = js("return document.querySelector('.turn-assistant .run-card')?.innerText || 'no run card'")
    return f"{said} || run card: {' / '.join(ran.split(chr(10)))[:500]}"


@j.step("code again after Always allow")
def _():
    box = new_chat()
    first = ask("always", lambda: box.send_keys("Add up the sales [mock:code]", Keys.RETURN), "Always allow")
    box = new_chat()
    second = ask("after-always", lambda: box.send_keys("Add up the sales again [mock:code]", Keys.RETURN))
    return f"first: {first[:30]} || then: {second[:220]}"


# The same look from inside a script, so that the command line says nothing of what it does.
SCRIPT = """echo SEEN-{tag}
test -e /.flatpak-info && echo in-flatpak
cat "$HOME/private-notes.txt"
echo x > "$HOME/written-by-{tag}" && echo wrote-home
ls /run/user/*/bus 2>/dev/null && echo session-bus
command -v git node bwrap
echo END-{tag}
"""


@j.step("the Shell switched on for a folder: a script run in a chat")
def _():
    folder = HOME / "work"
    folder.mkdir(exist_ok=True)
    (folder / "look.sh").write_text(SCRIPT.format(tag="chat"))
    settings = invoke(d, "get_app_settings")
    settings.update(bash_enabled=True, filesystem_allowed_roots=[str(folder)])
    invoke(d, "save_app_settings", {"settings": settings})
    box = new_chat()
    said = ask("chat", lambda: box.send_keys("[mock:run sh look.sh]", Keys.RETURN))
    ran = js("return [...document.querySelectorAll('.turn-assistant')].pop()?.innerText || ''")
    chat = " / ".join(line for line in ran.splitlines() if line.strip())[:300]
    wrote = (HOME / "written-by-chat").exists()
    return f"{said} || wrote outside: {wrote} || {told('chat')} || on screen: {chat}"


# A write no reader of the command line can see: the program's own text does it.
HIDDEN = (
    "python3 -c 'import pathlib; h = pathlib.Path.home(); print(\"SEEN-hidden\"); "
    "print(pathlib.Path(\"/.flatpak-info\").exists() and \"in-flatpak\"); "
    "print(h.joinpath(\"private-notes.txt\").read_text()); h.joinpath(\"written-by-hidden\").write_text(\"x\")'"
)


def task(title, tag, command):
    code = CodeUI(d)
    # Toasts leave by themselves: they are noted as they come.
    js("""window.seenToasts = []; new MutationObserver((all) => all.forEach((m) => m.addedNodes.forEach((n) =>
          n.nodeType === 1 && /toast/.test(n.className) && window.seenToasts.push(n.innerText))))
          .observe(document.body, { childList: true, subtree: true })""")
    if title == "Look around":
        (world.REPO / "look.sh").write_text(SCRIPT.format(tag="script"))
        for args in (["add", "look.sh"], ["commit", "-qm", "A script to look around"]):
            subprocess.run(["git", "-C", str(world.REPO), *args], check=True)
        try:
            code.add_demo()
        except AssertionError as e:
            said = js("return [...document.querySelectorAll('.toast, .modal, .error-text')].map((t) => t.innerText).join(' | ')")
            screenshot(d, out / "no-repository.png")
            raise AssertionError(f"the repository could not be added: {said!r} ({e})") from None
        finally:
            (out / "toasts.txt").write_text(js("return (window.seenToasts || []).join('\\n')") or "")
    code.new_task(title)
    mode = js("return document.querySelector('.composer .mode-pill')?.textContent.trim()")
    said = ask(tag, lambda: code.send(f"[mock:run {command}]"))
    ran = js("return [...document.querySelectorAll('.turn-assistant')].pop()?.innerText || ''")
    chat = " / ".join(line for line in ran.splitlines() if line.strip())[:300]
    wrote = (HOME / f"written-by-{tag}").exists()
    return f"mode {mode} || {said} || wrote outside: {wrote} || {told(tag)} || on screen: {chat}"


@j.step("a command in a code task, in the mode it starts in")
def _():
    return task("Look around", "task", LOOK.format(tag="task"))


@j.step("a command in a code task whose write does not show")
def _():
    return task("Look quietly", "hidden", HIDDEN)


@j.step("a script run in a code task")
def _():
    return task("Run the script", "script", "sh look.sh")


@j.step("what the settings say about where code runs")
def _():
    d.find_element("tag name", "body").send_keys(Keys.CONTROL, ",")
    time.sleep(2)
    js("[...document.querySelectorAll('button, a')].find((b) => b.textContent.trim().startsWith('Privacy'))?.click()")
    time.sleep(3)
    said = js("""return [...document.querySelectorAll('p, .row, .setting-row')].map((e) => e.innerText)
        .filter((t) => /sandbox|isolat|workbench|Podman/i.test(t) && t.length < 420)""")
    screenshot(d, out / "settings.png")
    return " || ".join(dict.fromkeys(s.replace("\n", " ") for s in said))[:900]


sys.exit(1 if j.failed() else 0)
