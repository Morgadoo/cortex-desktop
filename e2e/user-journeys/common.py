"""What the user journeys share: starting the app through tauri-driver, getting past the first-run
welcome, waiting on the page's state, and screenshots of what the user sees.

Each journey starts from an empty profile, so the first-run welcome is the first thing on the
screen when no provider is set up. A journey closes it the way a user who wants to look around
first does: with "Skip setup" (first_run.py goes through it instead).

Newer journeys report through `Journey` (one `pass` or `FAIL` line and a screenshot per step) and
ask the test model (mock_model.py) what it was sent."""
import atexit
import contextlib
import json
import os
import pathlib
import shutil
import signal
import subprocess
import threading
import time
import urllib.request

from selenium import webdriver
from selenium.webdriver.common.options import ArgOptions

ROOT = pathlib.Path(__file__).resolve().parents[2]
APP = os.environ.get("CORTEX_APP") or str(ROOT / "src-tauri/target/debug/cortex-desktop")
# run.sh picks the port, so a journey can run beside another one (or another agent's) on 4444.
PORT = os.environ.get("CORTEX_DRIVER_PORT", "4444")
# How long the driver has to open a session, and then the app to show its page.
START_SECONDS = float(os.environ.get("CORTEX_START_SECONDS", "60"))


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


def _output(*command):
    try:
        done = subprocess.run(command, capture_output=True, text=True, timeout=10, check=False)
        return done.stdout + done.stderr
    except (OSError, subprocess.TimeoutExpired) as e:
        return f"{command[0]}: {e}"


def _driver_status(port):
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/status", timeout=5) as reply:
            return f"{reply.status} {reply.read(300).decode(errors='replace')}"
    except OSError as e:
        return f"no answer ({e})"


def _processes():
    """This run's processes and whatever runs the app under test: not everything on the
    computer, whose command lines are nobody's business here."""
    found = {}
    for line in _output("ps", "-eo", "pid,ppid,etimes,stat,wchan:20,args").splitlines()[1:]:
        fields = line.split()
        if len(fields) > 5:
            found[int(fields[0])] = (int(fields[1]), line)
    # The highest of this journey's parents that is run.sh, or the journey itself.
    top = pid = os.getpid()
    while pid in found:
        if "run.sh" in found[pid][1]:
            top = pid
        pid = found[pid][0]

    def ours(pid):
        while pid in found:
            if pid == top:
                return True
            pid = found[pid][0]
        return False

    return [line[:200] for pid, (_, line) in found.items() if ours(pid) or APP in line]


def start_report():
    """What the computer looked like when the app did not start, for the next person who reads
    the journey's log: nobody was there to look."""
    processes = _processes()
    log = pathlib.Path(os.environ.get("CORTEX_DRIVER_LOG", ""))
    said = log.read_text(errors="replace").splitlines()[-40:] if log.is_file() else []
    display = os.environ.get("DISPLAY", "")
    socket_there = pathlib.Path("/tmp/.X11-unix/X" + display.lstrip(":").split(".")[0]).exists()
    memory = pathlib.Path("/proc/meminfo").read_text().splitlines()
    return "\n".join([
        f"-- driver on port {PORT}: {_driver_status(PORT)}",
        f"-- native driver on port {int(PORT) + 1}: {_driver_status(int(PORT) + 1)}",
        f"-- driver output, last {len(said)} lines:", *said,
        f"-- display {display or '(none)'}: its socket is {'there' if socket_there else 'missing'}",
        "-- memory: " + "; ".join(" ".join(line.split()) for line in memory
                                  if line.startswith(("MemTotal", "MemAvailable", "SwapFree"))),
        "-- load: " + pathlib.Path("/proc/loadavg").read_text().strip(),
        "-- processes (pid ppid seconds state waiting command):", *processes,
    ])


def within(seconds, what, action):
    """`action()`, failing with a report after `seconds`: a driver that never answers would
    otherwise hold the journey for ever. It is not tried again, which would hide the fault; the
    thread left waiting ends with the journey."""
    result = {}

    def run():
        try:
            result["value"] = action()
        except BaseException as e:  # noqa: BLE001 - raised again below
            result["error"] = e

    thread = threading.Thread(target=run, daemon=True)
    thread.start()
    thread.join(seconds)
    if thread.is_alive():
        raise AssertionError(f"{what} after {seconds:g} s\n{start_report()}")
    if "error" in result:
        raise result["error"]
    return result.get("value")


def connect(size=(1280, 840), skip=True, first=".sidebar"):
    """Starts the app through tauri-driver, waits for its sidebar, or for what shows `first`, and,
    unless `skip` is False, closes the welcome."""
    opts = ArgOptions()
    opts.set_capability("browserName", "wry")
    opts.set_capability("tauri:options", {"application": APP})
    d = within(START_SECONDS, "the driver opened no session",
               lambda: webdriver.Remote(command_executor=f"http://127.0.0.1:{PORT}", options=opts))

    def shown():
        d.set_window_size(*size)
        return wait_for(lambda: d.execute_script("return !!document.querySelector(arguments[0])", first), START_SECONDS)

    # Ten seconds more than the wait inside, so a page that only never appears is told apart.
    if not within(START_SECONDS + 10, "the app stopped answering", shown):
        raise AssertionError(f"the app did not start\n{start_report()}")
    if skip:
        time.sleep(2)
        skip_welcome(d)
    return d


def app_processes():
    """The app's processes on this run's profile, never another one's."""
    mine = f"XDG_CONFIG_HOME={os.environ['XDG_CONFIG_HOME']}".encode()
    found = set()
    for proc in pathlib.Path("/proc").glob("[0-9]*"):
        try:
            if os.path.realpath(proc / "exe") == os.path.realpath(APP) and mine in (proc / "environ").read_bytes().split(b"\0"):
                found.add(int(proc.name))
        except OSError:
            continue
    return found


def restarts_by_itself(press):
    """Runs `press`, which makes Cortex close and start again. The new process is outside the
    driver, so it is ended here: `connect` starts the next one."""
    before = app_processes()
    assert before, "the app is not running"
    press()
    until(lambda: app_processes() and not app_processes() & before, "Cortex to start again", 40)
    time.sleep(3)
    after = app_processes()
    assert after, "Cortex did not stay open"
    for pid in after:
        try:
            os.kill(pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
    until(lambda: not app_processes(), "the new process to end", 20)


# What must not be on the screen while everything saved is locked: any way to start over.
STARTING_OVER = ".sidebar, .composer, .welcome, .modal"


def says_locked(d, cause):
    """The page in place of the interface says that the data is there, and why it does not open."""
    page = until(lambda: text_of(d, ".data-locked"), "the page about the locked data", 30)
    for sentence in ("Your data is locked", "Nothing was deleted.", "Do not delete Cortex’s folder", cause):
        assert sentence in page, f"{sentence!r} is not in {page!r}"
    assert not d.execute_script("return document.querySelector(arguments[0])", STARTING_OVER), "there is a way to start over"


def screenshot(d, path):
    """What is on the virtual display. WebKitWebDriver's own capture comes back black for some
    pages under Xvfb, so the display's root window is captured when ImageMagick is there."""
    if os.environ.get("DISPLAY") and shutil.which("import"):
        done = subprocess.run(["import", "-window", "root", str(path)], capture_output=True, check=False)
        if done.returncode == 0:
            return
    d.get_screenshot_as_file(str(path))


class Journey:
    """The steps of one journey: each prints `pass` or `FAIL` with a detail, and leaves a
    screenshot in OUT named after the journey. A failed step does not stop the ones after it,
    which then fail on their own if they needed it."""

    def __init__(self, name, out, driver=None):
        self.name = name
        self.out = pathlib.Path(out)
        self.d = driver
        self.results = []

    def step(self, title):
        def wrap(fn):
            try:
                detail = fn() or ""
                self.results.append((title, "pass", detail))
            except Exception as e:  # noqa: BLE001 — a journey reports, it does not raise
                self.results.append((title, "FAIL", f"{type(e).__name__}: {str(e)[:300]}"))
            print(f"{self.results[-1][1]:5} {self.name}: {title}: {self.results[-1][2]}", flush=True)
            if self.d is not None:
                try:
                    screenshot(self.d, self.out / f"{self.name}-{len(self.results):02d}.png")
                except Exception:  # noqa: BLE001
                    pass
            return fn
        return wrap

    def shot(self, label):
        """A picture in the middle of a step, named after it."""
        screenshot(self.d, self.out / f"{self.name}-{label}.png")

    def failed(self):
        return any(r[1] == "FAIL" for r in self.results)


def until(cond, what, timeout=60):
    """`wait_for`, failing the step with `what` when the page never gets there."""
    value = wait_for(cond, timeout)
    assert value, f"timed out after {timeout}s waiting for {what}"
    return value


def in_view_from_the_top(d, card):
    """What a reply made is where the person looks when it ends, not above its last words."""
    top = lambda: d.execute_script("""const view = document.querySelector('.chat-scroll').getBoundingClientRect();
        const top = [...document.querySelectorAll(arguments[0])].pop().getBoundingClientRect().top;
        return top >= view.top && top < view.bottom - 100;""", card)
    until(top, f"the top of {card} in view", 10)


class Keyring:
    """gnome-keyring on this run's bus, its files and control socket in a throwaway folder."""

    def __init__(self, folder):
        self.folder = folder
        self.process = None
        atexit.register(self.stop)

    def start(self, unlocked):
        self.stop()
        env = {**os.environ, "HOME": str(self.folder), "XDG_DATA_HOME": str(self.folder), "XDG_RUNTIME_DIR": str(self.folder)}
        env.pop("GNOME_KEYRING_CONTROL", None)
        command = ["gnome-keyring-daemon", "--foreground", "--components=secrets", f"--control-directory={self.folder}"]
        self.process = subprocess.Popen(command + (["--unlock"] if unlocked else []), env=env, stdin=subprocess.PIPE,
                                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.process.stdin.write(b"cortex-e2e" if unlocked else b"")
        self.process.stdin.close()
        threading.Thread(target=self._watch, args=[self.process], daemon=True).start()
        until(self.owned, "the Secret Service", 10)

    def stop(self):
        process, self.process = self.process, None
        if process:
            process.terminate()
            process.wait(10)
            until(lambda: not self.owned(), "the Secret Service to go", 10)

    def _watch(self, process):
        """Ends the journey when the keychain ends by itself: the steps after it would fail for that."""
        process.wait()
        if process is self.process:
            print("FAIL  keychain: the test's own keychain ended, so the journey stops here. This is not a fault of the app", flush=True)
            os._exit(1)

    @staticmethod
    def owned():
        ask = ["dbus-send", "--session", "--print-reply", "--dest=org.freedesktop.DBus", "/org/freedesktop/DBus",
               "org.freedesktop.DBus.NameHasOwner", "string:org.freedesktop.secrets"]
        return "boolean true" in subprocess.run(ask, capture_output=True, text=True, check=False).stdout


def pick(path, title="Choose a folder"):
    """Chooses `path` in the system's picker named `title`: the display has no window manager to focus it."""
    def x(*args):
        return subprocess.run(["xdotool", *args], check=False, capture_output=True, text=True).stdout.split()
    picker = lambda: x("search", "--onlyvisible", "--name", title)
    x("windowfocus", until(picker, f"the picker {title!r}", 15)[-1])
    time.sleep(0.5)
    # The first character opens the field for a path, and what is typed meanwhile is lost.
    x("type", "/")
    time.sleep(1)
    x("type", "--delay", "20", str(path)[1:])
    time.sleep(1)
    x("key", "Return")
    # The first Enter may only take the path the picker offers.
    if not wait_for(lambda: not picker(), 3, 0.3):
        x("key", "Return")


def click_text(d, text, scope="body", tag="button"):
    """Clicks the last visible `tag` whose text is `text` inside the last `scope`."""
    ok = d.execute_script(
        """const scopes = [...document.querySelectorAll(arguments[1])]; const scope = scopes[scopes.length - 1];
           const all = scope ? [...scope.querySelectorAll(arguments[2])] : [];
           const b = all.filter((b) => b.offsetParent !== null && b.textContent.trim() === arguments[0]).pop();
           if (!b || b.disabled) return false; b.scrollIntoView({ block: 'center' }); b.click(); return true;""",
        text, scope, tag)
    assert ok, f"no {tag} {text!r} in {scope}"


def click_css(d, css):
    """Clicks the last visible element matching `css`, found and pressed by the page in one call: what
    is drawn again between a look and a click, as the buttons of the message bar are, is not there
    any more for the click. It has to be enabled and in front, as for a click of the driver."""
    said = d.execute_script(
        """const e = [...document.querySelectorAll(arguments[0])].filter((e) => e.getClientRects().length).pop();
           if (!e) return 'not shown'; if (e.disabled) return 'disabled';
           e.scrollIntoView({ block: 'center' }); const r = e.getBoundingClientRect();
           const front = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
           if (!e.contains(front)) return `covered by ${front?.outerHTML.slice(0, 120)}`;
           e.click(); return null;""", css)
    assert said is None, f"{css}: {said}"


def reply_ends(d, timeout=60):
    """Waits until the reply on the screen is over. Its words can be there before that: an app it
    made is still being tried, and the chat takes the time of its end. Says how long it took."""
    began = time.time()
    until(lambda: not d.find_elements("css selector", ".send-btn.stop"), "the reply to end", timeout)
    return f"{time.time() - began:.1f}s"


def text_of(d, css):
    """The visible text of the last element matching `css`, or ''."""
    return d.execute_script(
        "const all = [...document.querySelectorAll(arguments[0])]; const e = all[all.length - 1]; return e ? e.innerText : '';", css) or ""


def invoke(d, command, args=None):
    """A backend command, to check what the page shows against the record."""
    d.set_script_timeout(30)
    out = d.execute_async_script(
        "const done = arguments[arguments.length - 1];"
        "window.__TAURI__.core.invoke(arguments[0], arguments[1]).then(done, (e) => done({ error: String(e) }));",
        command, args or {})
    assert not (isinstance(out, dict) and "error" in out), out
    return out


# Tauri fixes `invoke` in place: assigning another one does nothing and says nothing. Each call looks
# up the page's `fetch` to reach the backend, so that is what is replaced, as a page's script can.
STAND_IN = """
const [answers, probe] = arguments, api = window.__TAURI_INTERNALS__, real = window.fetch;
const calls = [], start = api.convertFileSrc('', 'ipc');
const mine = (url, options) => {
  const command = String(url).startsWith(start) ? decodeURIComponent(String(url).slice(start.length)) : '';
  if (command !== probe && !Object.hasOwn(answers, command)) return real.call(window, url, options);
  if (command !== probe) calls.push([command, typeof options.body === 'string' ? JSON.parse(options.body) : null]);
  const { ok = null, error } = command === probe ? { ok: probe } : answers[command];
  return Promise.resolve(new Response(JSON.stringify(error ?? ok), { headers: { 'Tauri-Response': error === undefined ? 'ok' : 'error', 'Content-Type': 'application/json' } }));
};
window.fetch = mine;
window.standIn = { calls, probe: () => api.invoke(probe), restore: () => { if (window.fetch === mine) window.fetch = real; delete window.standIn; } };
"""


@contextlib.contextmanager
def answered(d, answers):
    """Answers the page's calls of the commands in `answers`, `{command: {"ok": value}}` or
    `{command: {"error": text}}`, in place of the backend. Gives a function that returns the calls
    so far, as `[command, arguments]`. It fails when the page's calls do not come through here, at
    the start and each time it is asked, so that "nothing was called" is never said in vain."""
    probe = "journey_stand_in"

    def calls():
        d.set_script_timeout(10)
        took = d.execute_async_script(
            "const done = arguments[arguments.length - 1];"
            "window.standIn ? window.standIn.probe().then(done, (e) => done(String(e))) : done('it is gone');")
        assert took == probe, f"the stand-in for {', '.join(answers)} does not get the page's calls: {took}"
        return d.execute_script("return window.standIn.calls")

    d.execute_script(STAND_IN, answers, probe)
    try:
        calls()
        yield calls
        calls()
    finally:
        d.execute_script("window.standIn?.restore()")


def mock_requests():
    """What the test model (mock_model.py) was asked so far, or the real one behind local_server.py."""
    import json
    import urllib.request
    if os.environ.get("CORTEX_REAL_LOG"):
        from real_model import lines
        return [r for r in lines() if "method" in r]
    with urllib.request.urlopen(os.environ["CORTEX_MOCK_URL"] + "/__mock/requests", timeout=5) as r:
        return json.load(r)


def model_calls():
    """The completions the test model answered: chat and Responses requests."""
    return [r for r in mock_requests() if r["method"] == "POST" and (r["path"].endswith("/chat/completions") or r["path"].endswith("/responses"))]


def reply(d, contains, timeout=60):
    """The last answer's text once it contains `contains` and has finished; a failed reply's card
    fails soon with what it says, rather than after the timeout. The card of an earlier failure
    can still be there for a moment after the next message is sent, so it has to stay."""
    failed_at = None

    def ready():
        nonlocal failed_at
        text = text_of(d, ".turn-assistant .markdown")
        # Privado's card is not a failure: it waits for the person.
        failed = "" if contains in text else text_of(d, ".error-card:not(.private-card)")
        failed_at = (failed_at or time.time()) if failed else None
        assert not failed or time.time() - failed_at < 5, f"the reply failed: {failed[:200]}"
        return contains in text and not d.execute_script("return !!document.querySelector('.send-btn.stop')") and text
    end = time.time() + timeout
    while time.time() < end:
        try:
            value = ready()
        except AssertionError:
            raise
        except Exception:  # noqa: BLE001 — between two renders
            value = None
        if value:
            return value
        time.sleep(0.5)
    raise AssertionError(f"timed out after {timeout}s waiting for a reply with {contains!r}")


def untranslated(d, language="pt"):
    """The app's own sentences on screen still in English: text, tooltips and names that are
    entries of the string catalog whose translation differs. Put no such sentence in a
    journey's own data."""
    i18n = pathlib.Path(__file__).resolve().parents[2] / "src-tauri" / "i18n"
    catalog = json.loads((i18n / f"{language}.json").read_text())
    english = [k for k, v in catalog.items() if k != v and "{" not in k]
    return d.execute_script(
        """const english = new Set(arguments[0]), found = new Set();
        const shown = (e) => e && e.checkVisibility();
        const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        for (let n = walker.nextNode(); n; n = walker.nextNode())
          if (english.has(n.data.trim()) && shown(n.parentElement)) found.add(n.data.trim());
        for (const e of document.querySelectorAll('[title], [aria-label], [placeholder]'))
          for (const a of ['title', 'aria-label', 'placeholder'])
            if (english.has(e.getAttribute(a)) && shown(e)) found.add(e.getAttribute(a));
        return [...found];""",
        english,
    )
