"""A tool the person wrote, whose test was signed with a key that the keychain no longer has: the
test is kept, marked as not checked, and replaced only after the person says so. With no keychain at
all nothing is saved, and the tool and its test stay as they were. Last, two things that were
cut or turned around: a folder's path in Arabic and the buttons of a page in a narrow window.

    python3 own_tools.py OUT

run.sh stops the run's keychain first, as for canvas_recovery.py."""
import json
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


@j.step("in Arabic a folder's path begins with its first slash")
def _():
    folder = Path(os.environ["HOME"]) / "sync"
    folder.mkdir(exist_ok=True)
    invoke(d, "chat_save_sync_settings", {"folder": str(folder), "everyMinutes": 0, "passphrase": "a long passphrase"})
    reload("ar")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    path = until(lambda: js("""const e = [...document.querySelectorAll('.settings .root-path')].find((e) => e.textContent === arguments[0]);
        if (!e) return null; e.scrollIntoView({ block: 'center' });
        const at = (i) => { const r = document.createRange(); r.setStart(e.firstChild, i); r.setEnd(e.firstChild, i + 1); return r.getBoundingClientRect().left };
        return [at(0), at(1), at(2)]""", str(folder)), "the folder of the sync", 15)
    assert path[0] < path[1] < path[2], f"the first slash is not first: {path}"
    time.sleep(1)
    js("[...document.querySelectorAll('.settings .root-path')].find((e) => e.textContent === arguments[0]).scrollIntoView({ block: 'center' })", str(folder))
    time.sleep(0.5)
    j.shot("path")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)


@j.step("in Arabic the test input reads from left to right, and the wait for the test is in Arabic")
def _():
    words = json.loads((Path(__file__).resolve().parents[2] / "src-tauri/i18n/ar.json").read_text())
    reload("ar")
    settings(words["Developer"], CARD)
    click_text(d, words["Edit"], CARD)
    until(lambda: js("return document.querySelectorAll('.modal textarea').length === 2"), "the editor", 10)
    assert js("return [...document.querySelectorAll('.modal input')].filter((e) => e.value === '{\"km\": 10}').map((e) => getComputedStyle(e).direction)") == ["ltr"]
    js("""window.waits = []; new MutationObserver(() => { const said = document.querySelector('.run-output')?.textContent; if (said) window.waits.push(said); })
          .observe(document.body, { subtree: true, childList: true, characterData: true })""")
    js("[...document.querySelectorAll('.modal input')].find((e) => e.value === '{\"km\": 10}').scrollIntoView({ block: 'center' })")
    j.shot("edit-ar")
    click_text(d, words["Test and save"], ".modal")
    until(lambda: js("return !document.querySelector('.modal textarea')"), "the tool to be saved", 15)
    assert js("return window.waits.includes(arguments[0])", words["Testing…"]), js("return window.waits")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)


@j.step("in a narrow window every button of Skills can be seen")
def _():
    for language in ("pt", "ar", "en"):
        reload(language)
        d.set_window_size(620, 840)
        js("document.querySelector('.sidebar [data-nav=library]').click()")
        until(lambda: js("return !!document.querySelector('.library-page')"), "the Library", 15)
        js("[...document.querySelectorAll('.library-page [role=tab]')].find((t) => [...arguments].includes(t.textContent.trim().replace(/\\s*\\d+$/, ''))).click()",
           {"pt": "Competências", "ar": "المهارات", "en": "Skills"}[language])
        seen = until(lambda: js("""const all = [...document.querySelectorAll('.library-body .page-header .page-actions .btn')];
            return all.length === 3 && all.map((b) => { const r = b.getBoundingClientRect(); return [b.textContent, r.left >= 0 && r.right <= innerWidth && b.contains(document.elementFromPoint(r.left + 4, r.top + r.height / 2)) && b.contains(document.elementFromPoint(r.right - 4, r.top + r.height / 2))] })"""), "the buttons", 10)
        assert all(ok for _, ok in seen), f"{language}: {seen}"
        j.shot(f"skills-{language}")


d.quit()
keyring.stop()
sys.exit(int(j.failed()))
