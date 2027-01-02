"""What only the packaged build can show (change `linux-package-smoke`): what a chat makes is drawn,
a data folder from before v1 is kept, a newer one is refused and left alone, it opens again, and an
encrypted chat is still read two starts after the reset in Settings.

    python3 checks.py OUT draw|older-setup|older|newer|back|reset|kept-1|kept-2

run.sh (journey `package`) runs the phases in this order on one profile."""
import base64
import hashlib
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import time
import wave

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "user-journeys"))

from selenium.webdriver.common.by import By  # noqa: E402
from selenium.webdriver.common.keys import Keys  # noqa: E402

from common import APP, Journey, connect, reply, invoke, screenshot, text_of, until, wait_for  # noqa: E402
from mock_model import DIAGRAM_REPLY, SAVER_REPLY  # noqa: E402

OUT, PHASE = pathlib.Path(sys.argv[1]), sys.argv[2]
CONFIG = pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop"
MANIFEST = CONFIG / "data-format.json"
KEPT = OUT / "package-state.json"
TITLE = "Cortex can.*open your data"
RESET_TITLE = "Reset tool and conn.* configuration"
RESET_KEYS = os.environ.get("CORTEX_SMOKE_RESET_KEYS", "Return").split()
SAID = "A chat from before the reset"
ANSWER = "Hello from the test model"


def files(folder):
    """Every file under `folder` with its digest, to tell whether anything changed."""
    return {p.relative_to(folder).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(folder.rglob("*")) if p.is_file()}


def inside(d, css, script):
    """Runs `script` inside a sandboxed frame."""
    d.switch_to.frame(until(lambda: d.find_element(By.CSS_SELECTOR, css), css, 30))
    try:
        return d.execute_script(script)
    finally:
        d.switch_to.default_content()


def send(d, text, answer):
    box = until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "the message box", 20)
    box.send_keys(text, Keys.RETURN)
    reply(d, answer)


def draw(j, d):
    @j.step("an app made in a chat is drawn with its content")
    def _():
        send(d, "[mock:save] A counter", SAVER_REPLY)
        until(lambda: inside(d, ".app-stage iframe.app-frame", "return document.getElementById('count')?.textContent") == "count 0",
              "the app's text in its frame", 30)

    @j.step("a diagram in a reply is drawn")
    def _():
        d.execute_script("document.querySelector('.sidebar [data-nav=new]').click()")
        until(lambda: not d.execute_script("return !!document.querySelector('.turn')"), "a new chat", 10)
        send(d, "[mock:diagram] The way home", DIAGRAM_REPLY)
        nodes = until(lambda: inside(d, "iframe.diagram-frame", """const svg = document.querySelector('svg');
            return svg && svg.getBoundingClientRect().height > 20 && ['Leave', 'Arrive'].every((t) => svg.textContent.includes(t))
                && svg.querySelectorAll('.node').length;"""), "the diagram's two nodes", 30)
        return f"{nodes} nodes"


    @j.step("the package carries the list of reported packages")
    def _():
        found = invoke(d, "chat_packages_report")["list"]
        assert found["kind"] == "ready", found
        return f"{found['info']['reports']} reports, {found['days']} days old"


def reset(j, d):
    @j.step("after a chat, the reset in Settings is confirmed and Cortex starts again with it applied")
    def _():
        send(d, SAID, ANSWER)
        # Encrypted, so that reading it later needs the key the keychain holds.
        invoke(d, "chat_set_encryption", {"on": True})
        # The reset is an advanced row, under Updates.
        d.find_element(By.TAG_NAME, "body").send_keys(Keys.CONTROL, "k")
        time.sleep(1)
        palette = d.switch_to.active_element
        palette.send_keys("Show advanced options")
        time.sleep(1)
        palette.send_keys(Keys.RETURN)
        time.sleep(1)
        d.execute_script("document.querySelector('.sidebar [data-nav=settings]').click()")
        until(lambda: d.execute_script("""const b = [...document.querySelectorAll('.settings-nav-list button')]
            .find((b) => b.innerText.trim() === 'Updates'); if (b) b.click(); return !!b;"""), "the Updates section", 20)
        until(lambda: d.execute_script("""const b = [...document.querySelectorAll('button')]
            .find((b) => b.textContent.trim() === 'Reset and restart\\u2026'); if (b) b.click(); return !!b;"""), "the reset button", 20)
        search = lambda: subprocess.run(["xdotool", "search", "--onlyvisible", "--name", RESET_TITLE], capture_output=True, text=True).stdout.split()
        window = until(search, "the dialog", 40)[-1]
        time.sleep(1)
        screenshot(None, OUT / "package-reset-dialog.png")
        subprocess.run(["xdotool", "windowfocus", "--sync", window, "key", *RESET_KEYS], check=False, timeout=10)
        until(lambda: not search(), "the dialog to close", 20)
        time.sleep(8)
        until(lambda: not (CONFIG / "reset-pending").exists(), "the reset to be applied by the next start", 40)


def kept(j, d, start):
    @j.step(f"{start} after the reset was applied: the encrypted chat from before it is still read")
    def _():
        until(lambda: d.execute_script("""const a = [...document.querySelectorAll('.sidebar .conv-link[data-chat-id]')]
            .find((e) => e.offsetParent); if (a) a.click(); return !!a;"""), "the chat in the list", 30)
        until(lambda: SAID in text_of(d, ".turn-user") and ANSWER in text_of(d, ".turn-assistant .markdown"), "both sides of the chat", 20)


# In place of a program of the system: notes what it was given, and whether the system's Python runs so.
TOLD = """#!/bin/sh
env > "$HOME/told-by-$(basename "$0")"
python3 -c 'import encodings' 2>> "$HOME/told-by-$(basename "$0")" && echo PYTHON-RUNS >> "$HOME/told-by-$(basename "$0")"
"""


def programs(j, d):
    """The image's libraries and modules are for Cortex: the system's own programs stop with them."""
    home = pathlib.Path(os.environ["HOME"])
    for name in ("ffmpeg", "xdg-open"):
        (home / "bin").mkdir(exist_ok=True)
        (home / "bin" / name).write_text(TOLD)
        (home / "bin" / name).chmod(0o755)

    def told(name, command):
        folder = CONFIG / "chat/sandbox/programs"
        folder.mkdir(parents=True)
        (folder / "clip.mp4").write_text("no video")
        try:
            # The stand-in makes no picture, so the app may say that it failed.
            d.execute_script("window.__TAURI__.core.invoke(arguments[0], { conversationId: 'programs', path: 'clip.mp4' }).catch(() => {});", command)
            time.sleep(1)
            return until(lambda: (home / f"told-by-{name}").read_text().splitlines(), f"{name} to be started", 20)
        finally:
            (folder / "clip.mp4").unlink()
            folder.rmdir()

    @j.step("a program of the system that Cortex starts gets none of the image's libraries, and Python runs")
    def _():
        lines = told("ffmpeg", "chat_video_poster")
        given = [line for line in lines if line.startswith(("LD_LIBRARY_PATH=", "PYTHONHOME=", "PYTHONPATH=", "PERLLIB=", "QT_PLUGIN_PATH="))]
        assert not given and "PYTHON-RUNS" in lines, [line[:160] for line in given] or lines[-3:]

    @j.step("what opens a file gets nothing of the image")
    def _():
        lines = told("xdg-open", "chat_open_workspace_file")
        given = [line for line in lines if re.search(r"/(appimage_extracted_|\.mount_)", line) and not line.startswith(("PWD=", "OLDPWD="))]
        assert not given and "PYTHON-RUNS" in lines, [line[:160] for line in given] or lines[-3:]


def sound(j, d):
    """Last of its start: without GStreamer's plugins WebKit closes the page, and the session with it."""
    def said(script, *args):
        d.execute_script("window.said = ''; const say = (what) => { window.said = String(what); };" + script, *args)
        return until(lambda: d.execute_script("return window.said"), "an answer, in a page that is still open", 20)

    @j.step("the microphone opens and hears a sound that the page plays")
    def _():
        # run.sh's own sound server, where the microphone hears the speaker.
        heard = said("""(async () => {
            const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
            const context = new AudioContext(), ear = context.createAnalyser(), tone = context.createOscillator();
            context.createMediaStreamSource(stream).connect(ear);
            tone.connect(context.destination);
            tone.start();
            const samples = new Float32Array(ear.fftSize);
            for (let i = 0; i < 100; i++) {
                await new Promise((next) => setTimeout(next, 100));
                ear.getFloatTimeDomainData(samples);
                if (Math.max(...samples) > 0.1) break;
            }
            stream.getTracks().forEach((track) => track.stop());
            await context.close();
            say(Math.max(...samples) > 0.1 ? 'heard' : 'silence');
        })().catch(say);""")
        assert heard == "heard", f"{heard} (sound.log says whether pulseaudio started)"

    @j.step("a short sound is played to its end, and the page stays open")
    def _():
        tone = io.BytesIO()
        with wave.open(tone, "wb") as out:
            out.setnchannels(1)
            out.setsampwidth(2)
            out.setframerate(8000)
            out.writeframes(bytes(8000))
        end = said("""const sound = new Audio('data:audio/wav;base64,' + arguments[0]);
            sound.onended = () => say('ended');
            sound.play().catch(say);""", base64.b64encode(tone.getvalue()).decode())
        assert end == "ended", end


def older_setup():
    """Makes the profile look as a build before v1 left it: the same files and no manifest."""
    MANIFEST.unlink()
    KEPT.write_text(json.dumps(files(CONFIG)), encoding="utf-8")


def older(j, d):
    @j.step("a data folder from before v1 is kept, every file as it was, and Cortex starts clean")
    def _():
        before = json.loads(KEPT.read_text(encoding="utf-8"))
        aside = until(lambda: sorted(CONFIG.parent.glob(CONFIG.name + "-antes-da-v1-*")), "the folder set aside", 10)[-1]
        after = files(aside)
        changed = sorted(k for k in before if after.get(k) != before[k])
        assert not changed, f"expected every old file unchanged; found {changed[:5]} missing or different"
        assert any(k.startswith("chat/conversations/") for k in before), "expected a chat among the old files"
        assert MANIFEST.is_file(), "expected a manifest in the new folder"
        return f"{len(before)} files in {aside.name}"

    @j.step("the window says where the old data is")
    def _():
        until(lambda: d.execute_script("return document.querySelector('.data-notice')?.innerText.includes('antes-da-v1')"),
              "the notice with the old folder", 20)


def newer(j):
    @j.step("data written by a newer version is refused with a message, left as it was, and the app closes")
    def _():
        MANIFEST.write_text('{"formatVersion":1,"formats":{"conversations":99}}\n', encoding="utf-8")
        before = files(CONFIG)
        log = open(OUT / "newer.log", "w")
        app = subprocess.Popen([APP], stdout=log, stderr=log)
        try:
            find = lambda: subprocess.run(["xdotool", "search", "--name", TITLE], capture_output=True, text=True).stdout.split()
            window = until(find, "the dialog", 40)[-1]
            time.sleep(1)
            screenshot(None, OUT / "package-newer.png")
            subprocess.run(["xdotool", "windowfocus", "--sync", window, "key", "Return"], check=False, timeout=10)
            code = wait_for(lambda: app.poll() is not None and f"exit {app.returncode}", 20)
            assert code, "expected the app to close after the dialog; found it still running"
        finally:
            if app.poll() is None:
                app.kill()
                app.wait()
        after = files(CONFIG)
        assert after == before, f"expected the folder untouched; found {sorted(set(before.items()) ^ set(after.items()))[:5]}"
        return code


def back(j, d):
    @j.step("with the manifest as this version wrote it, the same data opens again")
    def _():
        until(lambda: d.execute_script("return !!document.querySelector('.sidebar')"), "the window", 30)
        assert json.loads(MANIFEST.read_text(encoding="utf-8"))["formats"]["conversations"] != 99, "the newer manifest is still there"


journey = Journey("package", OUT)
if PHASE == "older-setup":
    older_setup()
    sys.exit(0)
if PHASE == "newer":
    newer(journey)
else:
    if PHASE == "back":
        MANIFEST.write_text(json.dumps(json.loads(KEPT.with_suffix(".manifest").read_text(encoding="utf-8"))), encoding="utf-8")
    d = journey.d = connect()
    if PHASE == "older":
        KEPT.with_suffix(".manifest").write_text(MANIFEST.read_text(encoding="utf-8"), encoding="utf-8")
    if PHASE.startswith("kept-"):
        kept(journey, d, {"kept-1": "one start", "kept-2": "two starts"}[PHASE])
    else:
        {"draw": lambda *on: (draw(*on), *([] if os.environ.get("CORTEX_FLATPAK_DIR") else [programs(*on)]), sound(*on)), "older": older, "back": back, "reset": reset}[PHASE](journey, d)
    # The restarted app is not the session of the driver any more: run.sh ends it with the driver.
    if PHASE != "reset":
        d.quit()
sys.exit(1 if journey.failed() else 0)
