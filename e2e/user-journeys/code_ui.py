"""Code controls shared by the test-model journeys. The caller owns the driver."""
import subprocess
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

import code_fixture as world
from common import invoke, until


def isolates():
    """Whether bubblewrap runs here, asked as the app does."""
    probe = ["bwrap", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--unshare-all", "--die-with-parent", "--new-session", "--", "true"]
    try:
        return subprocess.run(probe, capture_output=True, check=False).returncode == 0
    except OSError:
        return False


class CodeUI:
    def __init__(self, driver):
        self.d = driver
        self.js = driver.execute_script

    def task(self, title):
        return next(t for t in invoke(self.d, "chat_task_list") if t["title"] == title)

    def palette(self, action):
        """Runs one action of the search (Ctrl+K) by its name."""
        self.d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, "k")
        time.sleep(1)
        box = self.d.switch_to.active_element
        box.send_keys(action)
        time.sleep(1)
        box.send_keys(Keys.RETURN)
        time.sleep(1)

    def add_demo(self):
        self.palette("Show advanced options")
        self.open_code_home()
        add = """const b = [...document.querySelectorAll('button')].find((b) =>
                     b.offsetParent && b.textContent.trim() === 'Add ' + arguments[0]);
                 if (b) b.click(); return !!b;"""
        until(lambda: self.js(add, world.REPO.name), f"Add {world.REPO.name}", 15)
        until(lambda: self.js("return [...document.querySelectorAll('.code-repo strong')].some((s) => s.textContent === arguments[0])", world.REPO.name), "the demo repository", 10)

    def open_code_home(self):
        self.js("document.querySelector(\".sidebar [data-nav='code']\").click()")
        until(lambda: self.js("return !!document.querySelector('.code-home-actions')"), "the Code home", 10)

    def new_task(self, title):
        self.open_code_home()
        self.js("[...document.querySelectorAll('.code-home-actions button')].find((b) => b.textContent.trim() === 'New task').click()")
        box = until(lambda: next(i for i in self.d.find_elements(By.CSS_SELECTOR, '.modal input') if i.is_displayed()), "the task title field", 10)
        self.js("const s = document.querySelector('.task-new-dialog select'); if (s) { s.value = ''; s.dispatchEvent(new Event('change')); }")
        box.send_keys(title)
        box.send_keys(Keys.RETURN)
        until(lambda: title in self.badges(), f"{title} in the sidebar", 15)
        chat = self.task(title)["conversations"][0]
        until(lambda: self.js("return document.querySelector('.composer-input') && !document.querySelector('.code-home-actions')"), "the task's chat", 10)
        until(lambda: self.js("return document.querySelector('.sidebar .code-task-row.active .conv-title')?.textContent") == title, f"{title} to open ({chat})", 10)
        # What was written starts it: its description goes as the first message, with no other step.
        until(lambda: self.badges().get(title) not in ("Not started", "Working"), f"{title} to answer its description", 60)

    def badges(self):
        return self.js("""const out = {}; for (const r of document.querySelectorAll('.sidebar .code-task-row'))
                          out[r.querySelector('.conv-title').textContent] = r.querySelector('.task-badge')?.textContent || '';
                          return out;""")

    def open_task(self, title):
        self.js("[...document.querySelectorAll('.sidebar .code-task-row')].find((r) => r.querySelector('.conv-title').textContent === arguments[0]).click()", title)
        until(lambda: self.js("return document.querySelector('.code-crumbs .crumb-text')?.textContent") == self.task(title)["worktree"].rstrip("/").split("/")[-1], f"{title} to open", 10)
        time.sleep(1)

    def send(self, text):
        c = self.d.find_element(By.CSS_SELECTOR, "textarea.composer-input")
        c.click()
        c.send_keys(text)
        c.send_keys(Keys.RETURN)

    def board(self):
        self.js("document.querySelector('.sidebar .code-repo-board').click()")
        until(lambda: self.d.find_elements(By.CSS_SELECTOR, ".repo-board .board-column"), "the board", 10)
        time.sleep(1)
        return self.js("""const out = {}; for (const c of document.querySelectorAll('.repo-board .board-column'))
                          out[c.classList[1]] = [...c.querySelectorAll('.board-card-title')].map((t) => t.textContent);
                          return out;""")

    def open_activity(self):
        self.js("document.querySelector(\".sidebar [data-nav='agents']\").click()")
        until(lambda: self.js("""const b = [...document.querySelectorAll('.sidebar button')].find((b) =>
                                    b.textContent.trim().startsWith('Activity'));
                                if (b) b.click(); return !!b;"""), "Activity in the sidebar", 10)
        until(lambda: self.d.find_elements(By.CSS_SELECTOR, ".activity-page .activity-group"), "Activity", 10)
