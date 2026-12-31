"""A sheet that calculates (change `sheet-formulas`): the assistant is told of its wrong formula and
corrects it, the grid shows values and is edited with the keyboard, and the Excel file that it saves
has the formulas with their results.

    python3 sheet_formulas.py OUT

The sheet comes from the test model's `canvas` calls (`[mock:sheet]`). Keys and clicks are X events
sent with `xdotool`, so the page's own editor gets them as from a person."""
import json
import subprocess
import sys
import time
import zipfile

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, invoke, mock_requests, reply, screenshot, until
from mock_model import SHEET_REPLY

d = connect()
js = d.execute_script
j = Journey("sheet-formulas", sys.argv[1], d)
saved = (j.out / "saved-budget.xlsx").resolve()
# The last card is the sheet as the correction left it.
CELL = """const card = [...document.querySelectorAll('.sheet-card')].pop();
    const td = card?.querySelectorAll('tbody tr')[arguments[0]]?.querySelectorAll('td')[arguments[1]];"""


def xdo(*args):
    out = subprocess.run(["xdotool", *args], capture_output=True, text=True).stdout
    time.sleep(0.3)
    return out


def windows():
    return set(xdo("search", "--onlyvisible", "--name", ".").split())


def cell(row, column):
    return js(CELL + "return td?.textContent", row, column)


def label(row, column):
    return js(CELL + "return td?.getAttribute('aria-label')", row, column)


def click(row, column):
    js(CELL + "td.scrollIntoView({ block: 'center' })", row, column)
    time.sleep(0.3)
    x, y = js(CELL + "const r = td.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]", row, column)
    window = xdo("search", "--onlyvisible", "--name", "Cortex v").split()[-1]
    place = dict(line.split("=") for line in xdo("getwindowgeometry", "--shell", window).split())
    xdo("mousemove", "--sync", str(int(place["X"]) + int(x)), str(int(place["Y"]) + int(y)))
    xdo("click", "1")


@j.step("the assistant hears which formula is wrong, and corrects it")
def _():
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
    box.click()
    box.send_keys("[mock:sheet] A budget for the kitchen")
    box.send_keys(Keys.RETURN)
    reply(d, SHEET_REPLY)
    said = json.dumps(mock_requests())
    assert "B4 #NAME? (SOMA is not available)" in said, "the model was not told"
    sheets = [c for c in invoke(d, "chat_list_canvases") if c["kind"] == "sheet"]
    assert len(sheets) == 1, sheets
    versions = invoke(d, "chat_get_canvas", {"id": sheets[0]["id"]})["versions"]
    assert len(versions) == 2 and "=SUM(B2:B3)" in versions[1]["content"], versions


@j.step("the grid shows values, and a screen reader's name says that they are formulas")
def _():
    until(lambda: cell(3, 1) == "€1550", "the total", 15)
    assert cell(4, 1) == "Over", cell(4, 1)
    assert label(3, 1) == "B4: €1550, formula", label(3, 1)
    assert label(1, 1) is None, label(1, 1)


@j.step("a cell shows its formula while it is edited, and typing in another recalculates the rest")
def _():
    click(3, 1)
    until(lambda: cell(3, 1) == "=SUM(B2:B3)", "the formula", 5)
    screenshot(d, j.out / "sheet-formulas-editing.png")
    # What is typed after a click goes to the end of the formula, not before its `=`.
    xdo("type", "--delay", "30", "+1")
    assert cell(3, 1) == "=SUM(B2:B3)+1", cell(3, 1)
    xdo("key", "Escape")
    click(2, 1)
    until(lambda: cell(3, 1) == "€1550", "the value again", 5)
    xdo("key", "ctrl+a")
    xdo("type", "--delay", "30", "50")
    # Enter goes to the cell under it, which is the total.
    xdo("key", "Return")
    until(lambda: cell(3, 1) == "=SUM(B2:B3)", "Enter to go down", 5)
    xdo("key", "Tab")
    until(lambda: cell(3, 1) == "€1250", "the new total", 10)
    assert cell(4, 1) == "Within", cell(4, 1)


@j.step("a formula is typed with the keyboard, and Escape puts a cell back")
def _():
    click(4, 1)
    before = js("return document.activeElement.textContent")
    xdo("key", "ctrl+a")
    xdo("type", "--delay", "30", "=1/0")
    xdo("key", "Escape")
    assert js("return document.activeElement.textContent") == before
    xdo("key", "ctrl+a")
    xdo("type", "--delay", "30", "=B4 / 0")
    xdo("key", "shift+Tab")
    until(lambda: cell(4, 1) == "#DIV/0!", "the error", 10)
    note = js("return [...document.querySelectorAll('.sheet-note')].pop().innerText")
    assert "B5 #DIV/0!" in note and "divides by zero" in note, note
    screenshot(d, j.out / "sheet-formulas-error.png")
    click(4, 1)
    xdo("key", "ctrl+a")
    xdo("type", "--delay", "30", "=B4*2")
    xdo("key", "shift+Tab")
    until(lambda: cell(4, 1) == "€2500", "the corrected value", 10)
    assert js("return [...document.querySelectorAll('.sheet-note')].pop().innerText") == ""


@j.step("the Excel file has the formulas with their results")
def _():
    before = windows()
    js("[...document.querySelectorAll('.sheet-card [title=\"Download as Excel or CSV\"]')].pop().click()")
    new = until(lambda: windows() - before, "the save dialog", 10)
    time.sleep(1)
    xdo("windowfocus", "--sync", max(new, key=int))
    xdo("key", "ctrl+a")
    xdo("type", "--delay", "20", str(saved))
    xdo("key", "Return")
    until(lambda: saved.exists() and zipfile.is_zipfile(saved), "the file", 15)
    with zipfile.ZipFile(saved) as book:
        page = book.read("xl/worksheets/sheet1.xml").decode()
    assert "<f>SUM(B2:B3)</f><v>1250.0</v>" in page, page[-900:]
    assert "<f>B4*2</f><v>2500.0</v>" in page, page[-900:]


d.quit()
sys.exit(1 if j.failed() else 0)
