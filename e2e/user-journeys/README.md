# User journeys

The real app, driven like a user would: through `tauri-driver` (WebDriver) under a virtual
display. They check what a person sees in the native app.

**In CI.** `run.sh ci` runs the journeys that need no paid model, on every change to the app's
code (the "User journeys" jobs of `.github/workflows/ci.yml`); a broken journey fails CI, and the
run's screenshots and logs are kept as an artifact. CI runs them as three jobs side by side,
`run.sh ci-1` to `ci-3`, by the lists at the top of `run.sh`. A new journey goes in one of those
lists, or in `outside_ci`; `run.sh check-shards` fails when it is in neither. `first-run` and `everyday` talk to
`mock_model.py`, an OpenAI-compatible stand-in on this computer also used by `image-endpoint`,
`canvas-recovery`, `chat-images`, `draft-recovery`, `compatible`, `live-runs`, `local-day`, `parallel`,
`attempt-check` and `turn-limit`. `startup`, `projects` and `code-offline` need no model at all. How to run them locally is in
[CONTRIBUTING.md](../../CONTRIBUTING.md#before-you-push).

```sh
npm run build:webview && (cd src-tauri && cargo build)
e2e/user-journeys/run.sh ci                       # first-run, compatible, image-endpoint, everyday, canvas-recovery, chat-images, draft-recovery, live-runs, local-day, routine-versions, open-run-output, projects, code-offline, parallel, attempt-check, turn-limit, app-mouse, one-app, app-storage, app-downloads, first-use, startup
e2e/user-journeys/run.sh draft-recovery           # fresh local profile, no key
e2e/user-journeys/run.sh startup                  # fresh launch and secondary pages, no provider
e2e/user-journeys/run.sh everyday                 # or one of them
e2e/user-journeys/run.sh turn-limit               # Linux: two launches on the same disposable profile
e2e/user-journeys/run.sh animation-card           # needs `cargo build --features media-extra`; not in CI
e2e/user-journeys/run.sh perf                     # no model; a measurement, not a check
CORTEX_TEST_PROVIDERS=my-providers.json DEEPSEEK_API_KEY=… e2e/user-journeys/run.sh all
```

**The everyday suite.** `suite.sh` runs sixteen cases a person relies on from one day to the next
(change `eval-suite-everyday`): what must still be so after closing Cortex, what it knows and where
it sends it, and what is done by keyboard, declined, edited or written. Each is judged by what was
saved or sent, never by what a reply says. Three parts run side by side, each with its own profile,
ports (`CORTEX_SUITE_PORT`, default 4691, six of them) and display (`CORTEX_SUITE_DISPLAY`, default
250, three). CI runs it after the journeys.

```sh
e2e/user-journeys/suite.sh                          # the debug build, out/suite
CORTEX_APP=path/to/release/binary e2e/user-journeys/suite.sh
```

A failed case says what was expected and what was found, and `out/suite/<part>/report/<case>/`
holds the state it read, a screenshot and `report.json`, in the headless run's format. The cases,
with what each reads, are in the change's design.

| Journey | Checks |
|---|---|
| `compatible` (test model) | Step two: change the server, check the key only at the new API prefix, choose a model, confirm replacement and send a chat. Restart with the same profile and keychain and verify the next chat uses the same server and model. |
| `chat-images` (test model) | A synthetic 3840 × 2160 PNG over 8 MiB goes through drop, file input and paste in Linux WebKitGTK. Enter during preparation sends nothing. Check the original size, the preview's dimensions, transparency and opposite corner, and compare its full data URL digest with the loopback model's request. The test substitutes the selected files, not the native file chooser or system clipboard. Native macOS and Windows codec checks remain manual. |
| `draft-recovery` (test model, in CI) | Linux WebKit drops a synthetic PNG and text file into a fresh llama.cpp mock profile. Rust rejects a 65-character conversation ID. The draft keeps both edits, both recipient receipts and the optimized image, with no saved prompt or model call. One retry delivers both edits, the file text and the exact image verified by SHA-256. Then `waiting_messages.py`, in two launches on one profile: what is written during a reply waits, unsent, after the reply fails or is stopped and after Cortex closes in the middle of it. It can be sent, edited or removed, a temporary chat writes none of it to disk, its first message included, what was typed but not sent is there again, and each chat says how its last reply ended. There too: with a step done, a service that goes away (`[mock:away N]`) is waited for, "Try now" asks at once, and after Cortex closes during the wait the chat offers Continue and asks nothing by itself. A reply that keeps breaking off (`[mock:cut N]`) is started again twice, and its card says so. In every frame drawn, the step a reply had done is on screen once and its words stay: when it fails (`[mock:refuse N S]`), goes on, is stopped or is followed by another message, and when the chat is left and returned to, or the window opened, in the middle. |
| `app-mouse` (test model, in CI) | A game from `[mock:game]` captures the mouse only after a real click (sent with `xdotool`), turns as the mouse moves, gives it back on Esc without stopping the reply or closing a view, and cannot take it again by itself; the expanded view and the app's own window behave the same, and leaving the chat releases it. Needs `xdotool`. |
| `one-app` (test model, in CI) | A chat runs one app at a time: it stays as it is while more replies arrive, a newer app takes over, an older card runs on "Run this version" and shows that version as it was, a reopened chat starts only the newest, and the side panel does not start a second copy. |
| `app-storage` (test model, in CI) | An app from `[mock:save]` that uses `localStorage` keeps its count in the card, the side panel and its own window, and after Cortex is closed and opened again; a second app does not see it; "Clear saved data" starts it from nothing. |
| `app-downloads` (test model, in CI) | An app from `[mock:export]` cannot open a save dialog by itself, not even right after a click in Cortex; a click on its export button does, and confirming writes the file; a link to a script is suggested as text. |
| `canvas-recovery` (test model, in CI) | On a private session bus with nothing to activate, `gnome-keyring` starts without a default collection. The first artifact save (`[mock:chart]`) stops the turn after one request and names the cause once. With the service stopped, Continue makes no request and gives the new cause. With an unlocked default keyring, one Continue saves one encrypted version, which opens after a restart. A model that sends the document as the title (`[mock:empty-chart]`) stops after three requests with one error card. Needs `gnome-keyring-daemon` and `dbus-daemon`; `CORTEX_E2E_SECRETS` does not replace them here. |
| `animation-card` (test model, not in CI) | Needs a build with `media-extra`; any other build is skipped with a line that says so. The test model calls `make_animation` (`[mock:animation]`) in a chat that asks before every change. The card asks about the animation's code and shows the page, its first lines and then all of it, in light and dark. Decline leaves no source, video or renderer in the profile. With Private on and no renderer here, the call is refused with its reason and no card. Nothing is approved, so nothing is downloaded or drawn. The last step needs bubblewrap. |
| `image-endpoint` (test model, in CI) | Chat works on a compatible server without an image model. Image mode preserves the draft and opens Settings. HTTP 404 and 405 stop a two-image batch and block a reworded call in the same turn after one HTTP request. The corrected alias produces both previews and survives a restart. |
| `local-day` (test model) | Completes the [v1 walkthrough](../../docs/v1-percurso.md) with `first-run` and `everyday`. A fresh profile points llama.cpp at the mock. Private names the model that answers; all four basic settings sections open without advanced options and Appearance switches to dark and light. |
| `routine-versions` (test model) | Run an agent twice in one conversation, change its name and effort, restart the app with the same private profile and verify both exact report versions over IPC. Reject a link mixing the two runs. |
| `open-run-output` (test model) | Two routines and three runs, each leaving a report and four files (`[mock:files …]`), two with the same name; the fifth is edited afterwards. With Tab and Enter only: open More results of the older run on Today, open its fifth file at the version that run recorded, and go Back to the same button. A second visit keeps its own expanded run. Report, the row and the agent's page return to their own controls, and typing first keeps the focus in the message box. All of it again after a restart, where a deleted result says it is gone. Screenshots in light, dark, a 640 px window and Arabic. |
| `first-run` (test model) | The welcome opens by itself on a new profile; its first steps use no jargon and choose nothing for the person; "On this computer" says nothing leaves, "A service on the internet" says what is sent and to whom; connecting OpenAI (the test model) checks the key with the service before saving it; the profile step, then the last step with its switches off; the first chat is sent and the test model's reply shown |
| `everyday` (test model, service set up) | Privado on: the composer says no model here answers, a message is not sent (no request reaches the service) and stays in the chat; "Turn off Private" sends nothing and says the message has not left; "Send to OpenAI" sends that message. A task added on a new project's Tasks tab shows in Hoje, with the project among the active ones. A routine whose instructions the test model refuses (`[mock:fail]`) runs from "Run now" and says "Last run failed"; its chat says why. A chat that asks for a document (`[mock:document]`, which the test model answers with a `canvas` call) leaves it in Library → Artifacts, where it opens with its text. A chat that asks for a chart (`[mock:widget]`, answered with a `show` call) draws it as an answer widget, named and described for screen readers, and draws it again when the chat is opened again. A chat where the model runs code (`[mock:code]`, a `run_code` call) shows the output, the file and the picture it made; under bubblewrap, the run finds the system's programs and its own folder. A page the model writes in its message (`[mock:page]`) or leaves in the work folder (`[mock:page-file]`) becomes an app in the chat, which works. A slow answer (`[mock:think]`) opens "Thinking…" before any word arrives; the shared thought then grows in that same line, which stays open with its focus. When the service drops the connection twice (`[mock:drop 2]`), that line says it isn't answering, which attempt comes next and that Stop is there; it says the same after leaving the chat and after reloading the window, and goes back to normal with the answer. A service that refuses for asking too often (`[mock:busy 9]`) gets its own words; Stop ends the wait at once with no further request, and the last failure leaves only the error card. Screenshots: `retry-notice-light.png` and `retry-notice-dark.png` |
| `live-runs` (test model) | A routine runs from "Run now"; with the app open, `cortex-desktop -p` and `cortex-desktop chat` start in other processes on the same data folder (`[mock:slow]`, a reply streamed over about 45 seconds). Both appear in Activity → Working as "In the terminal", beside the routine; the `-p` opens read-only and its reply streams there; both answer in full (the app opening did not drop the `-p`'s conversation) and move to Ended; a new `-p` shows in Hoje's Working, in simple mode too |
| `checklist` (light and dark) | Send and stream; stop mid-answer; regenerate (or Answer now when stopped before any text); edit a prompt; the `/`, `@`, `#` and `:` menus; Shift+Tab modes; Alt+Enter queue; the Sources panel; the four basic settings sections; the navigation by pillars (Chat, Projects, Agents, and Code only once advanced options are on; Library (one page: Memories, File libraries and Instructions tabs) and Connections at the foot; ↓ between entries and Ctrl+Shift+4); Ctrl+K search; switching the interface language and back with no English left |
| `multitask` | An answer keeps streaming after you leave its chat, and shows its progress in the sidebar; coming back shows the text so far, still growing; an unsent draft survives switching away; two chats answer at once; a chat that finishes while you are elsewhere is marked unread; after the app is killed mid-answer, the chat shows what had streamed and Continue finishes it |
| `adapt` | Cortex adapts and grows with its user. What you tell it about yourself in one chat ("I'm vegetarian, I live in Porto") is saved as facts, listed under Library → Memories where you can edit or delete them, and used by a new chat that was never told (a meat-free dinner, a market in Porto). Then, with the three learning switches turned on under Library → Memories: a ready-made agent's repeated procedure (a weekly price check) is kept as a skill, off until reviewed, and the chat says so; the weekly review finds the fact said twice and proposes forgetting one, changing nothing until asked; the daily evals score the starter suite on your model |
| `code` | The Code pillar end to end (roadmap R3.12), in a throwaway repository with a bare remote on disk and a fake `gh` on PATH, so nothing but the model needs a network. Advanced options on so Code shows; three tasks created, each in its own worktree and branch, and listed in the sidebar and on the board; one short turn each in "Edits on its own", so the three wait for the user at once ("Needs you" in the sidebar and on the board); each command card approved, and gone once approved, with no call asked about twice; the changes stay in their own worktrees; a restore point made and gone back to; a task's changes reviewed and committed, its PR opened, merged and cleaned up (worktree, branch here and on the remote, restore points); another task archived, its branch kept |
| `parallel` (test model, in CI) | Two code tasks at once in a throwaway repository (change `parallel-work-clarity`): a new task opens its chat, and its branch keeps the letters of an accented title (`cortex/adicionar-funcao-de-iva`); one task streams a slow reply (`[mock:slow]`) while the other waits for an approval of a command (`[mock:command]`, in "Asks before editing"); the sidebar says "Working" and "Needs you", the backend's status says it waits for an approval, the Agents badge counts 1 and says what it counts, the board puts each in its column and Activity in its group; approving the card leaves nothing waiting. Then a chat in the repository's own folder (change `folder-chat-isolation`): a command changes that folder and nothing beside it, without a card; a commit on this computer waits for the person, and "Always allow" lets that chat's next one run |
| `attempt-check` (test model, in CI) | The app's own run of a code task's tests (change `attempt-check`), in a small Node.js project: the review offers `npm test` and runs nothing before "Use this check", pressed from the keyboard; while the tests run the chat says so, Stop is there and the task stays Working; a failure gets one correction (`[mock:fix …]`) and the pass says it; an edit puts the result out of date; a weakened test reads "Look first" and is named; a second failure needs the person, with the output at hand; Stop ends the tests and keeps the answer; the section in Arabic, dark and at 360 px. Where no command can be isolated, it checks that the review says so and ends. |
| `turn-limit` (test model, in CI) | A Code task stops on cost. After a restart Today, the board and Activity explain the stop. Activity shows one waiting row, with no second result under Completed. Continue starts one new attempt in the same conversation and leaves the worktree clean at its original revision. |
| `code-offline` (no model or keys) | The same without a model: the journey writes two tasks' changes into their worktrees itself, then checks the worktrees, sidebar, board, restore point, review, PR, merge, cleanup and archive. A final step uses temporary provider metadata and a stub executable to check consent, cancellation, revocation and keyboard focus without launching an agent. |
| `projects` (no model, no provider file) | The project page (roadmap R4.1), against a profile seeded with two projects and their chats: creating a project opens its page with the tabs Tasks, Notebook, Decisions, Files, Chats and Memories (Tasks selected; R4.9); Notebook and Decisions say they are empty and promise nothing; Decisions offers its field to record one (R4.4); ←/→ move the focus along the tabs, wrapping, Home and End too, Enter opens one, with a focus ring; Back and Forward walk the tabs; the instructions are edited on the page, kept while switching tabs, saved (read back from the store) and Escape cancels; a fact added on the Memories tab is scoped to the project and not shown on another; the Chats tab lists only the project's two chats, newest first, one opens and Back returns; New chat starts a chat in the project; no sideways scroll in a 640 px window. The Library's project scope (R4.8): "View in Library" opens the Library scoped to the project with its counts; Memories lists only the project's fact and Pages says it is not kept per project; Everything lists every fact; the scope chosen is remembered after a reload |
| `perf` (no model, no provider file) | The streaming-render measurement of [docs/performance.md](../../docs/performance.md): with the perf flag on, `cortexPerf.replay()` streams a synthetic 20,000-character answer three times in the light theme; the median report (frame time, sidebar and main renders, Markdown conversions) goes to `out/perf.json`, and no chat is left behind. Run it with `e2e/user-journeys/run.sh perf` |

For `turn-limit`, the loopback model reports 100,000 input tokens for a `[mock:cost]` planning
call. The task stops at $1.50 of synthetic spend on a $1 cap. Before closing the first app,
the journey disables the cap and changes the step limit from 20 to 30. The second app must
show the saved amounts and a fresh 30-step preview. The journey checks the task and app run
IDs before and after the click, so extra model requests within a turn count as one attempt.
No provider file or real key is needed. Screenshots in `$OUT` (default `out/`) are named
`turn-limit-{before,today,board,activity,reopened,continued}.png`. To compare two binaries,
run the same command with different `CORTEX_APP` and `OUT` paths. A pre-fix build should
save the duplicate in `turn-limit-activity.png` and fail the row check.

`my-providers.json` is a `chat/providers.json` with the provider enabled and `defaultModel` set,
for example `{"providers":{"deepseek":{"enabled":true}},"defaultModel":"deepseek/deepseek-flash"}`;
the key is read from the provider's environment variable. Through an OpenAI-compatible gateway,
with `OPENAI_BASE_URL` and `OPENAI_API_KEY` in the environment:
`{"providers":{"openai":{"enabled":true,"customModels":["claude-haiku-5-5"]}},"defaultModel":"openai/claude-haiku-5-5"}`.
Use a small, cheap model; those journeys keep their turns short. Each journey starts from an empty
profile in a temporary folder, removed at the end. Results (`pass`/`FAIL` per step), a screenshot
after each step, the app's log (`logs/<journey>/`) and the test model's log go to `out/`.

The app runs on the virtual display (X11, even inside a Wayland session) in English, on a session
bus of the run's own, with a Secret Service on it: `gnome-keyring-daemon` in a throwaway folder, or
the command in `CORTEX_E2E_SECRETS`. Keys and the artifact store's key go there, never to your
keychain. `CORTEX_DRIVER_PORT` (default 4444) picks tauri-driver's port and `CORTEX_E2E_DISPLAY`
(default 99) the first display number tried, so two runs can share a computer.
Most journeys close the first-run welcome with "Skip setup" (`common.py`); `first-run` goes
through it. In the `code` journeys the repository starts approved for Code, as if the user had
answered the folder picker's question, which cannot be driven on a bare X server.

Each journey waits for the state it needs (`until` in `common.py`), not for fixed times. What a
real model writes varies, so a step of `checklist` or `multitask` that depends on its timing
(stopping mid-answer, the kill during streaming) can need a second run; the test model's replies
do not vary.
