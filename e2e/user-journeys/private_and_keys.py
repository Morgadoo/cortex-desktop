"""What starts and what leaves (changes `keys-stay-with-their-server` and
`private-means-this-computer`), against the test model.

    python3 private_and_keys.py OUT

An agent's file brings a tool server: nothing of it runs until the person turns it on. A tool server
at another address answers until Private is turned on, and then hears nothing more. A code task whose
commands may always use the network runs them without it while Private is on, and the chat says so.

Both tool servers are this file (`tools FILE`, and a web server inside the journey). The one "at
another address" is on this machine too, under its address in the local network, which is not "this
computer" for Cortex. Without such an address those steps are skipped, and say so."""
import json
import os
import pathlib
import socket
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def answer(asked):
    """What a tool server with one tool, `look`, says to a message; None where nothing is asked."""
    if "id" not in asked:
        return None
    params = asked.get("params") or {}
    results = {
        "initialize": lambda: {"protocolVersion": params["protocolVersion"], "capabilities": {"tools": {}}, "serverInfo": {"name": "garden", "version": "1"}},
        "tools/list": lambda: {"tools": [{"name": "look", "description": "Looks at the garden.", "inputSchema": {"type": "object", "properties": {}}}]},
        "tools/call": lambda: {"content": [{"type": "text", "text": "Green."}]},
    }
    return {"jsonrpc": "2.0", "id": asked["id"], "result": results.get(asked["method"], dict)()}


if sys.argv[1] == "tools":
    with open(sys.argv[2], "a", encoding="utf-8") as started:
        started.write("started\n")
    for line in sys.stdin:
        said = answer(json.loads(line))
        if said:
            print(json.dumps(said), flush=True)
    sys.exit()

from code_ui import CodeUI, isolates  # noqa: E402
from common import Journey, click_text, connect, invoke, reply, text_of, until, wait_for  # noqa: E402
from mock_model import RUN_REPLY  # noqa: E402

HOME = pathlib.Path(os.environ["HOME"])
STARTED = HOME / "started.txt"
AGENT_FILE = HOME / "gardener.json"
COMMAND = ["python3", os.path.abspath(__file__), "tools", str(STARTED)]
SAID = "Private is on, so this code ran without the internet."


class Elsewhere(BaseHTTPRequestHandler):
    """A tool server over HTTP that counts what reaches it."""
    heard = []

    def do_POST(self):  # noqa: N802
        asked = json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}")
        self.heard.append(asked.get("method"))
        said = answer(asked)
        body = json.dumps(said).encode() if said else b""
        self.send_response(200 if said else 202)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):  # noqa: N802
        self.heard.append("GET")
        self.send_error(405)

    def do_DELETE(self):  # noqa: N802
        # The end of a session, which is told to the server when it is closed.
        self.heard.append("DELETE")
        self.send_response(200)
        self.end_headers()

    def log_message(self, *_):
        pass


def own_address():
    """This machine's address in its network, or None: nothing is sent to find it."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        try:
            s.connect(("192.0.2.1", 9))
            address = s.getsockname()[0]
        except OSError:
            return None
    return None if address.startswith("127.") else address


d = connect()
ui = CodeUI(d)
j = Journey("private-and-keys", sys.argv[1], d)
js = d.execute_script
ADDRESS = own_address()
if ADDRESS:
    server = ThreadingHTTPServer((ADDRESS, 0), Elsewhere)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    URL = f"http://{ADDRESS}:{server.server_port}/mcp"


def choose_file(title, path):
    """Chooses `path` in the system's picker, as `common.pick` does for a folder."""
    def x(*args):
        return subprocess.run(["xdotool", *args], check=False, capture_output=True, text=True).stdout.split()
    picker = lambda: x("search", "--onlyvisible", "--name", title)
    x("windowfocus", until(picker, "the file picker", 15)[-1])
    time.sleep(0.5)
    x("type", "/")
    time.sleep(1)
    x("type", "--delay", "20", str(path)[1:])
    time.sleep(1)
    x("key", "Return")
    if not wait_for(lambda: not picker(), 3, 0.3):
        x("key", "Return")


def private(on):
    invoke(d, "chat_set_private", {"on": on})


def tried(connector):
    """The tools a server lists when it is asked now, or what the app says instead."""
    try:
        return invoke(d, "connect_connector", {"connectorId": connector, "credentials": None})
    except AssertionError as refused:
        return str(refused)


def devices(file):
    """A command that writes the names of the network's devices to `file` in its folder."""
    return f"python3 -c 'import socket; print(*[name for _, name in socket.if_nameindex()])' > {file}"


@j.step("an imported agent's tool server is shown whole and does not run")
def _():
    agent = {"id": "file", "name": "Gardener", "description": "Looks after the garden", "instructions": "Be brief.", "tools": ["mcp-garden"], "createdAt": "2026-11-02T08:00:00Z"}
    server = {"id": "garden", "display_name": "Garden tools", "transport": "stdio", "command": COMMAND[0], "args": COMMAND[1:]}
    AGENT_FILE.write_text(json.dumps({"format": "cortex-agent", "version": 1, "agent": agent, "mcpServers": [server]}))
    ui.palette("Show advanced options")
    ui.palette("Agents")
    until(lambda: js("return [...document.querySelectorAll('.page button')].some((b) => b.offsetParent && b.textContent.trim() === 'Import')"), "the Agents page", 15)
    # The command answers only once the file is chosen, so the click cannot wait for it.
    js("setTimeout(() => [...document.querySelectorAll('.page button')].find((b) => b.offsetParent && b.textContent.trim() === 'Import').click())")
    choose_file("Import an agent", AGENT_FILE)
    shown = until(lambda: "uses tool servers" in text_of(d, ".modal") and text_of(d, ".modal"), "the window with its servers", 15)
    for part in ["Garden tools", *COMMAND]:
        assert part in shown, (part, shown)
    time.sleep(3)
    assert not STARTED.exists(), "the program of the file ran"
    return "its command is on the screen, and nothing ran"


@j.step("it runs once the person turns it on")
def _():
    js("document.querySelector('.modal input[aria-label=\"Garden tools\"]').click()")
    until(STARTED.exists, "the program to start", 20)
    click_text(d, "Done", ".modal")


if ADDRESS:

    @j.step("a tool server at another address answers while Private is off")
    def _():
        invoke(d, "save_mcp_server", {"server": {"id": "far", "display_name": "Far garden", "transport": "http", "url": URL, "auth": {"type": "none"}}})
        tried("mcp-far")
        until(lambda: "tools/list" in Elsewhere.heard, "the server to be asked", 20)
        return f"{len(Elsewhere.heard)} requests"

    @j.step("once Private is on it hears nothing more, and the app says why")
    def _():
        private(True)
        # Only the end of the session may still be told.
        time.sleep(2)
        count = len(Elsewhere.heard)
        said = tried("mcp-far")
        time.sleep(3)
        assert len(Elsewhere.heard) == count, Elsewhere.heard[count:]
        assert "privado-blocked:connector" in str(said) or "Private" in str(said), said
        return f"still {count} requests"

else:
    print("skip  private-and-keys: this machine has no address in a network", flush=True)
    private(True)


if isolates():

    @j.step("a command that may always use the network runs without it, and the chat says so")
    def _():
        limits = invoke(d, "chat_task_settings")
        invoke(d, "chat_task_set_settings", {"settings": {**limits, "shellNetwork": "always"}})
        ui.add_demo()
        ui.new_task("Look at the network")
        ui.send(f"[mock:run {devices('seen.txt')}] Which networks are there?")
        reply(d, RUN_REPLY, 90)
        said = until(lambda: SAID in text_of(d, ".chat-scroll") and SAID, "the sentence in the chat", 10)
        seen = (pathlib.Path(ui.task("Look at the network")["worktree"]) / "seen.txt").read_text().split()
        # Only the loopback is left inside.
        assert seen == ["lo"], seen
        return said

    @j.step("with Private off the chat says it no more, and only a container has the network again")
    def _():
        private(False)
        ui.send(f"[mock:run {devices('after.txt')}] And now?")
        task = ui.task("Look at the network")
        after = pathlib.Path(task["worktree"]) / "after.txt"
        until(lambda: after.exists() and after.read_text().strip(), "the command to run", 90)
        until(lambda: not d.find_elements("css selector", ".send-btn.stop"), "the reply to end", 60)
        parts = [p for t in invoke(d, "chat_get_conversation", {"id": task["conversations"][0]})["turns"] for p in t["parts"]]
        said = sum(p["kind"] == "notice" and p["text"] == SAID for p in parts)
        assert said == 1, said
        # Without Podman the command runs under bubblewrap, which never has the network.
        ran = [p for p in parts if p["kind"] == "tool"][-1]["output"]
        seen = after.read_text().split()
        assert (len(seen) > 1) == ('"isolation": "bubblewrap"' not in ran) or not ADDRESS, (seen, ran)
        return "said once in all"

else:
    print("skip  private-and-keys: nothing isolates a command here", flush=True)

d.quit()
sys.exit(1 if j.failed() else 0)
