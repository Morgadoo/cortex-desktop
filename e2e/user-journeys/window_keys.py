"""The keyboard stays in the window that is open, and fields of code, addresses and commands read
from left to right in Arabic: with real keys.

    python3 window_keys.py OUT

Shift+Tab from the first control of a window goes to its last, and Tab from there to the first.
WebKitGTK gives Shift+Tab no name, and keeps the boxes of what a folded section hides: with
either, the focus went to the page behind."""
import json
import sys
import time
from pathlib import Path

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, text_of, until

d = connect()
js = d.execute_script
j = Journey("window-keys", sys.argv[1], d)
TOP = "[...document.querySelectorAll('.modal-backdrop:not(.leaving) .modal')].at(-1)"
AT = f"""const a = document.activeElement, top = {TOP};
         return [a.closest('.popover') ? 'menu' : a.closest('.welcome') ? 'welcome' : top?.contains(a) ? 'window' : 'OUTSIDE',
                 (a.getAttribute('aria-label') || a.title || a.placeholder || a.textContent || a.tagName).trim().slice(0, 40)]"""
SEARCH = ".modal .settings-search"


def tab(back=False):
    keys = ActionChains(d)
    (keys.key_down(Keys.SHIFT).send_keys(Keys.TAB).key_up(Keys.SHIFT) if back else keys.send_keys(Keys.TAB)).perform()
    return js(AT)


def escape():
    ActionChains(d).send_keys(Keys.ESCAPE).perform()
    time.sleep(0.5)


def reload(language="en", advanced="off"):
    js("localStorage.setItem('cortex.showAdvanced', arguments[0]); localStorage.setItem('cortex.uiLanguage', arguments[1]); window.before = true; location.reload()", advanced, language)
    until(lambda: js("return !window.before && !!document.querySelector('.sidebar [data-nav=new]')"), "the window", 20)
    time.sleep(1)


def settings():
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: text_of(d, ".settings-nav-list"), "Settings", 10)
    time.sleep(0.5)


def sections():
    return js("return [...document.querySelectorAll('.settings-nav-list button')].map((b) => b.textContent.trim())")


def section(name):
    js("[...document.querySelectorAll('.settings-nav-list button')].find((b) => b.textContent.trim() === arguments[0]).click()", name)
    time.sleep(1)


def round_trip(first):
    """From the first control back to the last, and on to the first again. What went wrong, if anything."""
    js("arguments[0].focus()", first)
    last = tab(back=True)
    if last[0] == "OUTSIDE" or js("return document.activeElement === arguments[0]", first):
        return f"back to {last}"
    again = tab()
    return None if js("return document.activeElement === arguments[0]", first) else f"from {last} on to {again}"


@j.step("in every section of Settings, with and without what is advanced")
def _():
    wrong, seen = [], 0
    for advanced in ("off", "on"):
        reload(advanced=advanced)
        settings()
        for name in sections():
            section(name)
            went = round_trip(d.find_element(By.CSS_SELECTOR, SEARCH))
            seen += 1
            if went:
                wrong.append(f"{name}, advanced {advanced}: {went}")
        escape()
    assert not wrong, wrong
    return f"{seen} sections"


@j.step("once round a window by Tab never leaves it, also past a section that is folded")
def _():
    reload()
    settings()
    section("Profile")
    js("document.querySelector(arguments[0]).focus()", SEARCH)
    went = [tab() for _ in range(40)]
    assert all(at[0] == "window" for at in went), [at for at in went if at[0] != "window"]
    assert any("Show advanced options for this section" in at[1] for at in went), went
    escape()


@j.step("in a window over another one, and the focus goes back to what opened it")
def _():
    reload(advanced="on")
    settings()
    section("Developer")
    js("const b = [...document.querySelectorAll('.modal button')].find((b) => b.textContent.trim() === 'New tool'); b.focus(); b.click()")
    until(lambda: js("return document.querySelectorAll('.modal-backdrop:not(.leaving)').length") == 2, "the second window", 5)
    wrong = round_trip(js(f"return {TOP}.querySelector('button')"))
    assert not wrong, wrong
    escape()
    assert js(AT) == ["window", "New tool"], js(AT)
    escape()


@j.step("in a menu over a window Tab goes through the menu and then to the window")
def _():
    js("document.querySelector('.sidebar [data-nav=agents]').click()")
    until(lambda: js("return !!document.querySelector('.sidebar [title=\"New agent\"]')"), "the agents", 10)
    js("document.querySelector('.sidebar [title=\"New agent\"]').click()")
    time.sleep(1)
    click_text(d, "Advanced", ".modal")
    until(lambda: js("return !!document.querySelector('.modal .project-title-icon')"), "the whole form", 10)
    js("const b = document.querySelector('.modal .project-title-icon'); b.focus(); b.click()")
    until(lambda: js(AT)[0] == "menu", "the menu", 5)
    went = [tab() for _ in range(3)]
    assert all(at[0] == "menu" for at in went), went
    js("[...document.querySelectorAll('.popover button')].at(-1).focus()")
    assert tab()[0] == "window", js(AT)
    until(lambda: not js("return !!document.querySelector('.popover:not(.leaving)')"), "the menu to close", 5)
    escape()


@j.step("in the first-run welcome")
def _():
    reload(advanced="on")
    settings()
    section("Profile")
    click_text(d, "Set up again", ".modal")
    until(lambda: js("return !!document.querySelector('.welcome h1')"), "the welcome", 10)
    time.sleep(0.6)
    wrong = round_trip(js("return document.querySelector('.welcome-top button')"))
    assert not wrong, wrong
    js("document.querySelector('.welcome-top button').click()")
    time.sleep(0.5)


@j.step("in Arabic what is written in a field reads the right way")
def _():
    words = json.loads((Path(__file__).resolve().parents[2] / "src-tauri/i18n/ar.json").read_text())
    reload("ar", "on")
    settings()
    section(words["Developer"])
    js("[...document.querySelectorAll('.modal button')].find((b) => b.textContent.trim() === arguments[0]).click()", words["New tool"])
    time.sleep(0.8)
    fields = f"[...{TOP}.querySelectorAll('.input')]"
    js(f"""const [name, description] = {fields}; name.value = 'double_it'; description.value = 'Doubles the kilometres.';""")
    time.sleep(0.3)
    way = js(f"return {fields}.map((e) => getComputedStyle(e).direction)")
    j.shot("edit-tool")
    js(f"{TOP}.querySelectorAll('.input')[5].scrollIntoView({{ block: 'center' }})")
    time.sleep(0.3)
    j.shot("edit-tool-end")
    assert way == ["ltr"] * 6, way
    js(f"{fields}[1].value = 'تضاعف الكيلومترات.'")
    time.sleep(0.3)
    assert js(f"return getComputedStyle({fields}[1]).direction") == "rtl", "a description in Arabic"
    escape()
    wrong = []
    for name in sections():
        section(name)
        js("document.querySelectorAll('.modal details').forEach((e) => (e.open = true))")
        time.sleep(0.2)
        wrong += js("""return [...document.querySelectorAll('.modal input')].filter((e) => /https?:|\\/v1/.test(e.value + e.placeholder) && getComputedStyle(e).direction !== 'ltr').map((e) => e.value || e.placeholder)""")
        if name == words["Search and documents"]:
            j.shot("addresses")
    assert not wrong, wrong


d.quit()
sys.exit(int(j.failed()))
