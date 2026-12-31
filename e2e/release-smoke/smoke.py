"""The release smoke test (V1.3): an installed Cortex, started with a fresh profile, shows the
welcome, answers a chat through the test model, and with Privado on and no network runs a
built-in model on the `llama-server` its package carries (R5.12).

    python3 smoke.py --app PATH --out DIR --model FILE.gguf [--driver webdriver|macos]
                     [--sandbox PROFILE.sb]

`--app` is the installed executable (`C:/Program Files/Cortex/cortex-desktop.exe`,
`/Applications/Cortex.app/Contents/MacOS/cortex-desktop`, or a Linux build). `--model` is a tiny
GGUF that stands in for a downloaded built-in model. Three phases, each on an empty profile:

  welcome   nothing set up: the welcome opens by itself
  chat      the test model (../user-journeys/mock_model.py) set up as the OpenAI service: a
            message is sent and its reply shown
  nomodel   (only when asked for) Privado on with no model: the app says what is missing
  private   Privado on, the GGUF in place of Qwen3.5 0.8B (which only `llama-server` runs, so
            no other engine can answer for it), the network blocked for the app: the log names
            the package's own server, it starts, and the reply comes from it

How the app is driven depends on the system (`--driver`): through tauri-driver and WebDriver on
Windows and Linux (`webdriver`, the user journeys' way), and through the accessibility tree on
macOS (`macos`, with ax.swift), since WKWebView has no WebDriver. The network is blocked outside
this script on Windows (a firewall rule for the executable and the server, see
.github/workflows/smoke.yml); on macOS `--sandbox` starts the app under `sandbox-exec` with a
profile that allows only this computer's own addresses, which the server inherits.

Each step prints `pass` or `FAIL`; screenshots, the app's logs, the test model's log and
`summary.txt` go to OUT. The exit status is 1 when any step failed."""
import argparse
import json
import os
import pathlib
import platform
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
JOURNEYS = HERE.parent / "user-journeys"
APP_ID = "io.github.morgadoo.cortex-desktop"
# A built-in model that only llama-server runs (R5.2 D8): with candle out of the build, nothing
# else can answer as it, so an answer proves the server ran.
LOCAL_MODEL = "qwen3.5-0.8b"
MOCK_REPLY = "Hello from the test model"
CHAT_MESSAGE = "Hello from the release smoke test"
PRIVATE_MESSAGE = "Say hello in one short sentence."
# The last answer's text, without its buttons and time.
ANSWER = ".turn-assistant .markdown"
SYSTEM = platform.system()


def wait_for(cond, timeout, every=0.5):
    """The first truthy value of `cond()` within `timeout` seconds, or None; errors count as not
    yet (the page may be between two renders)."""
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


def until(cond, what, timeout=60):
    value = wait_for(cond, timeout)
    assert value, f"timed out after {timeout}s waiting for {what}"
    return value


# ---------------------------------------------------------------------------------------------
# Where the app keeps a profile, per system (Tauri's folders for the identifier).


def folders():
    """The profile's folders: settings, local data (models), logs, and the rest to wipe."""
    home = pathlib.Path.home()
    if SYSTEM == "Windows":
        config = pathlib.Path(os.environ["APPDATA"]) / APP_ID
        local = pathlib.Path(os.environ["LOCALAPPDATA"]) / APP_ID
        return {"config": config, "local": local, "logs": local / "logs", "extra": []}
    if SYSTEM == "Darwin":
        support = home / "Library/Application Support" / APP_ID
        return {
            "config": support,
            "local": support,
            "logs": home / "Library/Logs" / APP_ID,
            "extra": [home / "Library/WebKit" / APP_ID, home / "Library/Caches" / APP_ID],
        }
    config = pathlib.Path(os.environ.get("XDG_CONFIG_HOME", home / ".config")) / APP_ID
    local = pathlib.Path(os.environ.get("XDG_DATA_HOME", home / ".local/share")) / APP_ID
    return {"config": config, "local": local, "logs": local / "logs", "extra": [home / ".cache" / APP_ID]}


def fresh_profile(providers):
    """An empty profile with `providers` as chat/providers.json, as a person's first start."""
    f = folders()
    for d in [f["config"], f["local"], f["logs"], *f["extra"]]:
        shutil.rmtree(d, ignore_errors=True)
    chat = f["config"] / "chat"
    chat.mkdir(parents=True)
    (f["config"] / "diagnostics.json").write_text('{"updateChecks":false}\n')
    # A v1 folder: without the manifest a release build sets the folder aside as made before v1.
    (f["config"] / "data-format.json").write_text('{"formatVersion":1,"formats":{}}\n')
    (chat / "providers.json").write_text(json.dumps(providers) + "\n")
    return f


def save_key(vendor, key):
    """Saves `key` for `vendor` in the system's keychain, as Settings does: one in the environment
    goes only to the service's own address, never to the test model."""
    account = f"connector:local:llm-provider:{vendor}"
    if SYSTEM == "Darwin":
        # -A: the app may read an item another program made without a question on the screen.
        subprocess.run(["security", "add-generic-password", "-U", "-A", "-s", APP_ID, "-a", account, "-w", key], check=True)
    elif SYSTEM == "Windows":
        # As tools/keychain/dpapi_secrets.rs: a file in the profile that only this user can open.
        import ctypes
        import hashlib

        class Blob(ctypes.Structure):
            _fields_ = [("size", ctypes.c_uint32), ("data", ctypes.c_void_p)]

        plain, sealed = ctypes.create_string_buffer(key.encode(), len(key)), Blob()
        given = Blob(len(key), ctypes.cast(plain, ctypes.c_void_p))
        no_window = 1
        protect = ctypes.WinDLL("crypt32", use_last_error=True).CryptProtectData
        if not protect(ctypes.byref(given), None, None, None, None, no_window, ctypes.byref(sealed)):
            raise ctypes.WinError(ctypes.get_last_error())
        digest = [hashlib.sha256(part.encode()).hexdigest() for part in ("local", f"llm-provider:{vendor}")]
        file = folders()["local"] / "secrets" / digest[0] / digest[1]
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(ctypes.string_at(sealed.data, sealed.size))
    else:
        subprocess.run(["secret-tool", "store", "--label=smoke", "target", "default", "service", APP_ID, "username", account,
                        "application", "rust-keyring"], input=key, text=True, check=True)


def bundled_server(app):
    """Where the package keeps llama-server, as runtime.rs looks for it from the executable."""
    exe = pathlib.Path(app).resolve()
    if exe.suffix == ".AppImage":
        return inside_appimage(exe)
    name = "llama-server.exe" if SYSTEM == "Windows" else "llama-server"
    for p in [
        exe.parent / "../Resources/llama.cpp" / name,  # macOS
        exe.parent / "llama.cpp" / name,  # Windows, and a build run from target/
        exe.parent / "../lib/cortex/llama.cpp" / name,  # .deb, .rpm, AppImage
    ]:
        if p.is_file():
            return p.resolve()
    return None


APPIMAGE_SERVER = "usr/lib/cortex/llama.cpp/llama-server"


def inside_appimage(app):
    """The server's path inside the AppImage, or None; it only exists on disk while the app runs."""
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([str(app), "--appimage-extract", APPIMAGE_SERVER], cwd=folder, capture_output=True, check=False)
        return pathlib.PurePosixPath(APPIMAGE_SERVER) if (pathlib.Path(folder) / "squashfs-root" / APPIMAGE_SERVER).is_file() else None


def log_text(f):
    texts = []
    for p in sorted(f["logs"].glob("*.log")) if f["logs"].is_dir() else []:
        texts.append(p.read_text(encoding="utf-8", errors="replace"))
    return "\n".join(texts)


def keep_logs(f, out, phase):
    if f["logs"].is_dir():
        shutil.copytree(f["logs"], out / "logs" / phase, dirs_exist_ok=True)


# ---------------------------------------------------------------------------------------------
# Drivers: the same few actions, through WebDriver or the accessibility tree.


class WebDriverApp:
    """The app through tauri-driver (Windows: Edge's WebDriver for WebView2; Linux:
    WebKitWebDriver), as the user journeys drive it."""

    def __init__(self, app, out, native_driver):
        self.app, self.out, self.native = app, out, native_driver
        self.driver = None
        self.d = None

    def start(self, env, sandbox=None):
        assert sandbox is None, "--sandbox is for macOS"
        port = free_port()
        args = ["tauri-driver", "--port", str(port), "--native-port", str(free_port())]
        if self.native:
            args += ["--native-driver", self.native]
        log = open(self.out / "driver.log", "a")
        # A group of its own: an AppImage's app is a child of what the driver starts, and a
        # second copy would hand over to one left running.
        self.driver = subprocess.Popen(args, env={**os.environ, **env}, stdout=log, stderr=log,
                                       start_new_session=SYSTEM != "Windows")
        until(lambda: connectable(port), "tauri-driver", 30)
        from selenium import webdriver
        from selenium.webdriver.common.options import ArgOptions

        opts = ArgOptions()
        opts.set_capability("browserName", "wry")
        opts.set_capability("tauri:options", {"application": str(self.app)})
        self.d = webdriver.Remote(command_executor=f"http://127.0.0.1:{port}", options=opts)
        try:
            self.d.set_window_size(1280, 840)
        except Exception:  # noqa: BLE001 — not every native driver sizes WebView2's window
            pass
        until(lambda: self.js("return !!document.querySelector('.sidebar')"), "the window", 90)

    def js(self, script, *args):
        return self.d.execute_script(script, *args)

    def text(self, css):
        return self.js("const a=[...document.querySelectorAll(arguments[0])]; const e=a[a.length-1]; return e ? e.innerText : '';", css) or ""

    def exists(self, css):
        return bool(self.js("return !!document.querySelector(arguments[0])", css))

    def click(self, css):
        assert self.js("const e=document.querySelector(arguments[0]); if(!e) return false; e.click(); return true;", css), f"no {css}"

    def send(self, message):
        from selenium.webdriver.common.by import By
        from selenium.webdriver.common.keys import Keys

        box = until(lambda: self.d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box")
        box.click()
        box.send_keys(message)
        box.send_keys(Keys.RETURN)

    def streaming(self):
        return self.exists(".send-btn.stop")

    def answer(self):
        """The last answer's text once it has finished, else ''."""
        return "" if self.streaming() else self.text(ANSWER).strip()

    def screenshot(self, path):
        if SYSTEM == "Linux" and os.environ.get("DISPLAY") and shutil.which("import"):
            if subprocess.run(["import", "-window", "root", str(path)], capture_output=True).returncode == 0:
                return
        self.d.get_screenshot_as_file(str(path))

    def stop(self):
        if self.d is not None:
            try:
                self.d.quit()
            except Exception:  # noqa: BLE001
                pass
            self.d = None
        if self.driver is not None:
            if SYSTEM == "Windows":
                self.driver.terminate()
            else:
                try:
                    os.killpg(self.driver.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
            try:
                self.driver.wait(10)
            except subprocess.TimeoutExpired:
                self.driver.kill()
            self.driver = None
        kill_leftovers(self.app)


class MacApp:
    """The app through macOS's accessibility tree (ax.swift): WebKit gives each web element's
    classes as AXDOMClassList, so the same CSS classes the journeys use find the welcome, the
    message box and the answer. Keys are typed with System Events. The runner's TCC database
    lets bash and osascript use accessibility and capture the screen."""

    def __init__(self, app, out, ax):
        self.app, self.out, self.axbin = app, out, ax
        self.proc = None

    def start(self, env, sandbox=None):
        args = [str(self.app)]
        if sandbox:
            args = ["sandbox-exec", "-f", str(sandbox), *args]
        log = open(self.out / "app-stdout.log", "a")
        self.proc = subprocess.Popen(args, env={**os.environ, **env}, stdout=log, stderr=log)
        until(lambda: self.ax("count", "webarea").strip() not in ("", "0"), "the window", 120)
        self.ax("front", "")

    def ax(self, command, selector):
        done = subprocess.run([str(self.axbin), command, str(self.pid()), selector], capture_output=True, text=True, timeout=60)
        if done.returncode not in (0, 1):
            raise RuntimeError(f"ax {command} {selector}: {done.stderr.strip()[:300]}")
        return done.stdout

    def pid(self):
        # Under sandbox-exec the app replaces sandbox-exec's process (it execs), so the pid holds.
        return self.proc.pid

    def text(self, css):
        return self.ax("text", css)

    def exists(self, css):
        return self.ax("count", css).strip() not in ("", "0")

    def click(self, css):
        assert self.ax("press", css).strip() == "pressed", f"no {css} to press"

    def send(self, message):
        until(lambda: self.ax("focus", ".composer-input").strip() == "focused", "the message box")
        self.ax("front", "")
        osascript(f'tell application "System Events" to keystroke "{message}"')
        time.sleep(0.5)
        osascript('tell application "System Events" to key code 36')

    def streaming(self):
        return self.exists(".send-btn.stop")

    def answer(self):
        """The last answer's text once it has finished, else ''. WebKit leaves plain `div`s out
        of the accessibility tree, so `.turn-assistant` and `.markdown` are not there: the answer
        is the text after the last message the person sent, up to the answer's own buttons, and
        it has finished once its "Regenerate" button is there."""
        rows = []
        for line in self.ax("dump", "").splitlines():
            body = line.strip()
            role = body.split(" ", 1)[0]
            rows.append((role, body, body.split(" = ", 1)[1] if " = " in body else ""))
        sent = [i for i, r in enumerate(rows) if ".bubble-text" in r[1]]
        if not sent:
            return ""
        texts = []
        for role, body, value in rows[sent[-1] + 2 :]:
            if role == "AXButton" and "[Regenerate" in body:
                return " ".join(texts).strip()
            if role == "AXStaticText" and value and not re.fullmatch(r"\d{1,2}:\d{2}( [AP]M)?", value):
                texts.append(value)
        return ""

    def screenshot(self, path):
        subprocess.run(["screencapture", "-x", str(path)], check=False)

    def dump(self, path):
        try:
            path.write_text(self.ax("dump", ""), encoding="utf-8")
        except Exception as e:  # noqa: BLE001
            path.write_text(f"no tree: {e}")

    def stop(self):
        if self.proc is None:
            return
        # Quit as a person does, so the app stops its model server on the way out.
        osascript(f'tell application id "{APP_ID}" to quit', timeout=20)
        try:
            self.proc.wait(20)
        except subprocess.TimeoutExpired:
            self.proc.kill()
        self.proc = None
        kill_leftovers(self.app)


def osascript(script, timeout=30):
    return subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=timeout, check=False)


def kill_leftovers(app):
    """The app and its model server, if a quit left them behind: the next phase needs a fresh
    start, and only one copy of the app runs at a time. Only on a CI runner, which runs nothing
    else: on a person's computer these names may be their own copy of Cortex."""
    if not os.environ.get("CI"):
        return
    if SYSTEM == "Windows":
        for image in [pathlib.Path(app).name, "llama-server.exe"]:
            subprocess.run(["taskkill", "/F", "/T", "/IM", image], capture_output=True, check=False)
    else:
        for name in [pathlib.Path(app).name, "llama-server"]:
            subprocess.run(["pkill", "-x", name], capture_output=True, check=False)
    time.sleep(2)


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def connectable(port):
    try:
        socket.create_connection(("127.0.0.1", port), 1).close()
        return True
    except OSError:
        return False


# ---------------------------------------------------------------------------------------------
# The phases.


class Smoke:
    def __init__(self, args):
        self.args = args
        self.out = pathlib.Path(args.out).resolve()
        self.out.mkdir(parents=True, exist_ok=True)
        self.results = []
        self.mock = None
        self.mock_url = None
        self.asked_before = 0
        if args.driver == "macos":
            self.ui = MacApp(pathlib.Path(args.app), self.out, args.ax)
        else:
            self.ui = WebDriverApp(pathlib.Path(args.app), self.out, args.native_driver)

    def step(self, title, fn):
        try:
            detail = fn() or ""
            result = ("pass", detail)
        except Exception as e:  # noqa: BLE001 — a step reports, it does not raise
            result = ("FAIL", f"{type(e).__name__}: {str(e)[:400]}")
        self.results.append((title, *result))
        line = f"{result[0]:5} {title}: {result[1]}"
        print(line, flush=True)
        with open(self.out / "summary.txt", "a", encoding="utf-8") as s:
            s.write(line + "\n")
        return result[0] == "pass"

    def shot(self, name):
        try:
            self.ui.screenshot(self.out / f"{name}.png")
        except Exception as e:  # noqa: BLE001
            print(f"note: no screenshot {name}: {e}", flush=True)
        if isinstance(self.ui, MacApp):
            self.ui.dump(self.out / f"{name}.ax.txt")

    def start_mock(self):
        port_file = self.out / "mock-port"
        port_file.unlink(missing_ok=True)
        log = open(self.out / "mock-model.log", "w")
        self.mock = subprocess.Popen([sys.executable, str(JOURNEYS / "mock_model.py"), str(port_file)], stdout=log, stderr=log)
        until(lambda: port_file.is_file() and port_file.read_text().strip(), "the test model", 20)
        self.mock_url = f"http://127.0.0.1:{port_file.read_text().strip()}"

    def mock_asked(self):
        import urllib.request

        with urllib.request.urlopen(self.mock_url + "/__mock/requests", timeout=5) as r:
            return [q for q in json.load(r) if q["method"] == "POST"]

    def phase(self, name, providers, run, env=None, sandbox=None):
        f = fresh_profile(providers)
        if providers["providers"]["openai"].get("hasKey"):
            save_key("openai", "sk-test-model")
        if name == "private":
            models = f["local"] / "models" / LOCAL_MODEL
            models.mkdir(parents=True)
            shutil.copyfile(self.args.model, models / "model.gguf")
            (models / ".complete").write_text("")
        env = {"LANG": "en_US.UTF-8", "LANGUAGE": "en", **(env or {})}
        try:
            started = self.step(f"{name}: the app starts on a fresh profile", lambda: self.ui.start(env, sandbox) or "window shown")
            if started:
                run(f)
        finally:
            if not started or any(r[1] == "FAIL" for r in self.results):
                self.shot(f"{name}-last")
            self.ui.stop()
            keep_logs(f, self.out, name)

    # welcome ------------------------------------------------------------------------------
    def welcome(self, f):
        def opens():
            until(lambda: "Welcome to Cortex" in self.ui.text(".welcome"), "the welcome", 60)
            self.shot("1-welcome")
            return "“Welcome to Cortex” on a profile with nothing set up"

        self.step("welcome: the welcome opens by itself", opens)

    # chat ---------------------------------------------------------------------------------
    def chat(self, f):
        def answered():
            before = len(self.mock_asked())
            self.skip_welcome()
            self.ui.send(CHAT_MESSAGE)
            answer = until(lambda: (a := self.ui.answer()) and MOCK_REPLY in a and a, "the test model's reply", 90)
            asked = [q.get("user", "") for q in self.mock_asked()[before:]]
            assert any(CHAT_MESSAGE in a for a in asked), f"the test model was not asked: {asked}"
            self.shot("2-chat")
            return answer[:80]

        self.step("chat: a message is sent and the test model's reply shown", answered)

    def skip_welcome(self):
        """Closes the welcome with "Skip setup" when it opened (a profile with a service set up
        has none)."""
        if wait_for(lambda: self.ui.exists(".welcome"), 8, 0.5):
            self.ui.click(".welcome-top button")
            until(lambda: not self.ui.exists(".welcome"), "the welcome to close", 15)

    # no model -----------------------------------------------------------------------------
    def nomodel(self, f):
        """Privado on and nothing downloaded: the app says so, and sends nothing."""
        def says():
            self.skip_welcome()
            self.ui.send(PRIVATE_MESSAGE)
            def card_text():
                return self.ui.text(".private-card").strip() or self.ui.text(".error-card").strip()

            until(card_text, "a card about the missing model", 60)
            # It first says only that nothing was sent, until the app knows which models are here.
            wait_for(lambda: "model" in card_text().lower(), 30, 0.5)
            card = card_text()
            self.shot("2b-no-model")
            assert "model" in card.lower(), f"expected the card to speak of a model; found {card[:200]!r}"
            asked = self.mock_asked()[self.asked_before :]
            assert not asked, f"expected nothing sent; found {len(asked)} request(s)"
            return " · ".join(card.split("\n"))[:300]

        self.step("nomodel: with Privado on and no model, the app says what is missing", says)

    # private ------------------------------------------------------------------------------
    def private(self, f):
        server = bundled_server(self.args.app)

        def answered():
            self.skip_welcome()
            self.ui.send(PRIVATE_MESSAGE)
            until(lambda: "local model server ready" in log_text(f), "the local model server to be ready", 240)
            answer = until(self.ui.answer, "a finished local answer", 240)
            failed = self.ui.text(".error-card").strip()
            assert not failed, f"the reply failed: {failed[:300]}"
            self.shot("3-private")
            return answer[:120]

        def own_server():
            log = log_text(f)
            used = re.findall(rf"local model server for {re.escape(LOCAL_MODEL)}: (.+)", log)
            assert used, "no log line names the server that ran"
            ran = pathlib.Path(used[-1].strip()).resolve()
            if isinstance(server, pathlib.PurePosixPath) and not server.is_absolute():
                # An AppImage runs from where it was mounted or unpacked.
                inside = ran.as_posix().endswith(APPIMAGE_SERVER) and re.search(r"/(appimage_extracted_|\.mount_)", ran.as_posix())
                assert inside, f"ran {ran}, which is not the AppImage's copy"
            else:
                assert server and ran == server, f"ran {ran}, the package's copy is {server}"
            assert "downloading llama.cpp" not in log, "the app downloaded a server"
            return f"{ran}"

        def nothing_out():
            asked = self.mock_asked()[self.asked_before :]
            assert not asked, f"{len(asked)} request(s) reached the test service: {asked[-1]}"
            return "the test service, set up and reachable, was asked nothing"

        self.step("private: the package carries llama-server", lambda: f"{server}" if server else (_ for _ in ()).throw(AssertionError("no llama-server in the package")))
        self.step("private: a local answer comes back with the network blocked", answered)
        self.step("private: the log names the package's own llama-server", own_server)
        self.step("private: nothing was sent out", nothing_out)

    def run(self):
        (self.out / "summary.txt").write_text("", encoding="utf-8")
        self.start_mock()
        try:
            base = f"{self.mock_url}/v1"
            if "welcome" in self.args.phases:
                self.phase("welcome", {"providers": {"openai": {"baseUrl": base}}}, self.welcome)
            if "chat" in self.args.phases:
                self.phase(
                    "chat",
                    {"providers": {"openai": {"enabled": True, "hasKey": True, "baseUrl": base, "customModels": ["test-model"]}}, "defaultModel": "openai/test-model"},
                    self.chat,
                )
            if "nomodel" in self.args.phases:
                self.asked_before = len(self.mock_asked())
                self.phase(
                    "nomodel",
                    {
                        "providers": {"openai": {"enabled": True, "hasKey": True, "baseUrl": base, "customModels": ["test-model"]}},
                        "defaultModel": "openai/test-model",
                        "profiles": {"private": True},
                    },
                    self.nomodel,
                )
            if "private" in self.args.phases:
                # The test service stays set up and reachable (127.0.0.1 is not blocked), so anything
                # that escaped Privado, a title or a summary too, would reach it.
                self.asked_before = len(self.mock_asked())
                self.phase(
                    "private",
                    {
                        "providers": {"openai": {"enabled": True, "hasKey": True, "baseUrl": base, "customModels": ["test-model"]}},
                        "defaultModel": f"local/{LOCAL_MODEL}",
                        "profiles": {"private": True},
                    },
                    self.private,
                    sandbox=self.args.sandbox,
                )
        finally:
            if self.mock is not None:
                self.mock.send_signal(signal.SIGTERM)
        failed = [r for r in self.results if r[1] == "FAIL"]
        print(f"{len(self.results) - len(failed)} passed, {len(failed)} failed", flush=True)
        return 1 if failed else 0


def main():
    # It deletes the app's profile folders: only on a CI runner, or with a HOME made for it.
    if not os.environ.get("CI") and not os.environ.get("CORTEX_SMOKE_THROWAWAY_HOME"):
        sys.exit("smoke.py replaces Cortex's profile in this HOME. Run it on a CI runner, or set "
                 "CORTEX_SMOKE_THROWAWAY_HOME=1 with HOME (and XDG_*) pointing at a throwaway folder.")
    # It saves a test key over the one of the OpenAI service, and another HOME is not another keychain.
    if not os.environ.get("CI") and not os.environ.get("CORTEX_SMOKE_THROWAWAY_KEYCHAIN"):
        sys.exit("smoke.py saves a test key in the system's keychain, where it would replace yours. Run it with "
                 "`run.sh package-local`, which has a keychain of its own, or on a CI runner.")
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--app", required=True, help="the installed executable")
    p.add_argument("--out", required=True, help="where screenshots, logs and summary.txt go")
    p.add_argument("--model", required=True, help="a tiny GGUF standing in for a built-in model")
    p.add_argument("--driver", choices=["webdriver", "macos"], default="macos" if SYSTEM == "Darwin" else "webdriver")
    p.add_argument("--native-driver", help="msedgedriver.exe or WebKitWebDriver, for tauri-driver")
    p.add_argument("--ax", help="the compiled ax.swift helper (macOS)")
    p.add_argument("--sandbox", help="a sandbox-exec profile the app runs under in the private phase (macOS)")
    p.add_argument("--phases", default="welcome,chat,private")
    args = p.parse_args()
    args.phases = args.phases.split(",")
    sys.exit(Smoke(args).run())


if __name__ == "__main__":
    main()
