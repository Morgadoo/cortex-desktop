## Context

The code agent's loop is the kernel's (`cortex_kernel::agent_loop`), driven by `TurnSteps` (`chat/turn/engine/steps.rs`); file tools are the Filesystem connector's (`tools/connectors/filesystem/`); commands go through the approval gate (`chat/turn/tools.rs`, kernel `approval.rs`) and, in a code task, the task's bubblewrap sandbox (R3.18). The first dogfooding trial and the harness study (see the proposal) give the failures and the fixes; each decision below names the failure it answers.

## Goals / Non-Goals

**Goals:** a small local model can finish a small real task; a strong model does not ask the user for every `grep`; every turn ends with a reason the user can read.

**Non-Goals:** see the proposal's out of scope.

## Decisions

**D1. Edits fail loudly and helpfully** (trial: ~20 failed edits, 9 identical). `text_edits.rs` finds every match: more than one without `replace_all` is refused with the line of each; none returns a hint (the line the old text's lines vote for, or the closest line by `similar`'s ratio ≥ 0.6, or "the new text is already at line N"), ported from OpenCode's `missHint` (MIT, credited in the file). A success returns a numbered snippet of the changed lines, so the model does not read the file again. The transcript names a run whose steps all failed "Edit failed".

**D2. Line-based reads and content search.** `fs_read` takes `start_line`/`end_line`/`limit` (aliases accepted: `offset`, `line`, `max_lines`), returns `cat -n`-style numbered lines and `next_line`, at most 2000 lines; a whole file up to that size is returned as it is. `fs_search` searches contents by default; a search that finds nothing says the other mode exists. Dependency and build folders (`node_modules`, `.git`, `.venv`, folders with `CACHEDIR.TAG`) are skipped. Byte-range reads are gone: no model used them well.

**D3. Command output keeps its end.** Errors come last; the cut keeps a third of the budget from the start and two thirds from the end, at line breaks, and says how many bytes were cut. Carriage-return progress lines collapse first.

**D4. The stuck guard** (`cortex-kernel/stuck.rs`, after OpenHands' stuck detector). Each tool call's outcome is keyed by tool, arguments (keys sorted) and error; a success resets it. At the third identical failure the result carries a note ("change approach: read the lines again…"); at the fifth the turn stops after that step and the assistant says, in the user's language, that it stopped and why. The loop learns `halted()` from `Steps`, a default that keeps other callers as they were.

**D5. Turn limits.** `limits::for_turn` gives a chat 24 steps as before and a code task its `TaskSettings::turn_limits` (200 steps, $2, 30 minutes; ranges checked). The cost and time are measured from the turn's start; once spent, the next step is the last, without tools, and the system note asks for a summary of what is done and left. Advanced setting "Limits of a code task's turn" (the owner's rule: a doubtful default plus a setting).

**D6. Read-only commands** (trial: 45 of 55 approvals). `cortex-kernel/read_only.rs` tokenises the command itself, with quotes and escapes, and refuses on sight: `$`, backquotes, `;`, newlines, `( ) { }`, `<`, `#`, `&` alone, `|&`, and `>` except to `/dev/null` or `2>&1`. Each segment of `|`, `&&`, `||` must be a known reader: plain ones (`ls`, `cat`, `head`, `wc`, `grep`…) and ones with rules (`tail` without `-f`, `sort` without `-o`, `sed` only `-n` with line ranges and `p`, `find` without `-exec`/`-delete`/`-fprint`, `rg` without `--pre`, `git` with no global options and only reading subcommands, `git branch` only listing). Programs named by path and assignments are refused. In a task's sandbox such a command is granted; on this computer it also must name no path outside the chat's folder (no `..`, `~`, or absolute path), and Plan mode lets it run. Approval tests cover adversarial cases (`grep x | sh`, `cat a > b`, `find -exec`, `git -c core.pager=… log`, `$(…)`, `sed -i`, `ls; rm`).

**D7. One Shell switch** (trial: Ligações said "Needs setup" while Settings said on). The Ligações card and the account's `bash_enabled` now move together from either side.

**D8. Seeded worktrees** (trial: no `node_modules`, checks could not run). `environment/seed.rs` clones the main checkout's git-ignored `node_modules`, `target` and `.venv`, at the top and one level down, into a new or restored worktree that lacks them: `cp -a --reflink=always` on Linux, `cp -c -R` (clonefile) on macOS; on Windows, and wherever cloning fails, nothing is copied and a partial copy is removed. Tracked folders are never touched. The `cortex.json` setup stays the general answer; its dialog now says it runs outside the sandbox, with the network.

**D9. The task keeps its model** (trial: Opus task answered by nano). Opening a task's chat sets the composer's model to the one the task last ran with, when still offered; picking a model in the task's chat is how it changes. The header shows the model, tokens and cost (both modes), and the share of input read from the provider's cache.

**D10. A short code prompt.** About 250 tokens of rules after the session's folder and git state, each answering a trial failure; the rule about running checks only when `run` is on offer. A test keeps it under 300 tokens.

**D11. Cacheable requests.** Loaded deferred tools go after the always-sent ones, in the order found, so the tool prefix is stable. Requests to `anthropic/…` carry `CacheRetention::Short` (rig sends a top-level `cache_control`); other vendors are untouched, so none refuses an unknown option. `UsageTotals::cached_tokens` adds rig's `cached_input_tokens`.

**D12. Automatic: the sandbox is the boundary** (owner, 18/12: trial 1 had about 45 cards). Not a fifth mode: "Does it all" (`ApprovalMode::Auto`, already the default) is renamed "Automatic" ("Automático", the catalog's word) and, in a code task, stops calling Auto's model check (`runner.rs`); `task_commands::automatic_reason` decides instead. In the sandbox everything runs: edits (the Filesystem connector cannot leave the task's scope, and they answer the untrusted-content gate, which in trial 2 asked before each of 24 edits), `run` and background commands without the Decisor's opinion (in trial 2 it raised two cards for a script writing in the worktree), reads. A card appears for: a command that would run on this computer (no sandbox, or the network on: `OUTSIDE_SANDBOX`), a command that publishes the work (`git push`, `gh pr`, `glab mr`: `PUBLISHES_WORK`), what the kernel finds hard to undo (`RISKY`), what sends or pays (the Decisor), and the app's own data. The cost cap ends the turn with a summary (D5); continuing is the person's next message. Writing outside the worktree is refused by the scope, not asked. Opening, merging a pull request and deleting the worktree are the person's own buttons, never model tools. Without any sandbox backend, Automatic asks before a task's edits too (`NO_SANDBOX`), and each card says why. "Asks before editing" leaves the mode menu unless advanced options are on (or it is the mode in use).
*Why not "Faz tudo" unchanged:* its Auto check is a model call per change that can raise a card and costs a request; in a task the sandbox already holds what it would weigh.

## Approval and sandbox

D12 makes Automatic in a code task ask only at the sandbox's edge (above). D6: a command the parser proves read-only runs without a card in a task's sandbox (where it can write nowhere but the worktree anyway, and has no network) and, on this computer, only when it also stays in the chat's folder. Everything the parser cannot prove asks as before. D8 copies only the user's own ignored folders, from their own checkout, before the model runs. The `cortex.json` setup still needs the user's approval of the exact commands.

## Platforms

Linux, macOS and Windows get D1–D7 and D9–D11 alike. D8 clones on Linux (Btrfs, XFS) and macOS (APFS); on Windows and other file systems nothing is copied and the setup is the way. D6's sandbox grant applies where bubblewrap runs (Linux); elsewhere a task's commands ask as before, read-only ones included only when they stay in the folder.

## Layers

New kernel modules `stuck.rs` and `read_only.rs` (kernel layer: pure, no I/O). `text_edits.rs` in the tools layer. `limits.rs` in the chat layer (engine). `environment/seed.rs` in the chat layer (code toolkit), using only `std::process`. `check-layers.py` is unchanged.
