"""The streaming-render measurement (docs/performance.md) in the real app: switch on the perf flag,
reload, stream a synthetic 20,000-character answer through the page three times with
`cortexPerf.replay()`, and write the median report to $OUT/perf.json. No model is called."""
import json
import pathlib
import statistics
import sys
import time

from selenium import webdriver
from selenium.webdriver.common.options import ArgOptions

OUT = pathlib.Path(sys.argv[1])
THEME = sys.argv[2] if len(sys.argv) > 2 else "light"
RUNS = 3
APP = str(pathlib.Path(__file__).resolve().parents[2] / "src-tauri/target/debug/cortex-desktop")

opts = ArgOptions()
opts.set_capability("browserName", "wry")
opts.set_capability("tauri:options", {"application": APP})
d = webdriver.Remote(command_executor="http://127.0.0.1:4444", options=opts)
d.set_window_size(1280, 840)
time.sleep(6)


def median_report(reports):
    """Each number is the median of the runs, so one slow run does not set the result."""
    def merge(values):
        first = values[0]
        if isinstance(first, dict):
            return {k: merge([v[k] for v in values]) for k in first}
        if isinstance(first, (int, float)):
            return statistics.median(values)
        return first
    return merge(reports)


status = 0
try:
    d.set_script_timeout(180)
    # The flag is read when the page starts; the theme is the stored preference.
    d.execute_script("localStorage.setItem('cortex.perf', '1'); localStorage.setItem('theme', arguments[0]); location.reload();", THEME)
    time.sleep(6)
    assert d.execute_script("return document.documentElement.dataset.theme") == THEME
    assert d.execute_script("return typeof window.cortexPerf") == "object", "the perf flag did not switch the measurement on"
    reports = []
    for run in range(RUNS):
        report = d.execute_async_script(
            "const done = arguments[arguments.length - 1];"
            "window.cortexPerf.replay({ chars: 20000, chunk: 20 }).then(done, (e) => done({ error: String(e) }));"
        )
        assert "error" not in report, report["error"]
        reports.append(report)
        print(f"run {run + 1}: frame p95 {report['frameMs']['p95']} ms, sidebar renders {report['sidebarRenders']}", flush=True)
        time.sleep(2)
    result = {"theme": THEME, "runs": reports, "median": median_report(reports)}
    (OUT / "perf.json").write_text(json.dumps(result, indent=2))
    # The replay leaves nothing behind: no chat in the list, the app still answers.
    left = d.execute_script("return document.querySelectorAll('.sidebar [data-id^=\"perf-replay-\"], .sidebar a[href*=\"perf-replay-\"]').length")
    print(f"{'pass' if left == 0 else 'FAIL'}  perf: median {json.dumps(result['median'])}", flush=True)
    status = 0 if left == 0 else 1
except Exception as e:  # noqa: BLE001 — a journey reports, it does not raise
    print(f"FAIL  perf: {e}", flush=True)
    status = 1
finally:
    try:
        d.get_screenshot_as_file(str(OUT / "perf.png"))
    except Exception:  # noqa: BLE001
        pass
    d.quit()
sys.exit(status)
