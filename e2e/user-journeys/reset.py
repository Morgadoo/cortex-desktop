"""Settings, General, "Reset and restart…" clears the connections and nothing else: chats and
artifacts, encrypted with a key kept in the same keychain, still open, and so do the AI services.

    python3 reset.py OUT before|after|later|gone|back on|off

With "Encrypt data on this computer" on or off (off, artifacts and the activity log stay encrypted).
`before` leaves the request the native dialog's button leaves; `after` runs in the next start of
Cortex, which carries it out. That start has already read the key, so only one more, `later`,
shows whether the key is still in the keychain.

`gone` runs with the key out of Cortex's reach, as for someone whose key an earlier version deleted:
nothing encrypted changes and no other key takes its place. With encryption on, one page says so in
place of the interface, and "Try again" starts Cortex again once the key is there; with it off only
the artifacts say it. With the key `back` it all opens."""
import hashlib
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, reply, reply_ends, restarts_by_itself, says_locked, text_of, until
from mock_model import CHART_REPLY

APP = "io.github.morgadoo.cortex-desktop"
PROFILE = Path(os.environ["XDG_CONFIG_HOME"]) / APP
SERVER = {"id": "trial", "display_name": "Trial", "transport": "stdio", "command": "false", "args": [], "env": {}, "secret_env": ["TRIAL_KEY"]}
# Saved with the key of the connection; `false` answers nothing, so the key itself is taken back.
CONNECTION = "mcp-trial:binding"
PROVIDER = {"vendor": "openai", "enabled": True, "apiKey": "sk-test-model",
            "baseUrl": os.environ["CORTEX_MOCK_URL"] + "/v1", "customModels": ["test-model"]}
KEPT = {"at-rest-key", "llm-provider:openai"}

VISIT, ENCRYPTED = sys.argv[2], sys.argv[3] == "on"
LOCKED = VISIT == "gone" and ENCRYPTED
d = connect(skip=False, first=".data-locked, .sidebar") if LOCKED else connect()
js = d.execute_script
j = Journey(f"reset-{sys.argv[3]}-{VISIT}", sys.argv[1], d)
SEALED = PROFILE.parent / "reset-sealed.json"
DATA_KEY, ASIDE = "at-rest-key", "put-aside"


def keychain(path, method, *args):
    command = ["gdbus", "call", "--session", "--dest", "org.freedesktop.secrets", "--object-path", path, "--method", method, *args]
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout


def secrets():
    """Each secret Cortex keeps in this run's own keychain: its name, and the item with its attributes."""
    found = keychain("/org/freedesktop/secrets", "org.freedesktop.Secret.Service.SearchItems", f"{{'service': '{APP}'}}")
    items = {}
    for item in re.findall(r"'(/org/freedesktop/secrets/[^']+)'", found):
        text = keychain(item, "org.freedesktop.DBus.Properties.Get", "org.freedesktop.Secret.Item", "Attributes")
        attributes = dict(re.findall(r"'([^']+)': '([^']*)'", text))
        items[attributes["username"].removeprefix("connector:local:")] = (item, attributes)
    return items


def rename(old, new):
    """Gives a secret another name, so that Cortex no longer finds it, or finds it again."""
    item, attributes = secrets()[old]
    pairs = ", ".join(f"'{k}': '{v}'" for k, v in {**attributes, "username": f"connector:local:{new}"}.items())
    keychain(item, "org.freedesktop.DBus.Properties.Set", "org.freedesktop.Secret.Item", "Attributes", f"<{{{pairs}}}>")
    assert new in secrets() and old not in secrets(), list(secrets())


def sealed():
    """Every encrypted file of the profile, by its path, with a digest of its bytes."""
    files = ((f, f.read_bytes()) for f in (PROFILE / "chat").rglob("*") if f.is_file())
    return {str(f.relative_to(PROFILE)): hashlib.sha256(data).hexdigest() for f, data in files if data.startswith(b"CRTXREST1\0")}


def before():
    @j.step("a chat with an encrypted artifact, an AI service and a connection with their keys")
    def _():
        box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
        box.click()
        box.send_keys("[mock:chart] Rainfall by month")
        box.send_keys(Keys.RETURN)
        reply(d, CHART_REPLY)
        reply_ends(d)
        until(lambda: invoke(d, "chat_list_canvases"), "the artifact")
        invoke(d, "chat_set_encryption", {"on": ENCRYPTED})
        invoke(d, "chat_save_provider", {"provider": PROVIDER})
        invoke(d, "save_mcp_server", {"server": SERVER})
        try:
            invoke(d, "connect_connector", {"connectorId": "mcp-trial", "credentials": {"env": {"TRIAL_KEY": "synthetic"}}})
        except AssertionError:
            pass
        assert KEPT | {CONNECTION} <= set(secrets()), list(secrets())

    @j.step("the reset is asked for")
    def _():
        (PROFILE / "reset-pending").write_text("local")


def after():
    @j.step("the connection is gone, with its key, and nothing else")
    def _():
        assert not (PROFILE / "reset-pending").exists(), "the reset did not run"
        assert not (PROFILE / "accounts" / "local" / "mcp_servers.json").exists(), "the connection is still there"
        left = set(secrets())
        assert not [name for name in left if name.startswith("mcp-")], left
        assert KEPT <= left, left

    opens("the chat and its artifact open as before")


def opens(title):
    @j.step(title)
    def _():
        status = invoke(d, "chat_encryption_status")
        assert status["enabled"] == ENCRYPTED and not status["locked"], status
        # The oldest: with encryption off, the chat written without the key is above it.
        link = until(lambda: js("return [...document.querySelectorAll('.sidebar .conv-link[data-chat-id]')].pop()"), "the chat in the list", 20)
        js("arguments[0].click()", link)
        until(lambda: CHART_REPLY in text_of(d, "main"), "the reply", 20)
        canvas = invoke(d, "chat_get_canvas", {"id": invoke(d, "chat_list_canvases")[0]["id"]})
        return canvas["title"]


def later():
    opens("they still open at the start after that one")


def gone():
    if ENCRYPTED:
        @j.step("with the key missing, one page says that the data is there and locked, and offers no new start")
        def _():
            says_locked(d, "The keychain answers, but the key is not in it.")

        @j.step("Try again without the key says that it is still locked")
        def _():
            js("document.querySelector('.data-locked details').open = true")
            click_text(d, "Try again", ".data-locked")
            until(lambda: "Still locked." in text_of(d, ".data-locked"), "the answer", 30)
            says_locked(d, "The keychain answers, but the key is not in it.")
    else:
        @j.step("with the key missing, the artifacts page says that they are locked")
        def _():
            until(lambda: js("return !!document.querySelector('.sidebar [data-nav=library]')"), "the Library in the sidebar")
            js("document.querySelector('.sidebar [data-nav=library]').click()")
            until(lambda: js("return !!document.querySelector('.library-tabs [data-tab=artifacts]')"), "the Library", 20)
            js("document.querySelector('.library-tabs [data-tab=artifacts]').click()")
            page = until(lambda: "Your artifacts are locked" in text_of(d, "main") and text_of(d, "main"), "the locked artifacts", 20)
            assert "The keychain answers, but the key is not in it." in page and "No artifacts yet" not in page, page
            js("document.querySelector('.sidebar [data-nav=new]').click()")

    @j.step("with the key missing, using Cortex changes no encrypted file and makes no other key")
    def _():
        assert DATA_KEY not in secrets(), list(secrets())
        for command, args in (("chat_list_conversations", {}), ("chat_list_canvases", {}), ("chat_set_encryption", {"on": True}),
                              ("chat_set_encryption", {"on": False})):
            try:
                invoke(d, command, args)
                assert command != "chat_set_encryption", f"encryption was changed without its key: {args}"
            except AssertionError as e:
                assert "error" in str(e), e
        # Setting a service up again is what the home page would lead to: refused or not, it must not write over the locked list.
        try:
            invoke(d, "chat_save_provider", {"provider": PROVIDER})
        except AssertionError as e:
            assert "error" in str(e), e
        if not ENCRYPTED:
            box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
            box.click()
            box.send_keys("[mock:chart] Written without the key")
            box.send_keys(Keys.RETURN)
        time.sleep(5)
        before, now = json.loads(SEALED.read_text()), sealed()
        changed = [f for f, digest in before.items() if now.get(f) != digest]
        assert before and not changed, changed
        assert DATA_KEY not in secrets(), "a new key was made"
        return f"{len(before)} encrypted files as they were"

    if ENCRYPTED:
        @j.step("with a key that does not open every file, Try again says so and changes nothing")
        def _():
            rename(ASIDE, DATA_KEY)
            file = PROFILE / next(iter(json.loads(SEALED.read_text())))
            whole = file.read_bytes()
            file.write_bytes(whole[:-1] + bytes([whole[-1] ^ 1]))
            try:
                click_text(d, "Try again", ".data-locked")
                until(lambda: "does not open all of them" in text_of(d, ".data-locked"), "the other cause", 30)
                says_locked(d, "It may be another key, or a file may be damaged.")
                j.shot("wrong-key")
            finally:
                file.write_bytes(whole)

        @j.step("once every file opens, Try again starts Cortex again")
        def _():
            restarts_by_itself(lambda: click_text(d, "Try again", ".data-locked"))


def back():
    opens("with the key back, the chat and its artifact open again")


{"before": before, "after": after, "later": later, "gone": gone, "back": back}[VISIT]()
try:
    d.quit()
except Exception:  # noqa: BLE001 — after a restart by itself, the driver has no app to close
    pass
if VISIT == "later" and not j.failed():
    rename(DATA_KEY, ASIDE)
    SEALED.write_text(json.dumps(sealed()))
if VISIT == "gone" and ASIDE in secrets():
    rename(ASIDE, DATA_KEY)
sys.exit(1 if j.failed() else 0)
