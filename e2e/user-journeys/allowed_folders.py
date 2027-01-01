"""The folders a person allowed (change `allowed-folder-places`): each is used, and shown, at its real
place.

    python3 allowed_folders.py OUT prepare    # the folders and the settings of an earlier version
    python3 allowed_folders.py OUT run

The profile holds what a version before this change saved: a list of paths for Code chats, one of
them through a link of the person's own, and one folder that every chat can read. The step that
chooses another folder types its path into the system's own picker, with `xdotool`; without it the
step is left out."""
import json
import os
import pathlib
import shutil
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, screenshot, text_of, until, wait_for, pick

HOME = pathlib.Path(os.environ["HOME"])
WORK, GARDEN, DISK, SHELF, OTHER = (HOME / name for name in ("work", "garden", "disk", "shelf", "other"))
LINKED = SHELF / "plans"
CHOSEN = HOME / "drafts"  # a link to OTHER
PLANS = DISK / "plans"
REPLACED = "This is no longer the folder that was allowed"

if sys.argv[2] == "prepare":
    for folder in (WORK, GARDEN, PLANS, OTHER):
        folder.mkdir(parents=True)
    (OTHER / "a.txt").write_text("another folder\n")
    SHELF.symlink_to(DISK)
    CHOSEN.symlink_to(OTHER)
    config = pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop"
    account = config / "accounts" / "local"
    account.mkdir(parents=True)
    kept = {"code_folders": [str(WORK), str(LINKED)], "filesystem_allowed_roots": [str(GARDEN)]}
    (account / "settings.json").write_text(json.dumps(kept))
    sys.exit()

d = connect()
j = Journey("allowed-folders", sys.argv[1], d)
js = d.execute_script
qs = lambda css: d.find_elements(By.CSS_SELECTOR, css)


def shot(name):
    time.sleep(0.6)
    screenshot(d, j.out / f"allowed-folders-{name}.png")


def settings():
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: qs(".settings-nav"), "Settings", 10)
    js("[...document.querySelectorAll('.settings-nav-list button')].find((b) => /Privacy|الخصوصية/.test(b.textContent)).click()")
    until(lambda: qs(".root-list .root-row"), "the folders", 10)
    js("document.querySelector('.root-list').scrollIntoView({ block: 'start' })")


def close_settings():
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: not qs(".settings-nav"), "Settings to close", 10)


def rows():
    """Each folder of the list: its path, what the row says of it, and its buttons."""
    return js("""const out = {};
                 for (const row of document.querySelectorAll('.root-list .root-row')) {
                     const text = (css) => [...row.querySelectorAll(css)].map((e) => e.textContent.trim());
                     out[text('.root-path')[0]] = { badge: text('.badge, .status-badge')[0] || '', says: text('small').join(' '),
                                                    does: text('button').filter(Boolean) };
                 }
                 return out;""")


def fits(width):
    """Whether the list stays inside its card in a window of `width`."""
    d.set_window_size(width, 840)
    time.sleep(0.6)
    js("document.querySelector('.root-list').scrollIntoView({ block: 'start' })")
    seen = js("""const card = document.querySelector('.root-list').closest('.card').getBoundingClientRect();
                 const out = [...document.querySelectorAll('.root-list *')].filter((e) => {
                     const r = e.getBoundingClientRect(); return r.width && (r.left < card.left - 1 || r.right > card.right + 1); });
                 return out.map((e) => e.className || e.tagName);""")
    assert not seen, seen


def reopen():
    d.refresh()
    until(lambda: qs(".sidebar [data-nav]"), "the app", 20)


def theme(name):
    """The app in another theme, opened again."""
    js("localStorage.setItem('theme', arguments[0])", name)
    reopen()
    until(lambda: js("return document.documentElement.dataset.theme") == name, f"the {name} theme", 10)


def ask_in(folder, text):
    """Sends `text` in a new Code chat whose folder is `folder`."""
    js("localStorage.setItem('workdir', arguments[0]); localStorage.setItem('cortex.worktree', 'off'); localStorage.setItem('cortex.showAdvanced', 'on')", str(folder))
    reopen()
    until(lambda: qs(".sidebar [data-nav='code']"), "the app", 20)
    js("document.querySelector(\".sidebar [data-nav='code']\").click()")
    box = until(lambda: qs("textarea.composer-input")[0], "the composer", 10)
    box.click()
    box.send_keys(text, Keys.RETURN)


@j.step("a folder that was allowed through a link is asked about once, with the folder it leads to")
def _():
    question = lambda: "Is this the folder you allowed?" in text_of(d, ".modal") and text_of(d, ".modal")
    said = until(question, "the question", 20)
    assert str(LINKED) in said and str(PLANS) in said, said
    assert str(WORK) not in said, "a folder with no link on the way needs no question"
    shot("question-light")
    theme("dark")
    until(question, "the question, not answered yet", 20)
    shot("question-dark")
    theme("light")
    until(question, "the question, not answered yet", 20)
    click_text(d, "Leave it off", ".modal")
    until(lambda: not qs(".modal"), "the question to close", 10)
    reopen()
    assert not wait_for(question, 4), "it asked again"
    return "asked once; it stays off"


@j.step("Settings lists the folders of both kinds at their real place, and what to do about each")
def _():
    settings()
    listed = rows()
    assert set(listed) == {str(GARDEN), str(WORK), str(PLANS)}, listed
    assert not listed[str(GARDEN)]["badge"] and not listed[str(WORK)]["badge"], listed
    off = listed[str(PLANS)]
    assert off["badge"] == "Off" and "Turn on" in off["does"] and str(LINKED) in off["says"], off
    shot("list-light")
    theme("dark")
    settings()
    shot("list-dark")
    theme("light")
    settings()
    fits(720)
    shot("list-narrow")
    d.set_window_size(1280, 840)
    click_text(d, "Turn on", ".root-list")
    until(lambda: not rows()[str(PLANS)]["badge"], "the folder to be on", 10)
    close_settings()
    return off["says"]


@j.step("a Code chat works in the folder that was confirmed")
def _():
    invoke(d, "set_connector_enabled", {"connectorId": "bash", "enabled": True})
    ask_in(PLANS, "Note it. [mock:run echo kept > note.txt]")
    # Where nothing isolates commands, a card asks first.
    until(lambda: (PLANS / "note.txt").exists() or qs(".approval-card"), "the command", 60)
    if qs(".approval-card"):
        click_text(d, "Continue", ".approval-card")
    until(lambda: (PLANS / "note.txt").exists(), "the note", 30)
    until(lambda: not qs(".turn.live"), "the turn to end", 30)
    return "the command ran there"


@j.step("with something else in its place, a chat does not start there and says what to do")
def _():
    PLANS.rename(DISK / "kept")
    PLANS.symlink_to(OTHER)
    ask_in(PLANS, "Read it. [mock:run cat a.txt; echo x > made.txt]")
    said = until(lambda: REPLACED in text_of(d, "body") and text_of(d, "body"), "the refusal", 30)
    assert "choose the folder again" in said, said
    shot("refused")
    assert [f.name for f in OTHER.iterdir()] == ["a.txt"]
    settings()
    changed = rows()[str(PLANS)]
    assert changed["badge"] == "Changed" and "Choose again" in changed["does"], changed
    shot("changed")
    close_settings()
    PLANS.unlink()
    (DISK / "kept").rename(PLANS)
    settings()
    assert not rows()[str(PLANS)]["badge"], "the same folder is back"
    close_settings()
    return changed["says"]


if shutil.which("xdotool"):
    @j.step("before a folder's first use for Code chats, the question names it and what was chosen")
    def _():
        js("document.querySelector(\".sidebar [data-nav='code']\").click()")
        until(lambda: qs(".folder-pick"), "the Code home", 10)
        js("document.querySelector('.folder-pick').click()")
        pick(CHOSEN)
        said = until(lambda: "Use this folder for Code chats?" in text_of(d, ".modal") and text_of(d, ".modal"), "the question", 15)
        assert str(OTHER) in said and str(CHOSEN) in said, said
        shot("first-use")
        click_text(d, "Allow", ".modal")
        until(lambda: not qs(".modal"), "the question to close", 10)
        settings()
        added = rows()[str(OTHER)]
        assert not added["badge"] and str(CHOSEN) in added["says"], added
        close_settings()
        return "both paths are in the question, and the folder is allowed at its real place"


@j.step("Commands are set up in a small dialog, with the folder they run in, and are ready after it")
def _():
    commands = lambda: js("return [...document.querySelectorAll('.connector')].find((r) => r.querySelector('strong')?.textContent.trim() === 'Commands')")

    def says(ready, seconds=15):
        """What the row says once `ready` holds. Read from the page, as the click below does:
        once the driver's own text had no button for 15 s and the picture taken next showed it."""
        read = lambda: js("return arguments[0]?.querySelector('summary').textContent ?? '(no row)'", commands())
        began = time.time()
        assert wait_for(lambda: ready(read()), seconds), f"after {seconds}s the row of Commands says {read()!r}"
        return f"{time.time() - began:.1f}s"

    # An earlier step turned them on; a person who never did starts here.
    invoke(d, "set_connector_enabled", {"connectorId": "bash", "enabled": False})
    js("document.querySelector(\".sidebar [data-nav='connections']\").click()")
    asked = says(lambda text: "Commands" in text and "Set up" in text)
    js("[...arguments[0].querySelectorAll('button')].find((b) => b.textContent.trim() === 'Set up').click()", commands())
    said = until(lambda: text_of(d, ".dialog-small"), "the dialog", 10)
    assert str(GARDEN) in said and "Add folder" in said, said
    assert len(qs(".dialog-small input[type=checkbox]")) == 1, "one switch is all it asks"
    shot("commands")
    js("document.querySelector('.dialog-small input[type=checkbox]').click()")
    click_text(d, "Done", ".dialog-small")
    says(lambda text: "Commands" in text and "Set up" not in text)
    assert invoke(d, "get_app_settings")["bash_enabled"]
    shot("commands-ready")
    return f"ready with one switch; the row asked for it after {asked}"


@j.step("in Arabic the list reads from right to left and its paths from left to right")
def _():
    js("localStorage.setItem('cortex.uiLanguage', 'ar'); location.reload()")
    until(lambda: js("return document.documentElement.dir") == "rtl" and qs(".sidebar [data-nav]"), "Arabic", 30)
    settings()
    fits(1280)
    shot("list-arabic")
    way = js("return getComputedStyle(document.querySelector('.root-path')).direction")
    return f"paths are {way}"


@j.step("a library names each folder that it no longer updates, in a narrow window, in German and in Arabic")
def _():
    house = HOME / "the papers of the whole house since the first year" / "plans and drawings"
    folders = [house / side / "notes" for side in ("north side", "south side")]
    for folder in folders:
        folder.mkdir(parents=True)
    library = invoke(d, "chat_create_library", {"name": "House", "description": ""})["id"]
    chat = pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop/chat"
    kept = chat / "libraries" / library / "library.json"
    kept.write_text(json.dumps({**json.loads(kept.read_text()), "folders": [str(f) for f in folders]}))
    for folder in folders:
        folder.rmdir()
        folder.symlink_to(OTHER)
    assert len(invoke(d, "chat_sync_library", {"id": library})["replaced"]) == 2
    d.set_window_size(720, 840)
    for language in ("de", "ar"):
        js("localStorage.setItem('cortex.uiLanguage', arguments[0])", language)
        reopen()
        until(lambda: js("return document.documentElement.lang").startswith(language), language, 20)
        js("document.querySelector(\".sidebar [data-nav='library']\").click()")
        until(lambda: qs(".library-tabs [data-tab='files']"), "the Library", 15)
        js("document.querySelector(\".library-tabs [data-tab='files']\").click()")
        until(lambda: len(qs(".folder-list .doc-row")) == 2, "both folders", 15)
        js("document.querySelector('.folder-list').scrollIntoView({ block: 'center' })")
        # A name that is there and has no room is not seen.
        seen = js("""return [...document.querySelectorAll('.folder-list .doc-row')].map((row) => {
                         const edge = row.getBoundingClientRect();
                         const whole = (e) => e.clientWidth > 0 && e.scrollWidth <= e.clientWidth && e.getBoundingClientRect().left >= edge.left && e.getBoundingClientRect().right <= edge.right;
                         return [...row.querySelectorAll('*')].filter((e) => !e.children.length && whole(e)).map((e) => e.textContent); });""")
        for folder, texts in zip(folders, seen):
            assert str(folder) in texts, (language, texts)
        shot(f"library-{language}")
    return "both by their whole path"


d.quit()
sys.exit(j.failed())
