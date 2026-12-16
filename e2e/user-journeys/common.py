"""What the user journeys share: starting the app through tauri-driver, getting past the first-run
welcome, waiting on the page's state, and screenshots of what the user sees.

Each journey starts from an empty profile, so the first-run welcome is the first thing on the
screen when no provider is set up. A journey closes it the way a user who wants to look around
first does: with "Skip setup"."""
import os
import pathlib
import shutil
import subprocess
import time

from selenium import webdriver
from selenium.webdriver.common.options import ArgOptions

ROOT = pathlib.Path(__file__).resolve().parents[2]
APP = os.environ.get("CORTEX_APP") or str(ROOT / "src-tauri/target/debug/cortex-desktop")
# run.sh picks the port, so a journey can run beside another one (or another agent's) on 4444.
PORT = os.environ.get("CORTEX_DRIVER_PORT", "4444")


def wait_for(cond, timeout=60, every=0.5):
    """The first truthy value of `cond()` within `timeout` seconds, or None. Errors count as not
    yet: the page may be between two renders."""
    end = time.time() + timeout
    while time.time() < end:
        try:
            value = cond()
            if value:
                return value
        except Exception:  # noqa: BLE001
            pass
        time.sleep(every)
    return None


def skip_welcome(d, timeout=5):
    """Closes the first-run welcome with "Skip setup" when it is open; nothing when it is not
    (a profile with a provider never shows it). It can open a moment after the page."""
    opened = wait_for(lambda: d.execute_script("return !!document.querySelector('.welcome')"), timeout, 0.3)
    if not opened:
        return False
    # The link is the only button in the welcome's top row, whatever the interface language.
    d.execute_script("document.querySelector('.welcome-top button').click()")
    closed = wait_for(lambda: not d.execute_script("return !!document.querySelector('.welcome')"), 10, 0.3)
    assert closed, "the welcome did not close"
    return True


def connect(size=(1280, 840)):
    """Starts the app through tauri-driver, waits for its sidebar and closes the welcome."""
    opts = ArgOptions()
    opts.set_capability("browserName", "wry")
    opts.set_capability("tauri:options", {"application": APP})
    d = webdriver.Remote(command_executor=f"http://127.0.0.1:{PORT}", options=opts)
    d.set_window_size(*size)
    assert wait_for(lambda: d.execute_script("return !!document.querySelector('.sidebar')"), 60), "the app did not start"
    time.sleep(2)
    skip_welcome(d)
    return d


def screenshot(d, path):
    """What is on the virtual display. WebKitWebDriver's own capture comes back black for some
    pages under Xvfb, so the display's root window is captured when ImageMagick is there."""
    if os.environ.get("DISPLAY") and shutil.which("import"):
        done = subprocess.run(["import", "-window", "root", str(path)], capture_output=True, check=False)
        if done.returncode == 0:
            return
    d.get_screenshot_as_file(str(path))
