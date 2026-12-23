"""Settings, General, "Reset and restart…" clears the connections and nothing else: chats and
artifacts, encrypted with a key kept in the same keychain, still open, and so do the AI services.

    python3 reset.py OUT before|after|later|gone|back on|off

With "Encrypt data on this computer" on or off (off, artifacts and the activity log stay encrypted).
`before` leaves the request the native dialog's button leaves; `after` runs in the next start of
Cortex, which carries it out. That start has already read the key, so only one more, `later`,
shows whether the key is still in the keychain.

`gone` runs with the key out of Cortex's reach, as for someone whose key an earlier version deleted:
nothing encrypted changes and no other key takes its place, so with the key `back` it all opens."""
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

from common import Journey, connect, invoke, reply, text_of, until
from mock_model import CHART_REPLY

APP = "io.github.morgadoo.cortex-desktop"
PROFILE = Path(os.environ["XDG_CONFIG_HOME"]) / APP
SERVER = {"id": "trial", "display_name": "Trial", "transport": "stdio", "command": "false", "args": [], "env": {}, "secret_env": ["TRIAL_KEY"]}
# Saved with the key of the connection; `false` answers nothing, so the key itself is taken back.
CONNECTION = "mcp-trial:binding"
PROVIDER = {"vendor": "openai", "enabled": True, "apiKey": "sk-test-model",
            "baseUrl": os.environ["CORTEX_MOCK_URL"] + "/v1", "customModels": ["test-model"]}
KEPT = {"at-rest-key", "llm-provider:openai"}

d = connect()
js = d.execute_script
VISIT, ENCRYPTED = sys.argv[2], sys.argv[3] == "on"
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
    @j.step("with the key missing, using Cortex changes no encrypted file and makes no other key")
    def _():
        # The list of AI services cannot be read either. Without a model on this computer, the home page
        # then offers to set one up in place of the message box.
        until(lambda: d.find_elements(By.CSS_SELECTOR, "textarea.composer-input, .home-setup"), "the message box or the set-up card")
        assert DATA_KEY not in secrets(), list(secrets())
        for command, args in (("chat_list_conversations", {}), ("chat_list_canvases", {}), ("chat_set_encryption", {"on": True}),
                              ("chat_set_encryption", {"on": False})):
            try:
                invoke(d, command, args)
                assert command != "chat_set_encryption", f"encryption was changed without its key: {args}"
            except AssertionError as e:
                assert "error" in str(e), e
        # Setting a service up again is what that card leads to: refused or not, it must not write over the locked list.
        try:
            invoke(d, "chat_save_provider", {"provider": PROVIDER})
        except AssertionError as e:
            assert "error" in str(e), e
        for box in d.find_elements(By.CSS_SELECTOR, "textarea.composer-input"):
            box.click()
            box.send_keys("[mock:chart] Written without the key")
            box.send_keys(Keys.RETURN)
        time.sleep(5)
        before, now = json.loads(SEALED.read_text()), sealed()
        changed = [f for f, digest in before.items() if now.get(f) != digest]
        assert before and not changed, changed
        assert DATA_KEY not in secrets(), "a new key was made"
        return f"{len(before)} encrypted files as they were"


def back():
    opens("with the key back, the chat and its artifact open again")


{"before": before, "after": after, "later": later, "gone": gone, "back": back}[VISIT]()
d.quit()
if VISIT == "later" and not j.failed():
    rename(DATA_KEY, ASIDE)
    SEALED.write_text(json.dumps(sealed()))
if VISIT == "gone":
    rename(ASIDE, DATA_KEY)
sys.exit(1 if j.failed() else 0)
