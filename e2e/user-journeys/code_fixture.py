"""The world the `code` journey works in, made before the app starts, inside the journey's empty
profile ($HOME): a small git repository with a bare remote on disk, a fake `gh` on PATH, and the
repository approved for Code work. No network is needed.

Approving a folder is normally the folder picker's question; the GTK picker cannot be driven on a
bare X server, so the profile starts with the repository already approved, as if the user had
answered it (`code_folders` in the local account's settings).

    python3 code_fixture.py            # prints the repository's path
    python3 code_fixture.py api        # also approves a clone of it beside it, with that name
"""
import json
import os
import pathlib
import subprocess
import sys

HOME = pathlib.Path(os.environ["HOME"])
REPO = HOME / "work" / "demo"
REMOTE = HOME / "remote" / "demo.git"
BIN = HOME / "bin"
GH_STATE = HOME / "gh-state"

# The fake `gh`: `pr create` opens PR 12 with one passing check, `pr view` prints its state, and
# `pr merge` merges it the way GitHub does (the branch's tip goes onto the remote's main) and then
# reads as merged. Every call is logged to gh.log, which the journey reads.
GH = r"""#!/bin/sh
state=__STATE__
printf '%s\n' "$*" >> "$state/gh.log"
pr() {
  head=$(git rev-parse HEAD 2>/dev/null)
  printf '{"number":12,"title":"%s","url":"https://example.invalid/demo/pull/12","state":"%s","isDraft":false,"reviewDecision":"","statusCheckRollup":[{"name":"test","status":"COMPLETED","conclusion":"SUCCESS","detailsUrl":"https://example.invalid/demo/actions/runs/5/job/9"}],"headRefOid":"%s"}\n' "$(cat "$state/title" 2>/dev/null)" "$1" "$head"
}
case "$1 $2" in
  "--version "*) echo "gh version 2.99.0 (journey fake)" ;;
  "pr create")
    shift 2
    while [ $# -gt 0 ]; do [ "$1" = --title ] && printf '%s' "$2" > "$state/title"; shift; done
    echo OPEN > "$state/pr"
    echo "https://example.invalid/demo/pull/12" ;;
  "pr view") pr "$(cat "$state/pr" 2>/dev/null || echo OPEN)" ;;
  "pr merge")
    git push -q origin HEAD:refs/heads/main || exit 1
    echo MERGED > "$state/pr" ;;
  *) echo "fake gh: $*" >&2; exit 1 ;;
esac
"""


def git(*args, cwd=None):
    subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True)


def git_out(*args, cwd=None):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


def main():
    REMOTE.parent.mkdir(parents=True, exist_ok=True)
    git("init", "-q", "--bare", "-b", "main", str(REMOTE))
    REPO.mkdir(parents=True, exist_ok=True)
    git("init", "-q", "-b", "main", cwd=REPO)
    (REPO / "README.md").write_text("# Demo\n\nA small repository for the Code journey.\n")
    (REPO / "notes.txt").write_text("one\ntwo\nthree\n")
    (REPO / "cart.ts").write_text("import { Money } from './money';\nexport class Cart {}\n")
    (REPO / "money.ts").write_text("import { Currency } from './currency';\nexport class Money {}\n")
    (REPO / "currency.ts").write_text("export class Currency {}\n")
    git("add", ".", cwd=REPO)
    git("commit", "-q", "-m", "Start the demo", cwd=REPO)
    git("remote", "add", "origin", str(REMOTE), cwd=REPO)
    git("push", "-q", "-u", "origin", "main", cwd=REPO)

    # Beside it: in a folder with another repository inside, each command that may write asks first.
    clones = [REPO.parent / name for name in sys.argv[1:]]
    for clone in clones:
        git("clone", "-q", str(REPO), str(clone))

    BIN.mkdir(parents=True, exist_ok=True)
    GH_STATE.mkdir(parents=True, exist_ok=True)
    gh = BIN / "gh"
    gh.write_text(GH.replace("__STATE__", str(GH_STATE)))
    gh.chmod(0o755)

    config = pathlib.Path(os.environ.get("XDG_CONFIG_HOME", HOME / ".config")) / "io.github.morgadoo.cortex-desktop"
    account = config / "accounts" / "local"
    account.mkdir(parents=True, exist_ok=True)
    (account / "settings.json").write_text(json.dumps({"code_folders": [str(folder) for folder in (REPO, *clones)]}))
    print(REPO)


if __name__ == "__main__":
    main()
