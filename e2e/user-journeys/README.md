# User journeys

The real app, a real model, driven like a user would: through `tauri-driver` (WebDriver) under a
virtual display. They check what a person sees in the native app.

```sh
npm run build:webview && (cd src-tauri && cargo build)
CORTEX_TEST_PROVIDERS=my-providers.json DEEPSEEK_API_KEY=… e2e/user-journeys/run.sh all
e2e/user-journeys/run.sh code-offline   # or perf, or projects: no model needed
```

| Journey | Checks |
|---|---|
| `checklist` (light and dark) | Send and stream; stop mid-answer; regenerate (or Answer now when stopped before any text); edit a prompt; the `/`, `@`, `#` and `:` menus; Shift+Tab modes; Alt+Enter queue; the Sources panel; the four basic settings sections; the navigation by pillars (Chat, Projects, Agents, and Code only once advanced options are on; Library (one page: Memories, File libraries and Instructions tabs) and Connections at the foot; ↓ between entries and Ctrl+Shift+4); Ctrl+K search; switching the interface language and back with no English left |
| `multitask` | An answer keeps streaming after you leave its chat, and shows its progress in the sidebar; coming back shows the text so far, still growing; an unsent draft survives switching away; two chats answer at once; a chat that finishes while you are elsewhere is marked unread; after the app is killed mid-answer, the chat shows what had streamed and Continue finishes it |
| `adapt` | Cortex adapts and grows with its user. What you tell it about yourself in one chat ("I'm vegetarian, I live in Porto") is saved as facts, listed under Library → Memories where you can edit or delete them, and used by a new chat that was never told (a meat-free dinner, a market in Porto). Then, with the three learning switches turned on under Library → Memories: a ready-made agent's repeated procedure (a weekly price check) is kept as a skill, off until reviewed, and the chat says so; the weekly review finds the fact said twice and proposes forgetting one, changing nothing until asked; the daily evals score the starter suite on your model |
| `code` | The Code pillar end to end (roadmap R3.12), in a throwaway repository with a bare remote on disk and a fake `gh` on PATH, so nothing but the model needs a network. Advanced options on so Code shows; three tasks created, each in its own worktree and branch, and listed in the sidebar and on the board; one short turn each in "Edits on its own", so the three wait for the user at once ("Needs you" in the sidebar and on the board); each command card approved, and gone once approved, with no call asked about twice; the changes stay in their own worktrees; a restore point made and gone back to; a task's changes reviewed and committed, its PR opened, merged and cleaned up (worktree, branch here and on the remote, restore points); another task archived, its branch kept |
| `code-offline` (no model, no provider file) | The same without a model: the journey writes two tasks' changes into their worktrees itself, then checks the worktrees, sidebar, board, restore point, review, PR, merge, cleanup and archive |
| `projects` (no model, no provider file) | The project page (roadmap R4.1), against a profile seeded with two projects and their chats: creating a project opens its page with the tabs Notebook, Decisions, Files, Chats and Memories (Chats selected); Notebook and Decisions say they are empty and promise nothing; a decision typed on the Decisions tab is in force and counted, and withdrawn it moves to Earlier (R4.4); ←/→ move the focus along the tabs, wrapping, Home and End too, Enter opens one, with a focus ring; Back and Forward walk the tabs; the instructions are edited on the page, kept while switching tabs, saved (read back from the store) and Escape cancels; a fact added on the Memories tab is scoped to the project and not shown on another; the Chats tab lists only the project's two chats, newest first, one opens and Back returns; New chat starts a chat in the project; no sideways scroll in a 640 px window. The Library's project scope (R4.8): "View in Library" opens the Library scoped to the project with its counts; Memories lists only the project's fact and Pages says it is not kept per project; Everything lists every fact; the scope chosen is remembered after a reload |
| `perf` (no model, no provider file) | The streaming-render measurement of [docs/performance.md](../../docs/performance.md): with the perf flag on, `cortexPerf.replay()` streams a synthetic 20,000-character answer three times in the light theme; the median report (frame time, sidebar and main renders, Markdown conversions) goes to `out/perf.json`, and no chat is left behind. Run it with `e2e/user-journeys/run.sh perf` |

`my-providers.json` is a `chat/providers.json` with the provider enabled and `defaultModel` set,
for example `{"providers":{"deepseek":{"enabled":true}},"defaultModel":"deepseek/deepseek-flash"}`;
the key is read from the provider's environment variable. Through an OpenAI-compatible gateway,
with `OPENAI_BASE_URL` and `OPENAI_API_KEY` in the environment:
`{"providers":{"openai":{"enabled":true,"customModels":["claude-haiku-5-5"]}},"defaultModel":"openai/claude-haiku-5-5"}`.
Use a small, cheap model; the journeys keep their turns short. Each journey starts from an empty
profile. Results (`pass`/`FAIL` per step) and a screenshot after each step go to `out/`.

The app runs on the virtual display (X11, even inside a Wayland session) in English.
`CORTEX_DRIVER_PORT` (default 4444) picks tauri-driver's port, so two runs can share a computer.
The first-run welcome is closed with "Skip setup" (`common.py`). In the `code` journeys the
repository starts approved for Code, as if the user had answered the folder picker's question,
which cannot be driven on a bare X server. With no Secret Service (a fresh home has none) the
app saves no artifact; no journey needs one. CI does not run the journeys: record a run's results
in the change that ran it (for R3.12, openspec/changes/code-pillar-e2e/design.md).

What a model writes varies, so a step that depends on its timing (stopping mid-answer, the kill
during streaming) can need a second run; the script waits for the state it needs rather than for
fixed times where it can.
