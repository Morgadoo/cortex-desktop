"""Settings, General, "Reset and restart…" clears the connections and nothing else: chats and
artifacts, encrypted with a key kept in the same keychain, still open, and so do the AI services.

    python3 reset.py OUT before|after|later

`before` leaves the request the native dialog's button leaves; `after` runs in the next start of
Cortex, which carries it out. That start has already read the key, so only one more, `later`,
shows whether the key is still in the keychain."""
import os
import re
import subprocess
import sys
from pathlib import Path

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, invoke, reply, screenshot, text_of, until
from mock_model import CHART_REPLY

APP = "io.github.morgadoo.cortex-desktop"
PROFILE = Path(os.environ["XDG_CONFIG_HOME"]) / APP
SERVER = {"id": "trial", "display_name": "Trial", "transport": "stdio", "command": "false", "args": [], "env": {}, "secret_env": ["TRIAL_KEY"]}
# Saved with the key of the connection; `false` answers nothing, so the key itself is taken back.
CONNECTION = "mcp-trial:binding"
KEPT = {"at-rest-key", "llm-provider:openai"}

d = connect()
js = d.execute_script
j = Journey(f"reset-{sys.argv[2]}", sys.argv[1], d)


def keychain(path, method, *args):
    command = ["gdbus", "call", "--session", "--dest", "org.freedesktop.secrets", "--object-path", path, "--method", method, *args]
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout


def saved():
    """The names of the secrets Cortex keeps in this run's own keychain."""
    found = keychain("/org/freedesktop/secrets", "org.freedesktop.Secret.Service.SearchItems", f"{{'service': '{APP}'}}")
    names = set()
    for item in re.findall(r"'(/org/freedesktop/secrets/[^']+)'", found):
        attributes = keychain(item, "org.freedesktop.DBus.Properties.Get", "org.freedesktop.Secret.Item", "Attributes")
        names.add(re.search(r"'username': '([^']+)'", attributes)[1].removeprefix("connector:local:"))
    return names


def before():
    @j.step("a chat with an artifact, all encrypted, an AI service and a connection with their keys")
    def _():
        box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
        box.click()
        box.send_keys("[mock:chart] Rainfall by month")
        box.send_keys(Keys.RETURN)
        reply(d, CHART_REPLY)
        until(lambda: invoke(d, "chat_list_canvases"), "the artifact")
        invoke(d, "chat_set_encryption", {"on": True})
        invoke(d, "chat_save_provider", {"provider": {"vendor": "openai", "enabled": True, "apiKey": "sk-test-model",
                                                      "baseUrl": os.environ["CORTEX_MOCK_URL"] + "/v1", "customModels": ["test-model"]}})
        invoke(d, "save_mcp_server", {"server": SERVER})
        try:
            invoke(d, "connect_connector", {"connectorId": "mcp-trial", "credentials": {"env": {"TRIAL_KEY": "synthetic"}}})
        except AssertionError:
            pass
        assert KEPT | {CONNECTION} <= saved(), saved()

    @j.step("the reset is asked for")
    def _():
        (PROFILE / "reset-pending").write_text("local")


def after():
    @j.step("the connection is gone, with its key, and nothing else")
    def _():
        assert not (PROFILE / "reset-pending").exists(), "the reset did not run"
        connectors = invoke(d, "list_connectors")
        assert "mcp-trial" not in str(connectors), connectors
        left = saved()
        assert not [name for name in left if name.startswith("mcp-")], left
        assert KEPT <= left, left

    opens("the chat and its artifact open as before")


def opens(title):
    @j.step(title)
    def _():
        status = invoke(d, "chat_encryption_status")
        assert status["enabled"] and not status["locked"], status
        link = until(lambda: js("return document.querySelector('.sidebar .conv-link[data-chat-id]')"), "the chat in the list", 20)
        js("arguments[0].click()", link)
        until(lambda: CHART_REPLY in text_of(d, "main"), "the reply", 20)
        canvas = invoke(d, "chat_get_canvas", {"id": invoke(d, "chat_list_canvases")[0]["id"]})
        screenshot(d, j.out / "reset-chat.png")
        return canvas["title"]


def later():
    opens("they still open at the start after that one")


{"before": before, "after": after, "later": later}[sys.argv[2]]()
d.quit()
sys.exit(1 if j.failed() else 0)
