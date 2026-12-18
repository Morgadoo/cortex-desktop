## Why

Roadmap phase **R3** (Código), package R3.19 `dogfood-fixes-1`, from the first dogfooding trial of Cortex on Cortex (18/12, `.git/claude-tools/dogfood-1.md`) and the harness study that followed it (`.git/claude-tools/harness-lessons.md`: OpenHands, OpenCode, Oppi, SWE-agent).

The trial ran one small real task twice. With a local model (Mistral Small) the code agent failed about twenty file edits, nine of them the same failing call in a row with nothing to stop it, and a failed edit was still labelled "File edited". With Claude Opus it asked about 55 approvals, 45 of them for commands that only read (`grep`, `ls`, `git diff`), and two turns ended at the 24-step cap with nothing written. The task's worktree had no `node_modules` or `target`, and its sandbox has no network, so the project's checks could not run. The task silently answered with a model chosen in another chat, and its header showed neither model nor cost. The harness study found the same faults in the agents that score best and how they fix them.

## What Changes

- **Edits a weaker model can get right.** An edit whose text matches more than once is refused, naming the line of each match; one that matches nowhere shows the closest lines (OpenCode's hint, MIT); one that succeeds returns the changed lines, numbered. A failed edit reads "Edit failed", never "File edited".
- **File tools for weaker models.** Reads take a line number and a window and return numbered lines; search looks in file contents by default (names on request) and skips dependency and build folders; a long command output keeps more of its end, where the error is.
- **A turn stuck on one failing call stops.** The third identical failing call adds a note telling the model to change approach; the fifth ends the turn with a clear message to the user (OpenHands' stuck detector).
- **Room and a budget for code tasks.** A code task's turn has up to 200 steps (a chat keeps 24), and stops at a cost ($2) or time (30 minutes) cap, with the last step asked to summarise. The three limits are an advanced setting.
- **Commands that only read never ask.** A strict parser recognises commands that only read (`grep`, `rg`, `ls`, `cat`, `head`, `sed -n`, `find` without `-exec`, `git status/log/diff/show`…) and refuses anything with substitution, redirection to a file, `;`, background `&`, or a pipe into a writer. In a task's sandbox they never ask; on this computer they also must stay inside the chat's folder. The Shell's card in Ligações and "Allow shell commands" in Settings become one switch.
- **Code tasks work on their own ("Automático").** The owner's rule: an autonomous agent that makes the person approve everything makes no sense. The existing "Does it all" mode, already the default, is renamed "Automatic" and, in a code task, uses the sandbox as its boundary: edits, commands and background commands in the sandbox, reads and searches run without a card and without Auto's extra model check. A card appears only for a command on this computer or with the network, a `git push` or pull request, what is hard to undo, and what sends something out; the turn stops at its cost cap. Where no sandbox runs (macOS, Windows), Automatic asks before a task's commands and edits and the card says why. "Asks before editing" moves under advanced options.
- **A task's worktree can build.** When a task's worktree is made, the main checkout's ignored `node_modules`, `target` and `.venv` are cloned into it (a reflink: instant, no extra disk) where the file system can; otherwise the repository's `cortex.json` setup, which the approval dialog now says runs outside the sandbox with the network, is the way.
- **A task keeps its model.** Opening a task's chat brings back the model it ran with; the task's header shows the model, tokens and cost.
- **A short prompt for code tasks** (about 250 tokens): finish what was asked, search then read by line, copy exact text for edits and never repeat a failed call, run the checks yourself, end with an honest summary.
- **Cacheable requests.** Tools loaded by `find_tools` go after the ones always sent; Anthropic's own API is asked to cache the prompt prefix; usage counts cached tokens.

## Capabilities

### Modified Capabilities

- `code/tasks`: a task keeps its model and shows its usage; its turn has its own step, cost and time limits.
- `permissions/approval-risk`: Automatic in a code task asks only at the sandbox's edge.
- `code/environment`: a new worktree gets the checkout's build folders as clones.
- `permissions/approval-risk`: commands that only read do not ask.
- `chat/stop-reply`: a turn stuck on the same failing call stops on its own.

## Impact

- Rust: `cortex-kernel` (new `stuck.rs`, `read_only.rs`; `agent_loop.rs` `halted`/`over_budget`; `context.rs` command tails and `cached_tokens`; `approval.rs`), `tools/connectors/filesystem/` (`text_edits.rs` new; `operations.rs`, descriptions, schema), `tools/connectors/bash.rs` (output cut), `tools/commands.rs` and `settings/commands.rs` (one Shell switch), `chat/turn/engine/` (`limits.rs` new; `steps.rs`, `turn_parts.rs`, `prompt.rs`), `chat/turn/tools/task_commands.rs`, `chat/turn/engine/runner/background.rs`, `chat/toolkit/code/` (`environment/seed.rs` new; `task_runs.rs` turn limits; `code.rs` work rules), `settings/schema.rs`.
- Window: `chat/transcript.ts` (failed labels), `chat/composer/answering.ts` and `composer.ts` (task model), `chat/task-meter.ts` (new), `chat/code-header.ts`, `chat/task-environment.ts`, `settings/task-limits.ts` (new); translations in pt, es, fr, de, ar.
- No new dependency, Tauri command, network destination or process-wide static.

## Out of scope

- Tool-call repair for models that emit malformed calls, and a model-specific tool set (OpenCode gives some models `apply_patch`): next, after measuring this change.
- An "Undo last edit" tool and lint-on-edit (SWE-agent): considered; the checkpoints of R3.6 already undo.
- A copy of the checkout's build folders where the file system cannot clone (ext4, NTFS): a Rust `target` can be tens of gigabytes; `cortex.json` setup covers it.
- Caching markers for Anthropic models behind other providers (OpenRouter, Bedrock): their caching differs; the gateway used here caches by itself.
- Read-only commands outside code tasks in "Ask" mode on this computer when they name paths outside the chat's folder: they still ask.
