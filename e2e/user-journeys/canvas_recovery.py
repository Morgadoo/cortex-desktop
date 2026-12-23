"""An artifact asked for while the keychain cannot keep its key: the chat stops at the first failed
save and says what to fix, once; Continue asks the model nothing until it is fixed; then one
Continue in the same chat saves one encrypted version, still there after a restart. A model that
never sends the content is stopped after three attempts, with one error on the page. Last, with
"Encrypt data on this computer" on, Cortex starts with no default keychain, and then with none that
answers: one page says each in place of the chats, and "Try again" opens them once the key is back.

    python3 canvas_recovery.py OUT

run.sh gives it a session bus of its own with nothing on it (`CORTEX_E2E_KEYRING` is its throwaway
folder), so the journey starts and stops the Secret Service itself: first a keyring with no default
collection, then none at all, then one with an unlocked default."""
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, model_calls, reply, reply_ends, restarts_by_itself, says_locked, text_of, until, wait_for
from mock_model import CHART, CHART_REPLY

FOLDER = Path(os.environ["CORTEX_E2E_KEYRING"])
PROFILE = Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop"
STORE = PROFILE / "chat" / "artifact-store"
SEALED = b"CRTXREST1\0"
NOT_SAVED = "Artifact not saved"
MISSING = "Cortex could not find a default keychain."
UNAVAILABLE = "Cortex cannot access your system’s keychain."
GAVE_UP = "I stopped after three attempts without usable content."
CONTINUE = ".turn-assistant .error-card"


class Keyring:
    """gnome-keyring on this run's private bus, its files and control socket in a throwaway folder."""

    def __init__(self):
        self.process = None

    def start(self, unlocked):
        self.stop()
        env = {**os.environ, "HOME": str(FOLDER), "XDG_DATA_HOME": str(FOLDER), "XDG_RUNTIME_DIR": str(FOLDER)}
        env.pop("GNOME_KEYRING_CONTROL", None)
        command = ["gnome-keyring-daemon", "--foreground", "--components=secrets", f"--control-directory={FOLDER}"]
        self.process = subprocess.Popen(command + (["--unlock"] if unlocked else []), env=env, stdin=subprocess.PIPE,
                                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.process.stdin.write(b"cortex-e2e" if unlocked else b"")
        self.process.stdin.close()
        until(self.owned, "the Secret Service", 10)

    def stop(self):
        if self.process:
            self.process.terminate()
            self.process.wait(10)
            self.process = None
            until(lambda: not self.owned(), "the Secret Service to go", 10)

    @staticmethod
    def owned():
        ask = ["dbus-send", "--session", "--print-reply", "--dest=org.freedesktop.DBus", "/org/freedesktop/DBus",
               "org.freedesktop.DBus.NameHasOwner", "string:org.freedesktop.secrets"]
        return "boolean true" in subprocess.run(ask, capture_output=True, text=True, check=False).stdout


keyring = Keyring()
keyring.start(unlocked=False)
d = connect()
j = Journey("canvas-recovery", sys.argv[1], d)
chat = {}


def turns(marker):
    """How often the model was asked for this prompt's answer (titles and follow-ups are not streamed)."""
    return len([r for r in model_calls() if r["stream"] and marker in r["user"]])


def ask(text):
    d.execute_script("document.querySelector('.sidebar [data-nav=new]').click()")
    until(lambda: not d.execute_script("return !!document.querySelector('.turn-user')"), "an empty chat", 10)
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
    box.click()
    box.send_keys(text)
    box.send_keys(Keys.RETURN)


def latest():
    listed = invoke(d, "chat_list_conversations")
    return invoke(d, "chat_get_conversation", {"id": max(listed, key=lambda c: c["updatedAt"])["id"], "before": None})


def titles():
    return d.execute_script("return [...document.querySelectorAll('.turn-assistant .error-card strong')].map(e => e.innerText)")


def said_once(sentence):
    page = text_of(d, ".transcript") or text_of(d, "body")
    assert page.count(sentence) == 1, f"{sentence!r} shown {page.count(sentence)} times"


def continue_buttons():
    return d.execute_script("return [...document.querySelectorAll('button')].filter(b => b.offsetParent && b.textContent.trim() === 'Continue').length")


@j.step("no default keychain: the first failed save stops the turn and says what to fix once")
def _():
    ask("[mock:chart] Draw the rainfall chart")
    until(lambda: continue_buttons() and MISSING in text_of(d, "body"), "the stop and its cause", 45)
    saved = latest()
    chat["id"] = saved["id"]
    assert turns("[mock:chart]") == 1, f"the model was asked {turns('[mock:chart]')} times"
    said_once(MISSING)
    assert titles().count(NOT_SAVED) == 1, titles()
    assert continue_buttons() == 1
    assert saved["limitStop"]["limit"] == "storage", saved["limitStop"]
    assert not invoke(d, "chat_list_canvases")
    return "one request, one error, one Continue"


@j.step("Continue asks the model nothing while the keychain is unavailable")
def _():
    keyring.stop()
    # A toast goes away by itself: keep what each one said.
    d.execute_script("""window.toasts = []; new MutationObserver(list => list.forEach(m => m.addedNodes.forEach(n => {
        const t = n.nodeType === 1 && (n.matches('.toast') ? n : n.querySelector('.toast')); if (t) window.toasts.push(t.innerText);
    }))).observe(document.body, { childList: true, subtree: true });""")
    click_text(d, "Continue", CONTINUE)
    said = until(lambda: d.execute_script("return window.toasts"), "the refusal", 15)
    assert len(said) == 1 and UNAVAILABLE in said[0], said
    until(continue_buttons, "Continue to be available again", 10)
    assert turns("[mock:chart]") == 1, "the model was asked again"
    assert latest()["limitStop"]["limit"] == "storage"
    return "refused with the current cause, no request"


@j.step("one Continue after the repair saves one encrypted version in the same chat")
def _():
    keyring.start(unlocked=True)
    click_text(d, "Continue", CONTINUE)
    until(lambda: CHART_REPLY in text_of(d, ".turn-assistant"), "the chart", 45)
    tried = reply_ends(d)
    until(lambda: not latest().get("limitStop"), "the stop to clear", 10)
    canvases = invoke(d, "chat_list_canvases")
    assert len(canvases) == 1, canvases
    view = invoke(d, "chat_get_canvas", {"id": canvases[0]["id"]})
    assert [v["content"] for v in view["versions"]] == [CHART], view.get("versions")
    assert latest()["id"] == chat["id"] and not continue_buttons()
    files = [f for f in STORE.rglob("*") if f.is_file() and not f.name.endswith(".lock")]
    plain = [f.name for f in files if not f.read_bytes().startswith(SEALED)]
    assert files and not plain, f"not encrypted: {plain}"
    chat["canvas"] = canvases[0]["id"]
    # For the screenshot: the whole reply, from the failed attempt to the saved artifact.
    d.execute_script("document.querySelector('.turn-user').scrollIntoView({ block: 'start' })")
    time.sleep(1)
    return f"one version, {len(files)} sealed files; the reply ended {tried} after its words"


@j.step("three attempts without content stop with one error")
def _():
    ask("[mock:empty-chart] Draw the temperature chart")
    until(lambda: continue_buttons() and GAVE_UP in text_of(d, "body"), "the stop after three attempts", 45)
    assert turns("[mock:empty-chart]") == 3, turns("[mock:empty-chart]")
    said_once(GAVE_UP)
    assert titles().count(NOT_SAVED) == 1, titles()
    assert "<!doctype" not in text_of(d, "body").lower(), "the title was shown as text"
    assert "Wrote a canvas" not in text_of(d, "body"), "an earlier attempt reads as written"
    assert continue_buttons() == 1
    assert latest()["limitStop"]["limit"] == "loop"
    assert len(invoke(d, "chat_list_canvases")) == 1
    return "three requests, one error, nothing saved"


try:
    d.quit()
    time.sleep(3)
    d = connect()
    j.d = d

    @j.step("the artifact opens after a restart")
    def _():
        view = invoke(d, "chat_get_canvas", {"id": chat["canvas"]})
        assert [v["content"] for v in view["versions"]] == [CHART]
        # Both chats have the test model's title; the repaired one is the older, so it is listed last.
        rows = until(lambda: d.execute_script("return [...document.querySelectorAll('.sidebar *')].filter(e => !e.children.length && e.offsetParent && e.textContent.startsWith('Hello from the test model'))"), "the chats", 20)
        rows[-1].click()
        until(lambda: CHART_REPLY in text_of(d, ".transcript") and "Created an app" in text_of(d, ".transcript"), "the saved artifact in its chat", 20)
        assert not continue_buttons(), "the finished chat offers to resume"
        return "same single version, shown in its chat"

    invoke(d, "chat_set_encryption", {"on": True})
    d.quit()
    keyring.stop()
    # The keyring with the key is put aside: what is left has no default, as at the beginning.
    (FOLDER / "keyrings").rename(FOLDER / "keyrings-aside")
    keyring.start(unlocked=False)
    time.sleep(3)
    d = connect(skip=False, first=".data-locked, .sidebar")
    j.d = d

    @j.step("at the start, a system with no default keychain is said in place of the chats")
    def _():
        says_locked(d, "Your system has no default keychain at the moment.")

    @j.step("Try again says that the keychain does not answer when that is the cause by then")
    def _():
        keyring.stop()
        click_text(d, "Try again", ".data-locked")
        until(lambda: "Still locked." in text_of(d, ".data-locked"), "the answer", 40)
        says_locked(d, "The keychain is locked, or it does not answer.")

    @j.step("once the keychain answers, Try again starts Cortex again")
    def _():
        shutil.rmtree(FOLDER / "keyrings", ignore_errors=True)
        (FOLDER / "keyrings-aside").rename(FOLDER / "keyrings")
        keyring.start(unlocked=True)
        restarts_by_itself(lambda: click_text(d, "Try again", ".data-locked"))

    try:
        d.quit()
    except Exception:  # noqa: BLE001 — the driver has no app left to close
        pass
    d = connect()
    j.d = d

    @j.step("the chats are back")
    def _():
        until(lambda: len(d.execute_script("return [...document.querySelectorAll('.sidebar .conv-link[data-chat-id]')]")) == 2, "both chats", 20)
        assert len(invoke(d, "chat_list_canvases")) == 1
finally:
    try:
        d.quit()
    except Exception:  # noqa: BLE001 — already closed
        pass
    keyring.stop()
sys.exit(1 if j.failed() else 0)
