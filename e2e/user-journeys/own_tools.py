"""A tool the person wrote, whose test was signed with a key that the keychain no longer has: the
test is kept, marked as not checked, and replaced only after the person says so. With no keychain at
all nothing is saved, and the tool and its test stay as they were.

    python3 own_tools.py OUT

run.sh stops the run's keychain first, as for canvas_recovery.py."""
import os
import subprocess
import sys
import time
from pathlib import Path

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, Keyring, click_text, connect, invoke, text_of, until

SCRIPT = "function main(args) { return args.km * %d; }"
CARD = "[data-setting=your-tools]"
ASKS = "With {\"km\":10}, it now gives 30 instead of 20."

keyring = Keyring(Path(os.environ["CORTEX_E2E_KEYRING"]))
keyring.start(unlocked=True)
d = connect()
j = Journey("own-tools", sys.argv[1], d)


def js(script, *args):
    return d.execute_script(script, *args)


def reload(language="en"):
    js("localStorage.setItem('cortex.showAdvanced', 'on'); localStorage.setItem('cortex.uiLanguage', arguments[0]); window.before = true; location.reload()", language)
    until(lambda: js("return !window.before && !!document.querySelector('.sidebar [data-nav=new]')"), "the window", 20)


def settings(section, card):
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: text_of(d, ".settings-nav-list"), "Settings", 10)
    click_text(d, section, ".settings-nav-list")
    until(lambda: text_of(d, card), card, 15)
    js("document.querySelector(arguments[0]).scrollIntoView({ block: 'center' })", card)


def tool():
    return next(t for t in invoke(d, "chat_script_tools") if t["name"] == "double_it")


def edit(factor):
    click_text(d, "Edit", CARD)
    until(lambda: js("return document.querySelectorAll('.modal textarea').length === 2"), "the editor", 10)
    js("document.querySelectorAll('.modal textarea')[1].value = arguments[0]", SCRIPT % factor)


def save():
    click_text(d, "Test and save", ".modal")


@j.step("a tool is written, tested and on, with its test signed")
def _():
    reload()
    made = invoke(d, "chat_write_script_tool", {"tool": {
        "name": "double_it", "description": "Doubles the kilometres.", "parameters": {"type": "object"},
        "script": SCRIPT % 2, "testArgs": {"km": 10}, "hosts": [], "replace": None}})
    assert made == {"on": "20"}, made
    assert tool()["status"] == "active" and not tool()["uncheckedTest"]


@j.step("a changed result is refused in plain words, and the cause is under Details")
def _():
    settings("Developer", CARD)
    edit(3)
    save()
    card = until(lambda: text_of(d, ".modal .action-failure"), "the refusal", 15)
    assert "The tool was not turned on" in card and "no longer gives the result of its test" in card, card
    assert "regression" not in card and "promoted" not in card, card
    j.shot("refused")
    edit_back = SCRIPT % 2
    js("document.querySelectorAll('.modal textarea')[1].value = arguments[0]", edit_back)
    save()
    until(lambda: tool()["status"] == "active" and not js("return !!document.querySelector('.modal textarea')"), "the tool on again", 15)


def stored():
    return (Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop/chat/script-tools/double_it.json").read_bytes()


def opened_again(between):
    """Cortex closes, `between` happens to the keychain, and it opens."""
    global d
    d.quit()
    time.sleep(2)
    between()
    d = connect()
    j.d = d
    reload()
    settings("Developer", CARD)


@j.step("with no keychain at all nothing is saved, and the tool and its test stay as they were")
def _():
    before = stored()
    opened_again(keyring.stop)
    edit(3)
    save()
    said = until(lambda: text_of(d, ".modal .action-failure"), "the refusal", 15)
    assert "The tool was not turned on" in said and "Make sure it is running and unlocked" in said and "/" not in said, said
    j.shot("no-keychain")
    assert stored() == before, "the tool was changed"


def key_lost():
    keyring.start(unlocked=True)
    subprocess.run(["secret-tool", "clear", "username", "connector:local:tool-signing-key"], check=True)


@j.step("with the key lost, the person is asked before the earlier test is replaced, and can keep it")
def _():
    opened_again(key_lost)
    edit(3)
    save()
    asked = until(lambda: "Replace the earlier test?" in text_of(d, ".modal") and text_of(d, ".modal"), "the question", 15)
    assert ASKS in asked and "does not rely on it" in asked, asked
    j.shot("asked")
    assert tool()["status"] == "candidate", "it is on before the answer"
    click_text(d, "Keep the test", ".modal")
    until(lambda: "It is saved, and stays off" in text_of(d, ".modal .action-failure"), "what keeping it means", 10)
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    row = until(lambda: "Test not checked" in text_of(d, CARD) and text_of(d, CARD), "the mark in the list", 10)
    assert "asks you before it replaces it" in row, row
    assert tool()["status"] == "candidate" and tool()["uncheckedTest"]
    j.shot("kept")


@j.step("once the person says so the new result is the test, and the mark goes")
def _():
    edit(3)
    save()
    until(lambda: "Replace the earlier test?" in text_of(d, ".modal"), "the question", 15)
    click_text(d, "Replace the test", ".modal")
    until(lambda: tool()["status"] == "active", "the tool on", 15)
    assert not tool()["uncheckedTest"]
    until(lambda: "Test not checked" not in text_of(d, CARD), "the mark to go", 10)


d.quit()
keyring.stop()
sys.exit(int(j.failed()))
