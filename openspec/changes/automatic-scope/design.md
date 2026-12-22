## Context

Paths are relative to `src-tauri/`, at `799ba447f`. "Auto" is `ApprovalMode::Auto`; a routine with "Allow changes" is `Autonomous`, without it `Unattended`.

### Where approvals are decided today

| Decision point | Where |
|---|---|
| Mode rule for connectors | `crates/cortex-kernel/src/approval.rs:303` `needs_approval_in` |
| Mode rule for built-in changes | `approval.rs:461` `change_gate`, used by `src/chat/turn/engine/runner.rs:281` |
| Code folder policy | `approval/code_auto.rs:139`, bound in `src/chat/turn/tools/code_auto.rs:12` |
| Task sandbox edge | `src/chat/turn/tools/task_commands.rs:133,158` |
| Model check before the gate | `runner.rs:492,588,616,717` |
| Native code | `src/chat/toolkit/sandbox.rs:205,218` |
| Background commands | `src/chat/turn/engine/runner/background.rs:37,63` |
| Tools with a rule of their own | `src/chat/turn/engine/handlers/making.rs:32`, `handlers.rs:329,383`, `written_tools.rs:27,122,289`, `handlers/review.rs:130` |
| Agent "ask first" | `src/chat/automation/agents.rs:242`, `runner.rs:400` |
| Tool policy and untrusted content | `crates/cortex-tools/src/registry/dispatch.rs:221` |
| External agent permission | `src/chat/turn/external_turn.rs:276` |

They meet in `src/chat/turn/tools.rs:355` `execute_with`, but built-in handlers never reach it.

### Where they differ

| # | Same situation | Chat, Auto | Code, Auto | Routine | Worker | Command line |
|---|---|---|---|---|---|---|
| 1 | Command with no isolation | `run_code` asks every time (`sandbox.rs:240`); a Shell command runs if the model check allows it | runs (`tools/code_auto.rs:12`), in a task too: `code_auto` answers first, so `task_commands.rs:133` is not reached | `run_code` refused, or a card if it pauses (`sandbox.rs:225,236`); a Shell command **runs** with "Allow changes" | as parent | `-p --code`: as Code, and the host answers no (`headless_host.rs:112`) |
| 2 | Ambiguous command, risk check has no answer | model check; unclear asks (`approval.rs:219`) | **runs**: "No explicit risk detected" (`tools/code_auto.rs:155`) | not consulted (`approval_risk.rs:47`) | as parent | as Code |
| 3 | `send_email` | asks, but only because the Decisor's word list knows the name (`decisor/risk.rs`) | always asks (`approval/code_auto.rs`, `RULES`) | **sent** with "Allow changes" unless the setting is on (`tools.rs:52,396`) | as parent | not offered |
| 4 | `browser_act` | **runs** (`handlers/making.rs:45`) | **runs** | **runs** with "Allow changes" | as parent | not offered |
| 5 | Tool from a hand-added MCP server that calls itself read-only | runs (`approval.rs:309`) | runs | runs with "Allow changes" | runs | not offered |
| 5b | Tool that changes a service, with a name outside the word lists (`create_issue`) | **runs** if the model check allows it | in a task **runs** with no model check (`runner.rs:478`), unless a local model objects | **runs** with "Allow changes" | as parent | not offered |
| 6 | `delete_todo`, "no way back" by its own comment | runs (`builtins.rs:33`, `approval.rs:461`) | runs | runs with "Allow changes" | runs | not offered |
| 7 | `rm -rf build` | asks (`approval.rs:59`) | runs | refused | as parent | as Code |
| 8 | "Always allow" already given in the chat | used | used | used | **ignored** for connectors: the lookup uses the worker's own chat (`runner.rs:512`), only background uses the owner's (`background.rs:238`) | none |
| 9 | Agent "ask first" answered yes | the call then runs as Auto (`runner.rs:451`); a boundary reason brings a second card | the boundary reason is never shown (`tools.rs:447`) | as Chat | as parent | n/a |
| 10 | Screen action in the agent's machine | asks only from the model's `intent` or `irreversible` (`approval.rs:252`) | same | same, refused | same | n/a |
| 11 | Untrusted content was read | card | card | the refusal for runs is never reached: nothing outside tests sets `CallContext::run` | card | card |

Other surfaces: `cortex` in the terminal is always Ask with a host that denies (`src/chat/cli/terminal_chat.rs:475,419`); `-p` is Unattended (`headless.rs:392`); `--unattended-container` says yes to everything (`headless_host.rs:112`); Telegram, Slack and Discord map "Allow changes" to Autonomous (`integrations/telegram.rs:290`); evaluations are Unattended (`automation/evals.rs:316`); mini apps are always Ask (`tools.rs:342`). In the window, Chat stores its mode in `cortex.chatApproval` and Code in `cortex.mode` (`webview/pages/app/core/state.ts:98,454`); both already default to Auto.

Two facts make revocation late. The session's folders and the agent are read once per turn (`engine/turn_parts.rs:59`), and a routine's "Allow changes" becomes the turn's mode at the start (`engine/scheduled.rs:298`). Only `grants::allowed` reads its file each time (`storage/grants.rs:53`).

### What already holds

R5.10b refuses indirect outputs after a confidential read before hooks, approval and dispatch. R6.11b requires a sealed receipt before remote media and vector operations. Both are refusals that stand before this decision; no verdict here can lift them.

## Goals / Non-Goals

**Goals:** one answer per situation; no card for reversible work inside the scope; no external effect without a confirmation; safe answers for missing facts; revocation at the next call.

**Non-Goals:** judging whether an action is wise; containing a program the person allowed on this computer; new sandboxes; a new policy file or editor.

## Decisions

### D1. One pure function

`cortex-kernel/src/approval/decide.rs` (kernel: no I/O, no model):

```rust
pub fn decide(facts: &Facts) -> Verdict;

pub struct Facts {
    pub mode: Mode,          // Ask, AcceptEdits, Plan, Auto
    pub presence: Presence,  // Watching, Pausing (a routine that may wait), Nobody
    pub effect: Effect,
    pub place: Place,
    pub held: Held,          // what the person has allowed, read now
    pub raised: Option<Reason>,
}
pub enum Verdict { Run, Ask { reason: Reason, keep: Keep }, Refuse(Reason) }
```

`ApprovalMode` stays as the stored and IPC value. `Autonomous` becomes Auto with nobody there and `Unattended` becomes Ask with nobody there, so routines stop being a separate policy. `Facts` has no field for the model's description, intent or request text: a caller cannot pass one by mistake.

### D2. The app establishes the facts

`src/chat/turn/tools/facts.rs` (layer 2, `turn`) builds `Facts` from the tool, its parsed arguments, the resolved session scope and the live sandbox state.

| Effect | Comes from |
|---|---|
| `Read` | tools the app wrote and marks as reading; the strict command reader (`read_only.rs`); GET requests; a vetted server's read-only tool |
| `Change` | an edit through the file tool; a built-in whose result the person can undo in the app |
| `Code` | any other command or program: its text never proves what it does |
| `Delete` | a delete by name, `rm` and its relatives, `delete_todo` |
| `Outside(Send, Publish, Pay)` | existing word and command tables |
| `Act(site)` | `browser_act`; input on a machine that can reach the network; web requests that are not GET |
| `Protected` | administrator and system commands, credentials, the app's own data, a path outside the folders, `file://` in the browser |
| `Authority` | tools that give the assistant more power (`promote_tool`, `request_capability`, `save_skill`); they keep their own fuller card |
| `Unknown` | everything else |

- The table is exhaustive over the built-in names and has no "reads" fallback. A test walks `builtins::NAMES` and the handler table and fails on an unclassified tool.
- A hand-added server's "read-only" hint is text from a stranger: `Unknown`.
- When several effects apply, the strictest wins.
- `Place` is `Isolated` (no network), `IsolatedOnline`, `Machine { online }` or `Host`. It is what the connector will actually use, and `isolated_only` pins it, so a sandbox lost between decision and execution fails instead of falling back to the host.

### D3. The rules, in order

First match wins. "Asks" becomes a refusal when nobody can answer (D6).

1. Plan: `Read` runs, everything else is refused.
2. `Protected`, `Authority`, `Outside`: ask every time; nothing can be kept.
3. `Read`: runs.
4. `Unknown`: ask; may be kept for that exact tool in that chat.
5. `Act(site)`: ask; may be kept for that site in that chat. Several sites in one call are all named. On a machine without network it is `Change` in isolation.
6. `Delete`: runs only in a task's isolated worktree, for named paths inside it, when this turn's restore point was saved. Otherwise asks every time.
7. `Code` and `Change` in `Isolated`, or on a machine without network: in scope.
8. `Code` in `IsolatedOnline`: in scope only if the person opened that network (the agent's network switch or the Code setting); otherwise ask.
9. `Code` and `Change` on `Host`: in scope only with "work here without isolation" for this chat; otherwise ask, saying why. It can be kept only for a folder where the person allowed commands: an approved Code folder, or a folder open to every chat with the Shell switched on. Without such a folder, code asks every time, as today, and so does a task's background command on this computer (`permissions/session-scope`). A `Change` with an undo in the app needs no folder and is in scope.
10. In scope: Auto runs. Accept edits runs `Change` and asks for the rest. Ask asks, and one yes still covers a task's sandboxed commands. Input on a machine without network runs in all three, as today.
11. `raised` turns Run into Ask, never the reverse.

**Reversible** means that the app itself can put things back: the task's restore point, or an undo in the app. A model's assurance does not count. A restore point leaves out files Git ignores. Deleting those in a task's worktree is accepted because the worktree is a separate copy and the person's checkout is untouched.

In a Code folder that is not a task there is no restore point and no isolation, so rule 9 covers edits as well as commands with one card. New tasks use worktrees and see none of this where a sandbox exists.

### D4. Opinions can only raise

`raised` collects, and shows on one card: the agent's "ask first" list, "Ask more often", the Decisor, the untrusted-content gate, hidden text, a reviewer model the person configured, and a machine action whose stated intent sends or pays, or which states none. The kernel's `with_decisor` property test extends to all of them.

The default model check before each Auto change goes away. The deterministic rules replace it, and a second model call per step costs time and can be talked round by the text it reads. A configured reviewer is still consulted. No answer from the Decisor leaves the rules' verdict, which no longer depends on it: the unclear command it used to wave through is `Code` and needs isolation or the grant.

### D5. Scope is granted by the person and read again each time

No new store. Scope is what already records the person's choices, plus three kinds of key in `chat/grants.json`:

| Held | Given by | Taken back in |
|---|---|---|
| folder | Code folder approval, folder picker | Settings, the chat |
| network for code | agent page, Code settings (advanced) | same place |
| `without_isolation` | the card, or the advanced setting for every approved folder | Settings → Privacy, Code settings |
| `site:<host>`, `machine:<agent>` | the card | Settings → Privacy |
| `<tool>`, `task_commands` | the card ("Always allow"), as today | Settings → Privacy |

- Keys hold a host, an agent id or a tool name, never arguments. They are listed under plain names. No tool can write a grant.
- Grants are looked up by the owner chat (`store::owner_chat`), so workers share the task's and leave none behind. A worker's folders and network never exceed the parent's.
- A `scope::current` helper replaces the turn-long copy for decisions and dispatch: it re-reads the approved folders, the agent and the grants. The turn-long copy may only narrow it.
- The verdict is computed again after a card is answered and right before dispatch, for the exact arguments shown. If the folder went away meanwhile, the call is refused.
- `Always` answered on a card whose verdict was `Keep::Never` counts as once, also from a messenger or the Activity page.
- A failure to read a grant or a setting counts as "not granted".
- Revoking `without_isolation` stops the background commands that chat started under it. A foreground command already running ends by itself within its two-minute limit; the card's text does not promise otherwise.
- "Always allow" in a tool's account settings keeps answering only the untrusted-content gate. It does not grant an external effect.

### D6. Nobody there

`Watching` shows a card; no answer in time refuses. `Pausing` shows the routine's card for missing isolation, an unknown tool, a website and an "ask first" tool. It refuses `Outside`, `Protected`, `Authority` and `Delete`, as `agents/schedule-runs` requires. `Nobody` refuses with the reason, and the model is told that nobody could approve, not that the person declined.

For the split in the proposal, `Held.act_outside` is one fact for unattended turns. In this change it is "Allow changes is on and Always ask before sending is off", and covers `Send` and `Act`. R13.8a2 replaces that line with a permission of its own. It never covers `Publish`, `Pay`, `Delete`, `Protected` or `Unknown`. "Allow changes" promises to "write files or run commands without asking", so it also counts as `without_isolation` in the folders where the person allowed commands. It is read from the routine before each call, so switching it off stops a run at its next change.

`--unattended-container` stays a named exception: the operator asked for it on the command line and the run checks that it is inside a container. It is a value the CLI passes in memory. No request from the window, setting or stored file can set it.

### D7. Every caller goes through it

`execute_with`, `run_code`, `start_background`, `confirm_change`, `browser_act`, video evidence, the note and task built-ins and the frame calls ask `tools::admit(...)`, which gathers facts, decides, asks and records. `needs_approval*`, `change_gate`, `code_gate`, `start_gate`, `automatic_reason`, `mode_approves` and the `code_auto` verdict are deleted as their callers move. `code_auto`'s command and path reader stays, as a classifier. `steps.rs:673` uses the same verdict to know if a call will wait. `remote_approval::irreversible` is derived from `Keep::Never`, so the messenger and the Activity page follow the same rule.

The registry's gate stays behind the decision as an independent check. `browser_view` and `browser_act` start to count as web content there; today what they show is not recorded.

External agents (`external_turn.rs:276`) use the same reason table for the requests they send, and always ask. The title they send is a claim, so it can make a card once-only and nothing else.

### D8. What the person sees

Nothing new in the simple view. The missing-isolation card says, in the interface language: "Cortex cannot isolate its work here. If you allow it, it can change files and run commands on this computer in this chat." It offers "Allow in this chat" and "Decline". Advanced, in Code settings: "When work cannot be isolated": "Ask once per chat" (default) or "Never ask in approved folders". R13.8b writes the general explanation of the scope.

## Approval and sandbox

This change adds no command, file access or destination, and makes no sandbox weaker. It gives up three existing cards: the repeated missing-isolation cards after the first in a chat with an approved folder, deletes inside an isolated task that has a restore point (which already run today), and the model check described in D4.

## Alternatives

- **Keep the gates and test that they agree.** Cheaper now, but each new tool needs the rule in several places, which is how the table above came about.
- **Let a model judge each call.** Flexible, but slow, costly on small local models, and it reads text an attacker can write. Kept only as a way to add a card.
- **A rules file such as "allow bash(npm *)".** Familiar to developers and precise, but it is another thing to learn, and a command's text does not show its effect. Could come later as an advanced source of `Held`.
- **Sandbox everything and drop the rules.** The best end state for local work. It does not cover mail, websites or services, and ordinary Code folders have no sandbox yet.
- **Follow 20 December literally: no card without isolation.** Fewest interruptions, but a script can then send or delete anything with nobody having agreed, which the row's acceptance forbids. Kept as the advanced option.
- **Ask per command without isolation.** Strictest, but people stop reading after a few. One clear question is worth more.

## Risks / Trade-offs

- A program allowed without isolation, or on an open network, can do anything the person can. The rules read only the visible command. → The card says so, the grant lasts for one chat, and known outward commands still ask.
- After a site is allowed, a misleading click can submit a form there. HTTPS hides it from the proxy and the page can lie. → The grant is per site or machine, and stated sends and payments still ask. This is a limit, not a guarantee, and `docs/network.md` must say so.
- A click can lead to another site. → `browser_act` checks the page's host before each step and stops when it is not allowed. A redirect caused by the last step still reaches the new site.
- The word tables miss tools with unusual or non-English names. → A tool nobody vetted is `Unknown` and asks anyway.
- More cards for people with hand-added servers or a Code folder without a worktree. → One per tool or chat. The journey counts them.
- Reading scope per call costs file reads. → Small files, read once per call. Measure the twenty-step test and compare with master.
- A large move in security code. → First add the function and a table of today's verdicts, then move one caller per commit and keep every existing refusal test. A test that asserts a behaviour listed here as changing is updated in the commit that changes it, with the requirement named; none is removed.

## Overlap with open work

- **PR #290 (`agent-provider-profile`)** rewrites `external_turn.rs` around `permit`, `base/approval.rs` waiting and cancellation, and `scheduled_runs.rs`. Merge it first. This change then edits only the body of `permit` and leaves the waiting code alone. Its provider grants live in memory and concern keys, so they are not part of `Held`.
- **`canvas-recovery`** changes `engine/{steps,limits,turn_parts}.rs` and `handlers/team.rs`. Here only `waits_on_user` in `steps.rs` and the scope helper in `turn_parts.rs` move; writing to the canvas stays a reversible `Change`. Whoever lands second merges by meaning.
- **R5.10b and R6.11b** keep their refusals before this decision. Tests cover both orders.
