"""The everyday suite's cases (change `eval-suite-everyday`): what each one expected, what it
found, the saved state it read, and one report per case.

A case passes or fails on what was saved or sent, never on what a reply says. Each writes
`OUT/report/<case>/report.json` with the fields of the headless run's report (R13.1a,
`chat/cli/headless_code.rs`), and keeps beside it the state it read.

    python3 suite.py --summary OUT PART...     every case of those parts, and the ones missing
    python3 suite.py --tally OUT RUN...        the runs of `suite.sh --real`, side by side
"""
import json
import os
import pathlib
import re
import shutil
import sys
import time

# The nineteen cases, by part. A case with no report counts as failed.
CASES = {
    "return": ["private-after-restart", "attachment-after-restart", "reminder-missed",
               "routine-missed-fails", "trash-and-back", "app-keeps-progress", "mode-kept"],
    "knows": ["memory-used-and-forgotten", "project-stays-inside", "decision-from-another-chat",
              "library-source", "cost-saved", "result-origin", "vault-note"],
    "hands": ["keyboard-task", "keyboard-decline", "edit-keeps-earlier", "automatic-no-card",
              "automatic-push-declined"],
}
# The cases asked of a real model too (suite.sh --real), judged also by what it answered. Left out,
# because they ask the model nothing or only a test model can do it: trash-and-back, reminder-missed,
# keyboard-task and vault-note, and the routine a service refuses in routine-missed-fails.
REAL = {
    "real": ["memory-used-and-forgotten", "project-stays-inside", "decision-from-another-chat", "library-source",
             "result-origin", "edit-keeps-earlier", "decline-respected", "usage-saved",
             "attachment-after-restart", "routine-missed", "private-after-restart"],
}
# The fields of `Report` in chat/cli/headless_code.rs, in its order (test_suite.py compares).
FIELDS = ("prompt", "model", "folder", "place", "ending", "exit_code", "message", "answer",
          "model_calls", "tool_calls", "failed_tool_calls", "stuck_nudges", "stuck_stopped",
          "input_tokens", "output_tokens", "cached_tokens", "cost", "priced_cost", "seconds",
          "diff", "kept", "steps")
MODEL = f"local/{os.environ['CORTEX_REAL_MODEL']}" if os.environ.get("CORTEX_REAL_MODEL") else "openai/test-model"


class Failed(Exception):
    def __init__(self, expected, found):
        super().__init__(f"expected {expected}; found {found}")


def clip(value, limit=300):
    text = value if isinstance(value, str) else json.dumps(value, ensure_ascii=False, default=str)
    return text if len(text) <= limit else text[:limit] + "…"


def config_dir():
    """The app's settings folder in this run's throwaway profile."""
    return pathlib.Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop"


def saved_chats():
    """Every conversation as its file on disk holds it, by id."""
    found = {}
    for path in (config_dir() / "chat" / "conversations").glob("*.json"):
        try:
            found[path.stem] = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            pass  # being written
    return found


def saved_chat(marker):
    """The one saved conversation holding `marker`, as (id, record)."""
    from common import until

    def find():
        found = [(k, v) for k, v in saved_chats().items() if marker in json.dumps(v.get("messages"), ensure_ascii=False)]
        return found[0] if len(found) == 1 else None

    return until(find, f"one saved chat holding {marker!r}", 20)


def chat_file(chat_id):
    return config_dir() / "chat" / "conversations" / f"{chat_id}.json"


def requests_with(marker):
    """The completions whose request told the model `marker`."""
    from common import model_calls
    return [r for r in model_calls() if marker in r["sent"]]


def turn_request(question):
    """What the model was told when it was asked `question`: the turn's own first request, not the
    title, the follow-ups or the chat's card."""
    from common import model_calls, until
    found = until(lambda: [r for r in model_calls() if r["stream"] and question in r["user"]],
                  f"a request for {question!r}", 30)
    return found[0]["sent"]


class Ui:
    """The few things a person does in more than one case."""

    def __init__(self, d):
        self.d = d
        self.js = d.execute_script

    def nav(self, entry):
        self.js("document.querySelector(arguments[0]).click()", f".sidebar [data-nav='{entry}']")

    def box(self):
        from selenium.webdriver.common.by import By
        return self.d.find_element(By.CSS_SELECTOR, "textarea.composer-input")

    def new_chat(self):
        from common import until
        self.nav("new")
        until(lambda: self.js("return !!document.querySelector('textarea.composer-input') && !document.querySelector('.turn')"),
              "a new chat", 10)

    def send(self, text, answer="Hello from the test model"):
        """Sends from the composer and waits for the reply to end."""
        from selenium.webdriver.common.keys import Keys
        from common import reply
        self.box().send_keys(text, Keys.RETURN)
        return reply(self.d, answer)

    def new_project_chat(self, name):
        """A project's page, then its own "New chat"."""
        from common import click_text, text_of, until
        self.nav("projects")
        until(lambda: self.js("""const all = [...document.querySelectorAll('.projects-page button, .projects-page [role=button], .projects-page a')];
              const b = all.find((e) => e.textContent.includes(arguments[0])); if (!b) return false; b.click(); return true;""", name), f"the project {name}", 10)
        until(lambda: name in text_of(self.d, ".project-page h1"), "the project's page", 10)
        click_text(self.d, "New chat", ".project-page")
        until(lambda: self.js("return !!document.querySelector('textarea.composer-input') && !document.querySelector('.turn')"),
              "a new chat in the project", 10)

    def open_chat(self, title, marker):
        """From the sidebar, as a person goes back to a chat."""
        from common import text_of, until
        self.nav("chat")
        until(lambda: self.js("""const b = [...document.querySelectorAll('.sidebar .conv-link')].find((e) => e.textContent.includes(arguments[0]));
              if (!b) return false; b.click(); return true;""", title), f"the chat {title!r} in the sidebar", 20)
        until(lambda: marker in text_of(self.d, ".transcript"), "the chat on screen", 20)

    def private(self):
        """Turns Private on through the model menu's link to Privacy."""
        from common import invoke, until
        until(lambda: self.js("const b = document.querySelector('.composer .model-btn'); if (!b) return false; b.click(); return true;"),
              "the model menu", 10)
        # With a model of the person's own choice, the menu opens on the list: the link is one page back.
        until(lambda: self.js("""if (document.querySelector('.profile-private')) return true;
                                 [...document.querySelectorAll('.popover .menu-item')].find((b) => b.textContent.trim() === 'Profiles')?.click(); return false;"""), "Private's link in the model menu", 10)
        self.js("document.querySelector('.profile-private').click()")
        until(lambda: self.js("return !!document.querySelector('.privacy-private input')"), "Private's switch", 10)
        self.js("document.querySelector('.privacy-private input').click()")
        until(lambda: invoke(self.d, "chat_model_profiles")["settings"]["private"], "Private on", 10)
        self.close_settings()

    def close_settings(self):
        """By its Close button, then waits until nothing of it is left."""
        from common import until
        self.js("[...document.querySelectorAll('.modal-close, [aria-label=Close], [title=Close]')].pop()?.click()")
        until(lambda: not self.js("return !!document.querySelector('.profile-private, .privacy-private')"),
              "the menu and Settings to close", 10)

    def reload(self):
        """Reads again what a setup wrote behind the window's back."""
        from common import until
        self.js("window.before = true; location.reload()")
        until(lambda: self.js("return !window.before && !!document.querySelector(\".sidebar [data-nav='new']\")"), "the window again", 20)


def write_report(out, name, seconds, failure="", prompt="", model_calls=0):
    """One case's report.json; returns its folder."""
    folder = pathlib.Path(out) / "report" / name
    folder.mkdir(parents=True, exist_ok=True)
    values = {"prompt": prompt, "model": MODEL, "folder": "", "place": "worktree",
              "ending": "unverified" if failure else "done", "exit_code": 4 if failure else 0,
              "message": failure, "answer": "", "model_calls": model_calls, "tool_calls": 0,
              "failed_tool_calls": 0, "stuck_nudges": 0, "stuck_stopped": False, "input_tokens": 0,
              "output_tokens": 0, "cached_tokens": 0, "cost": 0.0, "priced_cost": None,
              "seconds": round(seconds, 1), "diff": "", "kept": None, "steps": []}
    (folder / "report.json").write_text(json.dumps({k: values[k] for k in FIELDS}, indent=2), encoding="utf-8")
    return folder


class Case:
    def __init__(self, out, name, prompt):
        self.name, self.prompt = name, prompt
        self.dir = pathlib.Path(out) / "report" / name
        self.dir.mkdir(parents=True, exist_ok=True)

    def keep(self, label, value):
        """Keeps the state a verdict rests on: a file or folder as it is, anything else as JSON."""
        if isinstance(value, pathlib.Path):
            if value.is_dir():
                shutil.copytree(value, self.dir / label, dirs_exist_ok=True)
            elif value.is_file():
                shutil.copy(value, self.dir / label)
            else:
                (self.dir / label).write_text("(no such file)\n", encoding="utf-8")
        else:
            (self.dir / f"{label}.json").write_text(
                json.dumps(value, indent=2, ensure_ascii=False, default=str), encoding="utf-8")
        return value

    def check(self, ok, expected, found):
        if not ok:
            raise Failed(expected, clip(found))


class Part:
    """One part of the suite in one launch of the app."""

    def __init__(self, part, out, phase=""):
        self.part, self.phase = part, phase
        self.out = pathlib.Path(out)
        self.out.mkdir(parents=True, exist_ok=True)
        self.carried = self.out / "carried.json"
        self.d = None
        self.broken = False

    def start(self):
        from common import connect
        try:
            # A profile with a service set up shows no welcome, so there is none to wait for.
            self.d = connect(skip=False)
        except Exception as e:  # noqa: BLE001 — every case of the part says why
            for name in (CASES | REAL)[self.part]:
                self.report(name, "", 0, f"expected the app to start; found {type(e).__name__}: {clip(str(e))}")
            raise SystemExit(1)
        return self.d

    def _calls(self):
        from common import model_calls
        try:
            return len(model_calls())
        except Exception:  # noqa: BLE001
            return 0

    def _clear(self):
        """Closes what an earlier case left open when it failed, so that it fails alone."""
        for _ in range(3):
            try:
                if not self.d.execute_script("""const open = [...document.querySelectorAll('.modal-backdrop:not(.leaving)')];
                        if (!open.length) return false;
                        const top = open[open.length - 1], close = top.querySelector('.modal-close');
                        if (close) close.click();
                        else document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}));
                        return true;"""):
                    return
            except Exception:  # noqa: BLE001 — the case itself then says what is wrong
                return
            time.sleep(0.3)

    def _run(self, name, fn, prompt):
        """Runs `fn(case)`; returns (value, failure text, seconds, model calls)."""
        case = Case(self.out, name, prompt)
        self._clear()
        start, before, failure, value = time.time(), self._calls(), "", None
        try:
            value = fn(case)
        except Failed as e:
            failure = str(e)
        except Exception as e:  # noqa: BLE001 — a case reports, it does not raise
            first = str(e).strip().splitlines()
            first = first[0] if first else ""
            late = re.fullmatch(r"timed out after (\d+)s waiting for (.+)", first)
            failure = (f"expected {late[2]}; found it had not happened after {late[1]} s" if late else
                       f"expected the case to run to its end; found {type(e).__name__}: {clip(first)}")
        if failure:
            from common import screenshot
            try:
                screenshot(self.d, case.dir / "screen.png")
            except Exception:  # noqa: BLE001
                pass
            failure += f"; evidence: {case.dir.relative_to(self.out.parent).as_posix()}/"
        return value, failure, time.time() - start, self._calls() - before

    def report(self, name, prompt, seconds, failure, calls=0):
        write_report(self.out, name, seconds, failure, prompt, calls)
        print(f"{'FAIL' if failure else 'pass':5} suite-{self.part}: {name}: {failure or f'{seconds:.1f} s'}", flush=True)

    def case(self, name, fn, prompt=""):
        """A case that is arranged and judged in this launch."""
        _, failure, seconds, calls = self._run(name, fn, prompt)
        self.report(name, prompt, seconds, failure, calls)

    def arrange(self, name, fn):
        """The part of a case done before the app is closed; what it returns is carried over."""
        value, failure, seconds, calls = self._run(name, fn, "")
        data = json.loads(self.carried.read_text(encoding="utf-8")) if self.carried.exists() else {}
        data[name] = {"value": value, "failure": failure, "seconds": seconds, "calls": calls}
        self.carried.write_text(json.dumps(data), encoding="utf-8")

    def judge(self, name, fn, prompt=""):
        """The part done after the app opened again: `fn(case, carried)`."""
        data = json.loads(self.carried.read_text(encoding="utf-8")) if self.carried.exists() else {}
        before = data.get(name)
        if before is None:
            return self.report(name, prompt, 0, "expected the first launch to set the case up; found nothing carried over")
        if before["failure"]:
            return self.report(name, prompt, before["seconds"], f"before closing: {before['failure']}", before["calls"])
        _, failure, seconds, calls = self._run(name, lambda case: fn(case, before["value"]), prompt)
        self.report(name, prompt, seconds + before["seconds"], failure, calls + before["calls"])


def tally(out, parts):
    """A line per case of the runs of `--real`: how many times it passed, and why it did not."""
    out, passed, total = pathlib.Path(out), 0, 0
    print("| Case | Passed | Seconds, each run |\n|---|---|---|")
    failures = []
    for name in REAL["real"]:
        found = [out / part / "report" / name / "report.json" for part in parts]
        reports = [json.loads(p.read_text(encoding="utf-8")) if p.is_file() else None for p in found]
        good = sum(1 for r in reports if r and r["exit_code"] == 0)
        passed, total = passed + good, total + len(parts)
        print(f"| {name} | {good} of {len(parts)} | {', '.join(str(r['seconds']) if r else '-' for r in reports)} |")
        failures += [f"FAIL {part} {name}: {r['message'] if r else 'no report'}" for part, r in zip(parts, reports) if not r or r["exit_code"]]
    print("\n".join(failures))
    print(f"{passed} of {total} passed")
    return 0 if passed == total else 1


def summary(out, parts):
    """A line per case; 1 when any failed or left no report."""
    out, failed, total = pathlib.Path(out), [], 0
    print("| Case | Part | Status | Seconds |\n|---|---|---|---|")
    for part in parts:
        for name in CASES[part]:
            total += 1
            path = out / part / "report" / name / "report.json"
            report = json.loads(path.read_text(encoding="utf-8")) if path.is_file() else None
            status = "missing" if report is None else "passed" if report["exit_code"] == 0 else "failed"
            print(f"| {name} | {part} | {status} | {'-' if report is None else report['seconds']} |")
            if status != "passed":
                failed.append((name, report["message"] if report else
                               f"expected a report; found none; evidence: {part}/run.log"))
    for name, message in failed:
        print(f"FAIL {name}: {message}")
    print(f"{total - len(failed)} of {total} cases passed")
    return 1 if failed else 0


if __name__ == "__main__":
    if len(sys.argv) < 4 or sys.argv[1] not in ("--summary", "--tally"):
        sys.exit(__doc__)
    sys.exit((summary if sys.argv[1] == "--summary" else tally)(sys.argv[2], sys.argv[3:]))
