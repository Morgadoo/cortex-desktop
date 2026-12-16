# Design: code-pillar-e2e

## Context

The user journeys drive the built app through tauri-driver and WebKitWebDriver under `xvfb-run`, one empty profile per journey. They are Python (selenium) and live outside every layer of docs/architecture.md: no app module imports them, and they import nothing from the app. The Code pillar's pieces (R3.1–R3.11) each have unit and backend tests; this change checks them together, in the window, in the order a user meets them.

## Decisions

### D1. One shared module for every journey

`common.py` holds what each journey repeated: `connect()` (start the app, wait for the sidebar, close the welcome), `skip_welcome()`, `wait_for()` and `screenshot()`. The welcome is closed through its "Skip setup" link, found as the only button in `.welcome-top`, so it works in any interface language; a profile with a provider never shows the welcome and the helper does nothing. The journeys keep their own steps and selectors.

Screenshots capture the virtual display's root window with ImageMagick's `import` when it is there: under Xvfb, WebKitWebDriver's capture came back black for the Code home and the chat of a task.

### D2. The display and the language are run.sh's job

`run.sh` sets `GDK_BACKEND=x11` and unsets `WAYLAND_DISPLAY` (inside a Wayland session GTK otherwise opened the window on the user's desktop, and the captures were empty), `WEBKIT_DISABLE_DMABUF_RENDERER=1` (Xvfb has no GPU; the old `WEBKIT_DISABLE_COMPOSITING_MODE` left the page half painted), and `LANG=en_US.UTF-8` (the journeys read English labels; a Portuguese desktop gave a Portuguese window). `CORTEX_DRIVER_PORT` (default 4444) lets two journeys, or two worktrees, run at once. The summary is emptied at the start, so a FAIL from an earlier run no longer fails this one.

### D3. The Code journey's world: no network, no picker

`code_fixture.py` runs inside the journey's empty `$HOME` before the app starts: a repository `work/demo` with two files and one commit, a bare remote `remote/demo.git` it is pushed to, `~/.gitconfig` with a name and email, and a fake `gh` in `~/bin`, which `run.sh` puts first on PATH. The fake `gh` answers `--version`, `pr create` (PR 12, one passing check), `pr view` (its JSON, `headRefOid` the current HEAD) and `pr merge` (a real `git push origin HEAD:main`, as GitHub would, then `MERGED`), and logs each call. A remote that is a path makes the app try `gh` (R3.8's route), so nothing reaches a network.

Approving a repository for Code is the folder picker's question, and the GTK picker cannot be driven on a bare X server; the profile starts with `code_folders` holding the repository, as if the user had answered it. Every other step goes through the window. Backend commands are called from the page only to check what the window shows against the record (`chat_task_list`), never to act.

### D4. Steps, and what the model does

Each step prints `pass` or `FAIL` with a detail and leaves a screenshot `code-<variant>-NN.png`; a failed step does not stop the next ones. With a model (`code`), the three tasks get one short prompt each, in "Edits on its own": a file change, then one shell command (two for the greeting task). File changes run without asking; each command asks, so the three tasks wait in "Needs you" together, which shows they run at once and that each shows its status; the board's "Needs you" column then holds all three. The journey then approves every card in each chat and checks the card goes away while the task works, and that no call was asked about twice (it records every `tool:approval_request`). Every wait is on a badge, a card or a file, with a timeout. The model is the providers file's: the README names a small one (claude-haiku-5-5 through an OpenAI-compatible gateway, or DeepSeek's flash model), never a large one, and the "Run by" choice of R3.10 is kept on Cortex.

Without a model (`code-offline`), the journey writes the two tasks' changes into their worktrees itself, then runs the same deterministic steps: worktrees and branches, sidebar and board, the changes staying in their own worktrees, the restore point, review, PR, merge, cleanup (worktree, branch here and on the remote, restore points all gone; the remote's `main` has the change) and archive (the folder goes, the branch stays, the uncommitted change is kept in a snapshot after the second warning).

### D5. The bugs, fixed where they are

- **Toasts under glass.** `.toast` draws a solid pill with `color: var(--bg)`; the glass material replaced its background with the elevated tint and kept the text colour, pale on pale. glass.css now gives a toast `--text` and an error toast `--danger`, both measured against `--bg-elevated` by the token contrast tests. A stylesheet test checks that every surface glass.css tints and whose text colour is meant for a solid fill gets a colour of its own there.
- **One call, two cards.** In a mode that asks before commands, `turn::tools::execute` asked (the chat's card) and then passed the call to the registry, whose untrusted-content gate asked again when the chat had read untrusted content; a command's own output counts. `CallContext` gains `confirmed`: the user approved this exact call on a card a moment ago. The gate then does not ask again, except for input with hidden text, which only the gate's card reveals. The gate's refusals are unchanged.
- **"Edits on its own" asked before edits.** The kernel says the mode does not ask for file changes, but `execute` passed `approved` only for Auto and Full auto, so the registry's default policy (`Ask` for a tool that declares none) showed a card for every edit; a card left unanswered while the user was in another task ended the turn as declined. `mode_approves` now settles the policy for file changes in that mode too.

How the change is approved and sandboxed: the journey runs the app with an empty profile in a temporary home; the model works only in the tasks' worktrees, through the same approval cards as any chat, and the journey approves them. The two backend fixes ask the user no less: a call still asks once when the mode or the gate wants it, and hidden text still gets the gate's card.

### D6. Not in CI

The journeys need a display server, WebKitWebDriver, tauri-driver, a debug build and, except `perf` and `code-offline`, a model key. CI runs the unit and backend tests; the journeys are run by a person (or an agent) before a phase is called done, and their results are recorded in this design's "Results" section, as the README asks.

## Risks

- A model may answer without running a command, or run a different one. The prompts name the exact command; a run that does not reach "Needs you" in all three tasks fails that step with the badges it saw, and can be run again.
- The Changes panel redraws as its lists load; a click on "Commit all" while it redraws was lost once in five runs. The journey types the message and clicks again (up to three times) and the step says so only if all fail. Follow-up: the panel should keep the message box across redraws.

## Results

Recorded on 2026-12-16, Linux (Fedora toolbox), debug build of this branch on master 29eb1f93, Xvfb 1440×900, tauri-driver 2.2.0, WebKitWebDriver (webkitgtk6.0 2.54.3).

| Journey | Result |
|---|---|
| `code` (claude-haiku-5-5 through an OpenAI-compatible gateway) | 12 of 12 steps pass. The three tasks were "Working" together, then "Needs you" together (board: 3 in "Needs you"); 4 command cards (1, 1 and 2), each gone after Continue, one request per call; the changes stayed in their own worktrees; restore point made and gone back to; PR #12 opened ("CI passed"), merged ("Merged"), cleaned up; the changelog task archived after the second warning, its uncommitted file in `refs/cortex/archive/…`. About 4 minutes, 3 model turns |
| `code-offline` | 10 of 10 steps pass (last two runs). One earlier run lost the "Commit all" click (Risks), which the journey now retries |
| `perf` | Passes. Median of three replays of 20,000 characters: 1001 frames, frame time p50 1 ms, p95 1 ms, max 5 ms, growth 1, 1 sidebar and 1 main render, 1073 Markdown conversions |
| `checklist`, light and dark, with no model key | Every step that needs no answer passes: start, regenerate and edit (on the error answer), the four composer menus, Shift+Tab, the four settings sections, the navigation by pillars with Library and Connections, Ctrl+K, the language round trip, no page errors. Stop mid-answer, the Alt+Enter queue and Sources need a streaming answer and fail without one |
| `multitask`, `adapt` | Not run: every step needs a streaming answer |

Before the fixes, the same `code` journey failed three ways: the toasts read as blank, "Edits on its own" stopped each file edit for a card (two tasks ended declined while the journey was in another chat), and the greeting task's second command showed a second card after Continue (the `sleep 110` report: request ids `approval-2` and `approval-3` for one call, the second with "read content from shell").
