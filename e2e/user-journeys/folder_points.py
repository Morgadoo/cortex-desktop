"""Going back in a chat's own folder, which is not a code task (change `code-folder-restore-point`).

    python3 folder_points.py OUT prepare    # the folder and its approval
    python3 folder_points.py OUT run

The test model runs the commands it is given (`[mock:each …]`). Judged by the files on disk."""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, reply, screenshot, text_of, until
from mock_model import RUN_REPLY

NOTES = pathlib.Path(os.environ["HOME"]) / "notes"
RECIPES = pathlib.Path(os.environ["HOME"]) / "recipes"
PHOTOS = pathlib.Path(os.environ["HOME"]) / "photos"
MANY = 500
SOUPS = {"soup.txt": "carrots\n", "cake.txt": "flour\n"}
BEFORE = {"plan.txt": "the first plan\n", "old.txt": "an old list\n", "keep.txt": "never touched\n", "bin.txt": "to be deleted\n"}

if sys.argv[2] == "prepare":
    NOTES.mkdir(parents=True)
    for name, text in BEFORE.items():
        (NOTES / name).write_text(text)
    RECIPES.mkdir()
    for name, text in SOUPS.items():
        (RECIPES / name).write_text(text)
    app = pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop"
    (app / "chat" / "conversations").mkdir(parents=True, exist_ok=True)
    when = "2026-05-01T10:00:00Z"
    PHOTOS.mkdir()
    for i in range(MANY):
        (PHOTOS / f"{i}.txt").write_text(f"photo {i}\n")
    # Over the limits of a restore point of the whole folder.
    with open(PHOTOS / "film.bin", "wb") as film:
        film.truncate(257 * 1024 * 1024)
    for name, folder in (("Recipes", RECIPES), ("Photos", PHOTOS)):
        chat = {"schema": 2, "id": name.lower(), "title": name, "folders": [str(folder)], "createdAt": when, "updatedAt": when, "messages": []}
        (app / "chat" / "conversations" / f"{name.lower()}.json").write_text(json.dumps(chat))
    account = pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop" / "accounts" / "local"
    account.mkdir(parents=True)
    (account / "settings.json").write_text(json.dumps({"code_folders": [str(NOTES)]}))
    sys.exit()

d = connect()
j = Journey("folder-points", sys.argv[1], d)
js = d.execute_script
qs = lambda css: d.find_elements(By.CSS_SELECTOR, css)


def files(folder=NOTES):
    return {p.name: p.read_text() for p in folder.iterdir() if p.is_file()}


def shot(name):
    time.sleep(0.8)
    screenshot(d, j.out / f"folder-points-{name}.png")


def ask(text):
    """Sends `text` and allows what it asks. Returns what the cards said."""
    said = []
    box = until(lambda: qs("textarea.composer-input")[0], "the message box", 15)
    before = len(qs(".turn-assistant"))
    box.click()
    box.send_keys(text, Keys.RETURN)

    def ended():
        # Read and answered in one go: a card that comes between the two would go unseen.
        said.extend(js("""return [...document.querySelectorAll('.approval-card')].flatMap((card) => {
            const yes = [...card.querySelectorAll('button')].find((b) => /^(Continue|Allow in this chat)$/.test(b.textContent.trim()));
            if (!yes || yes.disabled) return [];
            const text = card.innerText; yes.click(); return [text]; });"""))
        return len(qs(".turn-assistant")) > before and not qs(".send-btn.stop, .approval-card") and RUN_REPLY in text_of(d, ".transcript")

    until(ended, "the reply to end", 60)
    return said


def open_points():
    js("document.querySelector('.code-actions [title=More]').click()")
    until(lambda: qs(".code-header-menu"), "the menu", 5)
    click_text(d, "Restore points", ".code-header-menu")
    until(lambda: qs(".fp-point, .fp-body .empty-state"), "the restore points", 15)


def points():
    return js("return [...document.querySelectorAll('.fp-point strong')].map((e) => e.textContent)")


def rows(heading):
    """The paths under a heading, and whether each is picked."""
    return js("""const s = [...document.querySelectorAll('.fp-body section')].find((s) => s.querySelector('h3').textContent === arguments[0]);
                 return s ? Object.fromEntries([...s.querySelectorAll('.fp-path')].map((p) => [p.querySelector('.fp-name span').textContent, p.querySelector('input').checked])) : {};""", heading)


def before_request(n):
    js("[...document.querySelectorAll('.fp-point')].find((p) => p.querySelector('strong').textContent === arguments[0]).querySelector('.btn').click()", f"Before request {n}")
    until(lambda: qs(".fp-will"), "what going back would do", 20)


def in_sight():
    """That no name or button of the dialog is cut off at its sides, in this window and a narrow one."""
    for width in (1280, 720):
        d.set_window_size(width, 840)
        time.sleep(0.6)
        cut = js("""const box = document.querySelector('.modal').getBoundingClientRect();
                    return [...document.querySelectorAll('.fp-dialog h2, .fp-dialog h3, .fp-dialog p, .fp-name, .fp-about, .fp-dialog button')].filter((e) => {
                        const r = e.getBoundingClientRect(); return r.width && (r.left < box.left || r.right > box.right); }).map((e) => e.textContent.slice(0, 40));""")
        assert not cut, (width, cut)
    d.set_window_size(1280, 840)
    time.sleep(0.6)


def close():
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: not qs(".fp-dialog"), "the dialog to close", 5)


@j.step("two requests rename, change, delete and make files, and each has its point")
def _():
    js("localStorage.setItem('workdir', arguments[0]); localStorage.setItem('cortex.worktree', 'off'); localStorage.setItem('cortex.showAdvanced', 'on')", str(NOTES))
    d.refresh()
    until(lambda: qs(".sidebar [data-nav='code']"), "the app", 20)
    js("document.querySelector(\".sidebar [data-nav='code']\").click()")
    ask("[mock:each mv old.txt new.txt ;; echo changed > plan.txt] Tidy up.")
    ask("[mock:each rm bin.txt ;; echo made > made.txt ;; echo again > plan.txt] And the rest.")
    now = files()
    assert now == {"plan.txt": "again\n", "new.txt": "an old list\n", "keep.txt": "never touched\n", "made.txt": "made\n"}, now
    open_points()
    assert points() == ["Before request 2", "Before request 1"], points()
    in_sight()
    shot("list-light")
    return points()


@j.step("what the person changed since is not picked, and going back two requests leaves it")
def _():
    close()
    (NOTES / "made.txt").write_text("the person's own words\n")
    open_points()
    before_request(1)
    sure, left = rows("Changed by this chat"), rows("Left as they are, unless you pick them")
    assert sure == {"plan.txt": True, "bin.txt": True, "new.txt → old.txt": True}, sure
    assert left == {"made.txt": False}, left
    said = text_of(d, ".fp-will")
    assert "removed" not in said, said
    in_sight()
    shot("plan-light")
    click_text(d, "Go back", ".fp-body .dialog-actions")
    until(lambda: "Before going back" in points(), "the point that undoes it", 20)
    now = files()
    assert now == {**BEFORE, "made.txt": "the person's own words\n"}, now
    return said.replace("\n", " ")


@j.step("going back can be undone in the same way")
def _():
    js("[...document.querySelectorAll('.fp-point')].find((p) => p.querySelector('strong').textContent === 'Before going back').querySelector('.btn').click()")
    until(lambda: qs(".fp-will"), "what going back would do", 20)
    click_text(d, "Go back", ".fp-body .dialog-actions")
    until(lambda: points().count("Before going back") == 2, "one more point", 20)
    now = files()
    assert now == {"plan.txt": "again\n", "new.txt": "an old list\n", "keep.txt": "never touched\n", "made.txt": "the person's own words\n"}, now


@j.step("a file saved after the list was seen stops it, and the list is shown again")
def _():
    before_request(1)
    (NOTES / "plan.txt").write_text("written meanwhile\n")
    click_text(d, "Go back", ".fp-body .dialog-actions")
    until(lambda: rows("Left as they are, unless you pick them").get("plan.txt") is False, "the new list", 20)
    assert (NOTES / "plan.txt").read_text() == "written meanwhile\n"
    assert (NOTES / "new.txt").exists() and not (NOTES / "old.txt").exists(), files()
    close()


@j.step("Settings says what the copies take, and deleting them all leaves the files")
def _():
    kept, total = files(), invoke(d, "chat_folder_points_total")
    assert total["points"] == 4 and total["bytes"] > 0, total
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: qs("input.settings-search"), "Settings", 10)[0].send_keys("Restore points")
    row = "[...document.querySelectorAll('.setting-row')].find((r) => r.textContent.includes('Restore points of folders'))"
    hit = "[...document.querySelectorAll('.settings button')].find((b) => b.textContent.startsWith('Restore points'))"
    until(lambda: js(f"return !!{hit}"), "the setting among the results", 10)
    # Once: each click draws the section again.
    js(f"{hit}.click()")
    until(lambda: js(f"return !!{row}"), "the row in Settings", 15)
    js(f"{row}.scrollIntoView({{ block: 'center' }})")
    said = js(f"return {row}.innerText")
    assert "4 points" in said, said
    shot("settings-light")
    js(f"[...{row}.querySelectorAll('button')].pop().click()")
    until(lambda: qs(".dialog-small"), "the question", 5)
    click_text(d, "Delete all", ".dialog-small")
    until(lambda: "0 points" in js(f"return {row}.innerText"), "no points left", 20)
    assert files() == kept, files()
    assert invoke(d, "chat_folder_points_total") == {"points": 0, "bytes": 0}


@j.step("a delete by name runs without a card, because the folder was saved")
def _():
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: not qs(".modal-backdrop"), "Settings to close", 10)
    said = ask("[mock:run rm keep.txt] Delete it.")
    assert not said, said
    assert "keep.txt" not in files(), files()


@j.step("in a folder that is too big to save, a delete asks and says why")
def _():
    with open(NOTES / "big.bin", "wb") as big:
        big.truncate(257 * 1024 * 1024)
    said = ask("[mock:run rm new.txt] Delete that too.")
    assert len(said) == 1 and "too big for a restore point" in said[0], said
    assert not (NOTES / "new.txt").exists()
    return said[0].replace("\n", " ")[:300]


@j.step("with another repository inside the folder each command asks and says why, and reading does not")
def _():
    # Small enough to be saved again, so that nothing else asks.
    (NOTES / "big.bin").unlink()
    inside = NOTES / "parts" / "engine"
    inside.mkdir(parents=True)
    subprocess.run(["git", "init", "-q", str(inside)], check=True)
    hooks = sorted((inside / ".git" / "hooks").iterdir())
    said = ask("[mock:each echo one > one.txt ;; echo two > two.txt] Write them.")
    assert len(said) == 2 and all("Git repository inside the folder" in card for card in said), said
    assert {"one.txt", "two.txt"} <= set(files()), files()
    said = ask("[mock:run cat one.txt] Read it.")
    assert not said, said
    assert sorted((inside / ".git" / "hooks").iterdir()) == hooks
    return "a card for each of two commands, none for reading"


@j.step("Decline there runs nothing, and without that repository the commands do not ask")
def _():
    box = qs("textarea.composer-input")[0]
    before = len(qs(".turn-assistant"))
    box.click()
    box.send_keys("[mock:run echo three > three.txt] Write it.", Keys.RETURN)
    until(lambda: qs(".approval-card"), "the card", 60)
    shot("repository-inside")
    click_text(d, "Decline", ".approval-card")
    until(lambda: len(qs(".turn-assistant")) > before and not qs(".send-btn.stop, .approval-card"), "the reply to end", 60)
    assert "three.txt" not in files(), files()
    shutil.rmtree(NOTES / "parts")
    said = ask("[mock:run echo four > four.txt] Write it.")
    assert not said, said
    assert "four.txt" in files(), files()


def chip():
    return text_of(d, ".chips .chip")


@j.step("an ordinary chat only reads a folder added to it, and asks once to change it")
def _():
    js("document.querySelector(\".sidebar [data-nav='chat']\")?.click()")
    until(lambda: qs(".conv-link[data-chat-id='recipes']"), "the chat in the list", 15)
    js("document.querySelector(\".conv-link[data-chat-id='recipes']\").click()")
    until(lambda: "Read only" in chip(), "the folder's box", 15)
    box = qs("textarea.composer-input")[0]
    box.click()
    box.send_keys(f"[mock:change {RECIPES} ;; mv soup.txt stew.txt ;; rm cake.txt] Tidy the recipes.", Keys.RETURN)
    until(lambda: qs(".approval-card"), "the card", 30)
    said = text_of(d, ".approval-card")
    assert "change files in recipes?" in said and "You can undo what each request changes" in said, said
    assert files(RECIPES) == SOUPS, files(RECIPES)
    shot("card-light")
    click_text(d, "Allow in this chat", ".approval-card")
    until(lambda: RUN_REPLY in text_of(d, ".transcript") and not qs(".send-btn.stop"), "the reply to end", 60)
    assert not qs(".approval-card")
    assert files(RECIPES) == {"stew.txt": "carrots\n"}, files(RECIPES)
    until(lambda: "Can change" in chip(), "the box to say so", 10)
    shot("can-change-light")
    return said.replace("\n", " ")[:300]


@j.step("what it changed there goes back from the folder's box")
def _():
    click_text(d, "Can change", ".chips")
    click_text(d, "Restore points", ".popover")
    until(lambda: points() == ["Before request 1"], "its restore point", 15)
    before_request(1)
    click_text(d, "Go back", ".fp-body .dialog-actions")
    until(lambda: files(RECIPES) == SOUPS, "the files to come back", 20)
    close()


@j.step("made read only again, the next request changes nothing and asks again")
def _():
    click_text(d, "Can change", ".chips")
    click_text(d, "Make read only", ".popover")
    until(lambda: "Read only" in chip(), "the box to say so", 10)
    box = qs("textarea.composer-input")[0]
    box.click()
    box.send_keys(f"[mock:change {RECIPES} ;; rm soup.txt] Again.", Keys.RETURN)
    until(lambda: qs(".approval-card"), "the card", 30)
    click_text(d, "Decline", ".approval-card")
    until(lambda: not qs(".send-btn.stop, .approval-card"), "the reply to end", 60)
    time.sleep(1)
    assert files(RECIPES) == SOUPS, files(RECIPES)
    assert "Read only" in chip(), chip()


@j.step("in a folder too big to save, 500 files get new names after one card, and go back")
def _():
    js("document.querySelector(\".conv-link[data-chat-id='photos']\").click()")
    until(lambda: "photos" in chip() and "Read only" in chip(), "the folder's box", 15)
    names = lambda: {p.name for p in PHOTOS.iterdir()}
    before = names()
    box = qs("textarea.composer-input")[0]
    box.click()
    box.send_keys(f"[mock:rename {PHOTOS} {MANY}] Sort the photos.", Keys.RETURN)
    until(lambda: qs(".approval-card"), "the card", 30)
    said = text_of(d, ".approval-card")
    assert "Cortex can undo what it changes itself" in said and "asks before it runs a command" in said, said
    shot("card-big-light")
    click_text(d, "Allow in this chat", ".approval-card")
    until(lambda: RUN_REPLY in text_of(d, ".transcript") and not qs(".send-btn.stop"), "the reply to end", 60)
    assert not qs(".approval-card")
    assert names() == {"film.bin", "sorted"}, sorted(names())[:5]
    assert len(list((PHOTOS / "sorted").iterdir())) == MANY
    assert invoke(d, "chat_folder_points_total")["points"] > 0
    until(lambda: "Can change" in chip(), "the box to say so", 10)
    click_text(d, "Can change", ".chips")
    click_text(d, "Restore points", ".popover")
    until(lambda: points() == ["Before request 1"], "its restore point", 15)
    before_request(1)
    told = text_of(d, ".fp-will")
    assert "500 files get their earlier names" in told, told
    shot("plan-many-light")
    click_text(d, "Go back", ".fp-body .dialog-actions")
    until(lambda: names() == before, "the names to come back", 60)
    assert (PHOTOS / "7.txt").read_text() == "photo 7\n"
    close()
    return told.replace("\n", " ")


@j.step("deleting a file too big to save asks, names the files, and Decline keeps them all")
def _():
    before = {p.name for p in PHOTOS.iterdir()}
    named = ["film.bin", *(f"{i}.txt" for i in range(6))]
    box = qs("textarea.composer-input")[0]
    box.click()
    box.send_keys(f"[mock:delete {PHOTOS} {' '.join(named)}] Make room.", Keys.RETURN)
    until(lambda: qs(".approval-card"), "the card", 30)
    said = text_of(d, ".approval-card")
    assert "it cannot be undone, because the file is too big" in said, said
    assert all(name in said for name in named[:5]) and "and 2 more files" in said, said
    shot("card-delete-light")
    click_text(d, "Decline", ".approval-card")
    until(lambda: not qs(".approval-card") and not qs(".send-btn.stop"), "the reply to end", 60)
    assert {p.name for p in PHOTOS.iterdir()} == before
    return " ".join(said.split())[:300]


d.quit()
sys.exit(j.failed())
