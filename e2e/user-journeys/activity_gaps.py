"""What the activity log does when it cannot record, seen as a person sees it: a computer with no
keychain. The chat works, both activity windows and the card in Settings say that nothing is being
recorded and what to do, and nothing of the log is written. Once a keychain appears, one entry says
between which times activity is missing.

    python3 activity_gaps.py OUT

run.sh gives it a session bus of its own with nothing on it, as for canvas_recovery.py."""
import os
import sys
import time
from pathlib import Path

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, Keyring, click_text, connect, invoke, reply, text_of, until

PROFILE = Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop"
LOG = PROFILE / "chat" / "audit"
NOT_RECORDING = "New activity is not being recorded: this computer gives Cortex no keychain"
ANSWER = "Hello from the test model."

keyring = Keyring(Path(os.environ["CORTEX_E2E_KEYRING"]))
d = connect()
j = Journey("activity-gaps", sys.argv[1], d)


def js(script):
    return d.execute_script(script)


def send(text):
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
    box.click()
    box.send_keys(text)
    box.send_keys(Keys.RETURN)
    reply(d, ANSWER)


def privacy():
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, ",")
    until(lambda: js("return !!document.querySelector('.settings-nav')"), "Settings", 10)
    js("[...document.querySelectorAll('.settings-nav-list button')].find(b => /Privacy/.test(b.textContent)).click()")
    until(lambda: "Your data" in text_of(d, ".settings"), "the Privacy section", 10)


def open_window():
    click_text(d, "Activity log", ".settings")
    until(lambda: js("return !!document.querySelector('.activity-dialog .activity-list > *')"), "the activity window", 15)
    time.sleep(1)
    return text_of(d, ".activity-dialog")


def close_window():
    click_text(d, "Done", ".activity-dialog")


def advanced(on):
    d.execute_script("localStorage.setItem('cortex.showAdvanced', arguments[0]); location.reload()", "on" if on else "off")
    time.sleep(4)
    until(lambda: d.find_element(By.CSS_SELECTOR, ".sidebar"), "the page again", 20)


@j.step("with no keychain the chat works and nothing of the log is written")
def _():
    send("Hello there")
    assert not LOG.exists() or not list(LOG.glob("*.jsonl")), "something was recorded"


@j.step("the everyday activity window says that nothing is being recorded, and why")
def _():
    privacy()
    said = open_window()
    assert NOT_RECORDING in said, said
    assert "Intact" not in said, said
    close_window()


@j.step("so do the card and the window with advanced options, with no claim that nothing is missing")
def _():
    advanced(True)
    privacy()
    card = until(lambda: js("const h = [...document.querySelectorAll('h3')].find(h => h.textContent === 'Activity log'); return h && h.parentElement.innerText"), "the card", 15)
    assert NOT_RECORDING in card and "Intact" not in card and "Nothing yet" not in card, card
    js("[...document.querySelectorAll('h3')].find(h => h.textContent === 'Activity log').scrollIntoView()")
    time.sleep(1)
    j.shot("card")
    click_text(d, "View", ".settings")
    until(lambda: NOT_RECORDING in text_of(d, ".activity-dialog"), "the sentence in the window", 15)
    assert "Intact" not in text_of(d, ".activity-dialog")
    j.shot("window")


try:
    advanced(False)
    d.quit()
    keyring.start(unlocked=True)
    time.sleep(3)
    d = connect()
    j.d = d

    @j.step("once there is a keychain, one entry says between which times activity is missing")
    def _():
        send("Hello again")
        privacy()
        said = open_window()
        assert NOT_RECORDING not in said, said
        assert "Some activity was not recorded" in said and "not recorded between" in said, said
        j.shot("gap")
        close_window()
        entries = invoke(d, "chat_audit_view")
        gaps = [e for e in entries if e["kind"] == "gap"]
        assert len(gaps) == 1 and gaps[0]["missed"] > 0, gaps
        return f"{gaps[0]['missed']} actions said missing"
finally:
    try:
        d.quit()
    except Exception:  # noqa: BLE001 — already closed
        pass
    keyring.stop()
sys.exit(1 if j.failed() else 0)
