## Context

Paths are relative to `src-tauri/`. Functions are named instead of lines, which move. "Auto" is `ApprovalMode::Auto`; a routine with "Allow changes" is `Autonomous`, without it `Unattended`.

### Where approvals are decided today

| Decision point | Where |
|---|---|
| Mode rule for connectors | `crates/cortex-kernel/src/approval.rs` `needs_approval_in` |
| Mode rule for built-in changes | `approval.rs` `change_gate`, used by `src/chat/turn/engine/runner.rs` `confirm_change` |
| Code folder policy | `approval/code_auto.rs` `classify`, bound in `src/chat/turn/tools/code_auto.rs` `enabled`, `decision` |
| Task sandbox edge | `src/chat/turn/tools/task_commands.rs` `automatic_asks`, `automatic_reason` |
| Model check before the gate | `runner.rs` `auto_check`, `review_code` |
| Native code | `src/chat/toolkit/sandbox.rs` `code_gate`, `check_auto` |
| Background commands | `src/chat/turn/engine/runner/background.rs` `start_gate`, `background_risk` |
| Tools with a rule of their own | `src/chat/turn/engine/handlers/making.rs` `on_browser_act`, `handlers.rs` `on_builtin`, `on_video`, `written_tools.rs`, `review.rs` |
| Agent "ask first" | `src/chat/automation/agents.rs` `mode_for`, `runner.rs` `run_inner` |
| Tool policy and untrusted content | `crates/cortex-tools/src/registry/dispatch.rs` `admit` |
| External agent permission | `src/chat/turn/external_turn.rs` `permit` |

They meet in `src/chat/turn/tools.rs` `execute_with`, but built-in handlers never reach it.

### One situation, several rules

Each row names the rules that answer today and the one answer after this change. `turn/engine/policy_tests.rs` keeps the answer of each kind of call by surface.

| # | Situation | Answered today by | After |
|---|---|---|---|
| 1 | Command where nothing isolates it | `code_gate` for `run_code`; the mode for the Shell in a chat; `code_auto` in a Code folder; `start_gate` in the background | asks once per chat where the person allowed commands, every time elsewhere |
| 2 | Command whose effect is unclear | the model check in a chat; the Decisor in a Code folder | the rules alone: isolated, or allowed for the chat |
| 3 | Sending a message | the Decisor's word list in a chat; `code_auto` in Code; the "always ask" setting | asks every time when someone is watching |
| 4 | Acting on a website (`browser_act`) | the approval mode | asks per site and chat, and once more after the chat read from somewhere else |
| 5 | Tool of a hand-added server | the server's own read-only hint | asks once per tool and chat |
| 6 | Tool of a vetted server that changes something | the model check in a chat; the mode elsewhere | as 5, unless its name says it sends, publishes, pays or deletes |
| 7 | `delete_todo` | the approval mode | asks every time |
| 8 | Deleting a named folder | the risky-command list in a chat; `code_auto` in Code | runs in a task's sandbox after a restore point, else asks |
| 9 | "Always allow" and workers | background commands look in the parent's chat, other tools in the worker's own | always the parent's chat |
| 10 | Agent "ask first" together with another reason | two cards, or the first reason only | one card with every reason |
| 11 | Screen action in the agent's machine | the action's stated intent | the machine's network and the chat's permission; the intent can only add a card |
| 12 | Address in the browser that is not `http` or `https` | the browser, which always refuses it | always refused, before any card |
| 13 | `make_animation` | `code_gate` | `Code` in the renderer's real place: isolated runs, not isolated as row 1 |
| 14 | The app's own run of a task's tests (`attempt-check`) | the mode, as for the assistant's own command | the same decision with nobody to ask (D6): it runs where the rules let it, and otherwise the review says it was not allowed |
| 15 | A worker of a routine that pauses | refused, since only the routine's own chat is known to pause | waits for the card like the routine |

Row 12 follows `fix/browser-local-files` and row 13 `fix/animation-isolation`, both in this branch's base. The first also asks the egress gate where Private mode lets the browser go; that refusal, too, stands before this decision. The facts already have a place for both.

Other surfaces: `cortex` in the terminal is always Ask with a host that denies (`src/chat/cli/terminal_chat.rs`); `-p` is Unattended (`headless.rs`); `-p --code` is Auto with a host that denies (`headless_host.rs`), or, with `--unattended-container`, one that accepts everything inside a disposable container; Telegram, Slack and Discord map "Allow changes" to Autonomous; evaluations are Unattended; mini apps are always Ask. In the window, Chat stores its mode in `cortex.chatApproval` and Code in `cortex.mode`; both already default to Auto.

Two facts make revocation late. The session's folders and the agent are read once per turn (`engine/turn_parts.rs` `turn_scope`), and a routine's "Allow changes" becomes the turn's mode at the start (`engine/scheduled.rs`). Only `grants::allowed` reads its file each time.

### What changes, by surface

The table compares the app before group 5 with the app after it, read from the same test (`turn/engine/policy_tests.rs`). Before it, a Code folder that is not a task ran its commands on this computer; `folder-chat-isolation`, in this branch's base, isolates them, and the rows it added have no "before". One letter per surface: Chat, Code task, Code folder without a worktree, worker of a chat; then a routine with "Allow changes", without it, and one that pauses. `R` runs, `M` runs after a model checked it, `K` asks and a yes can cover the chat, `A` asks every time, `U` asks only because the chat read content from outside, `N` refused, `-` not offered there.

| Call | Before | After |
|---|---|---|
| command (`npm test`, online, or unclear such as `curl`) | `MRR-RNA` | `KRR-RNK` |
| command, not isolated | | `KKK-RNK` |
| the same, in a chat that was allowed | | `RRR-RNK` |
| the same, and the chat has read content from outside since | | `KKK-RNK` |
| the same, with "Never ask in approved folders" | | `KRR-RNK` |
| command that asks for this computer | | `KRK-RNK` |
| `git push` | `AAA-RNA` | `AAA-NNA` |
| delete a named folder | `ARR-NNN` | `ARA-NNA` |
| delete a named folder, not isolated | | `AKA-NNA` |
| edit a file | `MRR-RNA` | `KRR-RNK` |
| edit a file, not isolated | | `KKK-RNK` |
| `run_code`, isolated | `MRR-RNA` | `RRR-RNK` |
| `run_code` that writes a page, tests it, or edits in place and tests again | | `RRR-RNK` |
| `run_code` that deletes files by name | | `RRA-RNK` |
| `run_code`, not isolated | `ARR-NNA` | `AKK-NNA` |
| background command, not isolated | `-RR----` | `-KK----` |
| send a message | `AAA-RNA` | `AAA-RNA` |
| change something in a vetted service | `MRM-RNA` | `KKK-NNK` |
| reading tool of a hand-added server | `RRR-RUU` | `KKK-NNK` |
| web request that is not GET | `AAAARNA` | `AAAARNA` |
| act on a website | `RRR-RNN` | `KKK-RNK` |
| the same, on one the chat was allowed, after reading its pages | | `RRR-RNR` |
| the same, and the chat has read from somewhere else since | | `KKK-RNK` |
| delete a to-do | `RRR-RNA` | `AAA-NNA` |
| the assistant's own plan, canvas and tasks | `RRR-RRR` | `RRR-RRR` |
| a memory, a page or its notebook (`approvals-cover-what-runs`) | `RRR-RRR` | `RRR-RNK` |
| a message to another agent (`approvals-cover-what-runs`) | `RRR-RRR` | `KKK-NNK` |
| animation, isolated | `MMM-RNA` | `RRR-RNK` |
| animation, not isolated | `AAA-NNA` | `AKK-NNA` |

Where the app asks or refuses less than before, and why:

- `run_code`, an animation and a command whose effect is unclear no longer wait for a model's check where they run isolated (D4). The check asked only when the model said so, and answered differently to the same call.
- Without isolation, an animation in a folder the person approved is covered by the chat's one yes (rule 8), and so are commands left running, which taking the permission back stops.
- A delete of named paths in an isolated task with a restore point also runs in a routine with "Allow changes" (rule 5).
- A routine that pauses shows a card wherever a chat would (D6): for a website, a push and deleting a folder, where it refused. What a chat may keep, it may keep.
- `curl` that sends something to this computer, and to no other, is a command like any other (D2).
- The untrusted-content gate is answered by the chat's yes to work without isolation, for a command that names no program that reaches other computers, and by a command that runs isolated outside a task too (D4).
- Against `folder-chat-isolation`: a task's background command on this computer asks once per chat in Automatic, where it asked each time, and where nothing isolates a folder's commands "Continue" covers the chat in Automatic, as the card says. Both are rule 8.

Everything else is the same or stricter. Where nothing isolates the commands of a Code folder, one card asks where nothing did, and one more after the chat reads content from outside. A routine does not publish, change connected services, use the tools of a server added by hand or delete a to-do by itself. `git` counts as reading only where it is isolated, "Always allow" on an isolated command no longer answers for the same tool on this computer, and a background command meets the check for untrusted content.

The table's last column is a routine without "Allow changes" that pauses. One with "Allow changes" that pauses, which is what a new routine is once the switch is on, has a column of its own in the test: it runs what the routine with "Allow changes" runs and asks where that one refuses. So nobody is asked again about what the switch already answers, and nothing is refused that the person could have answered. The last column of the test is a routine with "Allow changes" in a Code folder: where nothing isolates its commands, or one asks for this computer, it needs the chat's own yes (`folder-chat-isolation`), so without one it refuses, or asks if it pauses.

### What already holds

R5.10b refuses indirect outputs after a confidential read before hooks, approval and dispatch. R6.11b requires a sealed receipt before remote media and vector operations. Both are refusals that stand before this decision; no verdict here can lift them. A turn that stops because the chat's storage is locked (`TurnLimit::Storage`, `fix/canvas-recovery`) makes no further call; the person's retry (`chat_retry_storage`) unlocks storage and grants nothing, and while it is locked the grants file cannot be read, so nothing counts as allowed.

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
    pub leaves: bool,        // it asks for this computer where the folder's commands are isolated
    pub read_outside: bool,  // content from outside came in after the yes to work here
    pub held: Held,          // what the person has allowed, read now
    pub raised: Option<Reason>,
}
pub enum Verdict { Run, Ask { reason: Reason, keep: Keep }, Refuse(Reason) }
```

`ApprovalMode` stays as the stored and IPC value. `Autonomous` becomes Auto with nobody there and `Unattended` becomes Ask with nobody there, so routines stop being a separate policy. `Facts` has no field for the model's description, intent or request text: a caller cannot pass one by mistake. The effect says whether a delete can be put back and whether an edit has an undo; `Held` says yes or no for this call's own site and tool, so the function handles no names.

Until group 5 moves the callers, `decide.rs` and the code that gathers its facts are compiled for tests only (`test-utils` in the kernel, `cfg(test)` in the app). The app's binary does not contain them, so there is no unused code to excuse. Group 5 removes the two conditions with the first caller.

### D2. The app establishes the facts

`src/chat/turn/tools/facts.rs` (layer 2, `turn`) builds `Facts` from the tool, its parsed arguments, the resolved session scope and the live sandbox state.

| Effect | Comes from |
|---|---|
| `Read` | tools the app wrote and marks as reading or showing; the strict command reader (`read_only.rs`); GET requests; a vetted server's read-only tool; `run_script`, which only computes |
| `Note` | what the assistant keeps for itself or proposes, in the app: memory, notebook, canvas, tasks added or ticked, proposals, generated media, stopping its own command. It never asks, in any mode, as today |
| `Change` | an edit through the file tool; a built-in whose result the person can undo in the app |
| `Code` | any other command or program: its text never proves what it does |
| `Delete` | a delete by name, `rm` and its relatives, `delete_todo` |
| `Outside(Send, Publish, Pay)` | existing word and command tables; web requests that are not GET, as `Send` |
| `Act(site)` | `browser_act`; input on a machine that can reach the network |
| `Protected` | administrator and system commands, credentials, the app's own data, a path outside the folders |
| `Authority` | tools that give the assistant more power (`promote_tool`, `request_capability`, `save_skill`); they keep their own fuller card |
| `Unknown` | everything else |

- `delegate` and `message_agent` are `Read`: they start a turn whose own calls are decided one by one. `make_animation` is `Code`, in the place its renderer reports.
- The person's own screen (`computer` without a machine) is `Unknown`: a click there can do anything, and the chat may keep it for that tool, as today.
- The notes tools (`notes_create`, `notes_append`, `notes_patch`) are `Change` with an undo: each answer carries an undo the person can use, and it refuses if the note changed since. That undo lives in memory and is lost when the app closes, so it covers the visit in which the change was made, not later ones. `schedule_task`, `retire_tool` and `manage_agents` are `Change` too: the person can remove, restore or edit the result on its own page. `delete_todo` and removing an agent have no undo and are `Delete`. Writing a tool with `create_tool` is a `Note`, since it cannot run yet; replacing one the person approved is `Authority`.
- `video_evidence` is `Act` on the video's site: it downloads through an outside program and asks today.
- The table is exhaustive over the built-in names and has no "reads" fallback. A test walks `builtins::NAMES` and the handler table and fails on an unclassified tool.
- A hand-added server's "read-only" hint is the server's own claim: `Unknown`.
- `curl` counts as reaching this computer only (`code_auto/this_computer.rs`) by a list of what is allowed, not of what is not: a strict parse of the command, addresses that are literally `localhost`, `127.0.0.0/8` or `[::1]`, options that are on a list, files it sends inside the folder, no proxy in the environment and no `curl` settings file. Then it is `Code`, so trying the project's own server asks nothing more. Any doubt leaves it as it was: a command that reaches other computers.
- `git` is `Read` only where it is isolated: it can start other programs.
- The arguments are the ones the tool offers. The app takes out any other before it reads, shows or runs a call, so the model cannot set one that the app keeps for itself.
- When several effects apply, the strictest wins.
- `Place` is `Isolated` (no network), `IsolatedOnline`, `Machine { online }` or `Host`. It is read from what the connector or the launch at hand will really use (`bash::place`, the prepared process, the renderer), never from whether the chat is a task, and `isolated_only` pins it, so a sandbox lost between decision and execution fails instead of falling back to the host.

### D3. The rules, in order

First match wins. "Asks" becomes a refusal when nobody can answer (D6).

1. `Read` and `Note` run. In Plan everything else is refused.
2. `Protected`, `Authority`, `Outside`: ask every time; nothing can be kept.
3. `Unknown`: ask; may be kept for that exact tool in that chat.
4. `Act(site)`: ask; may be kept for that site in that chat. Several sites in one call are all named. On a machine without network it is `Change` in isolation. After that yes, once the chat has read from anywhere but that site, the next step there asks once more (D4a).
5. `Delete`: for named paths inside a task's worktree, when this turn's restore point was saved, it runs in isolation, and without isolation it follows rule 8 while someone is watching. Otherwise asks every time.
6. `Code` and `Change` in `Isolated`, or on a machine without network: in scope.
7. `Code` in `IsolatedOnline`: in scope only if the person opened that network (the agent's network switch or the Code setting); otherwise ask.
8. `Code` and `Change` on `Host`: in scope only with "work here without isolation" for this chat; otherwise ask, saying why. For commands it can be kept only for a folder where the person allowed commands: an approved Code folder, or a folder open to every chat with the Shell switched on. Without such a folder, code asks every time, as today. For edits any folder the person gave the chat is enough. The question about the chat belongs to Automatic: Ask and Accept edits ask about each call anyway, so a yes there covers that call, or that tool with "Always allow", as today. A command left running on this computer follows the same rule in Automatic, where taking the permission back stops it; in the other modes a task's asks every time (`permissions/session-scope`). So in Automatic no command that may do more than read runs on this computer without isolation or the chat's one yes; one that the strict parser proves to only read is `Read`, in every mode. A `Change` with an undo in the app needs no folder and is in scope. Where the folder's commands are isolated and one asks to leave (`leaves`), "Continue" allows that command, only "Always allow" covers the chat, and "Never ask in approved folders" does not answer it.
   - After that yes, once the chat has read content from outside, the next command on this computer asks once more, whatever it is (D4a). It is a second question only where the answer would have been to run.
9. In scope: Auto runs. Accept edits changes files, isolated or not, and asks for the rest, changes inside the app included, as today. Ask asks, and one yes still covers a task's sandboxed commands. Input on a machine without network runs in all three, as today.
10. `raised` turns Run into Ask, never the reverse.

**Reversible** means that the app itself can put things back: the task's restore point, or an undo in the app. A model's assurance does not count. A restore point leaves out files Git ignores. Deleting those in a task's worktree is accepted because the worktree is a separate copy and the person's checkout is untouched.

In a Code folder that is not a task there is no restore point, so a delete asks every time. The folder is the person's own copy, and the app keeps no record of which files the chat itself made, so it cannot tell those from the person's. In a chat's own work folder only the chat's programs write, and there a program that deletes by name runs. Its commands run isolated (`folder-chat-isolation`), and an edit of the folder's own files counts as isolated with them: what the file tool writes there is no more than what an isolated command may. Where nothing isolates commands, rule 8 covers both with one card.

### D4. Opinions can only raise

`raised` collects, and shows on one card: the agent's "ask first" list, "Ask more often", a tool that the person set to "Ask" in Connections, the Decisor, a reviewer model the person configured, and a machine action whose stated intent sends or pays, or which states none. The kernel's `with_decisor` property test extends to all of them.

A tool's name is read as words in every usual style, so `sendMessage` sends as `send_message` does. A name that could be read both ways counts as sending.

A tool set to "Ask" asks in every mode and each time, and no yes to it is kept: otherwise one "Always allow" in a chat would undo what was chosen in Connections. Only a saved "Ask" counts. What a tool declares for itself, and an approval that lapsed because its server changed the tool, stay with the registry and ask where they did. The Shell's choice covers a command left running. The registry is told that the call was asked about, so there is one card.

The untrusted-content gate stays in the registry, behind the decision. Its reason goes on whatever card the decision shows, and that yes answers it, so there is no second card. Where the decision shows none, the registry asks with its own card, which is also the only one that shows hidden characters. It offers no "Always allow": what the chat read asks each time. In a chat that may work without isolation, that yes also answers this gate for a command that names no program that reaches other computers (`code_auto::names_network`). Otherwise every command with a variable or a substitution would ask again once the chat had read a command's output, which is no longer once per chat. A web request that sends asks each time, and its card says there what the chat has read.

The default model check before each Auto change goes away. The deterministic rules replace it, and a second model call per step costs time and gives different answers to the same call. A configured reviewer is still consulted. Its answer is read by the first word and an empty one is asked for once more. The card says whether it asked or gave no clear answer, never its own words. No answer from the Decisor leaves the rules' verdict, which no longer depends on it: an unclear command is `Code` and needs isolation or the grant.

### D4a. Content from outside after a yes

A yes to work on this computer is given knowing what the chat had read until then. A script's name says nothing about what it does, and once the chat has read a page or a message the script may hold what somebody else wanted. The registry's gate asks only about commands that name a program which reaches other computers, so `sh x.sh`, `make` and `npm test` need a question of their own.

- The registry numbers the readings of a chat (`exposure::outside`), beside what it keeps for its own gate, and saves them with it, so a restart changes nothing. For each yes it keeps the number of the last reading the person knew of. The count belongs to the chat that owns the work: what a worker reads is in its answer, so it counts for its parent, and what another agent read counts when it replies.
- What counts: mail, the browser, feeds, the screen of a machine, connectors and tools from a server, a written tool that may reach the network, web search, video, calendar events (others write invitations), and the documents of a library, which can mirror a shared folder. The rest of a long result counts as the call that made it did.
- What does not: what the chat's own commands and code print, the files of its folder, its notes and memories, and what the person writes or attaches. Otherwise every build would ask again.
- A yes answers the readings there were when the card appeared. One that comes in while the card waits is left for the next command.
- A yes to a call that asks every time, such as a push, is for that call and does not answer this question. Neither does running a command that only reads.
- Choices made ahead of time are not a yes of the chat's, so they stay as they are: "Never ask in approved folders", and "Allow changes" for a routine outside a Code folder.
- Edits by the file tool are not commands. The registry's gate already asks about them after such content.

A yes to act on a website is the same kind of yes, so the next step there also asks once more, with one difference: **what that website itself shows does not count, anything else does.**

- Each step returns the page it leads to, so if the site's own pages counted, every step would ask. The person said yes to that site and its pages. What they did not know of is another page, a search, a message or a connector's answer that tells the chat what to do there.
- Another website counts even if the chat may act on it too: a yes to use a forum is not a yes to do in the webmail what a post in the forum says. Work that goes back and forth between two allowed sites asks each time it comes back.
- A page belongs to the website where it ended up, as the browser or the request says it (`final_url`), and not to the one that was asked for. `browser_view` cannot say, so its page belongs to the address it was given: where an allowed site sends the browser is that site's doing.
- The same holds for an agent's machine that can reach the network: its own screen does not count, anything else does. A video's evidence sends an address and nothing else, so its site's yes is not asked for again.
- Permission given ahead of time stays as it is: a routine whose "Allow changes" covers websites is not asked (D6). R13.8a2 changes that.

A web request that sends is not such a yes. Its card shows all that the request sends, where a card for a step on a page can only show a click, so each request has its own card and none is kept.

The card says it in plain words and offers "Continue" and "Decline": "Always allow" would keep nothing, since the next reading asks again.

The words about the untrusted-content gate (D4) are chosen by where the content came from: web pages, mail, a connected service, or several of them. The output of the chat's own commands, and the descriptions of a connection the person added by hand, are not why a card with another reason asks, so they are named only on the card that nothing else asks for.

### D4b. What the untrusted-content gate reads

D4a counts readings against a yes. The registry's gate (D4) reads marks instead: whether the chat has private data, and where others' words came from. Both follow these rules:

- **One reader.** Marks, seen addresses and the limit of links belong to the chat that owns the work (`store::owner_chat`), as the count already does. What a worker reads counts for its chat and for the other workers from the next call on, and the other way round. A call already let through is not stopped.
- **Between agents.** `message_agent` copies marks and seen addresses with the message, and again with the answer. A yes is never copied. A branch of a chat gets the same.
- **Marks are only added.** Nothing a worker, a branch or an agent does takes one away.
- **The engine's own tools leave marks.** A web search and a video count as web pages; the calendar and a library as a shared service, which is private too. `browser_view` opens a page in the person's browser, so it meets the same question as `browser__fetch` and uses the same limit.
- **For addresses only.** These marks answer the question about opening an address, not the one about changing a file. Counted over 44 ordinary requests, asking about files too would have put a card on the commonest of them ("search this and write me a summary in a file") wherever the file tool runs by itself.
- **The address of a search result is seen.** The model wrote nothing of it, so opening a result asks nothing. Only the result's address counts, not one in its text or in the query. A search service can answer with a link to its own page for the query; an address with a parameter that holds only words of the query is left out.
- **The address that the person gave is seen.** At each step the chat's own messages (`own_words`, without what the app adds) and the instructions that the person saved in its routine's editor (`savedByPerson`) are read again, so an edit counts at once and a restart loses nothing. Only the whole address as written counts. What a feed, a folder or a program adds to a run is not in the instructions. The mark is for the text saved there: any other save with another text takes it away, and what a task says of itself when it is read, sent or brought back is not believed. Without the mark the run's result says to open the routine and save it. These addresses are not passed on between agents.
- **The card** of a worker's call is its chat's: it shows there, and "needs you" names and opens that chat.

Limits, accepted:

- Words from a search, a calendar, a library or a video can reach a file without the card that a page brings.
- An address made from the query in its path, and not in a parameter, counts as seen. Comparing the words of a path would leave out ordinary results, such as an article named like the query.
- Seen addresses live in memory. After a restart a result may ask again.
- An address typed without `https://`, or sent from a messenger, does not count as typed. Text that the person pastes does.

Kept state: a chat saved before this keeps its marks. What it read with the engine's own tools left none, so those start with the next reading; its first turn asks as it did. Marks kept under a worker's own id are never read again: that worker has ended, and the oldest entries make room for new ones. The two new names are ignored by an older Cortex, which then asks as it always did.

### D5. Scope is granted by the person and read again each time

A folder is kept at its real place (`AllowedFolder`). When the chat's own folder is off or replaced, it stays the chat's folder and is refused with the reason, before any card. Without it, the chat would become one with no folder, whose commands follow other rules.

No new store. Scope is what already records the person's choices, plus three kinds of key in `chat/grants.json`:

| Held | Given by | Taken back in |
|---|---|---|
| folder | Code folder approval, folder picker | Settings, the chat |
| network for code | agent page, Code settings (advanced) | same place |
| `without_isolation` | the card, or the advanced setting for every approved folder; for a command that leaves the isolation, "Always allow" on its card | Settings → Privacy, Code settings |
| `site:<host>`, `machine:<agent>` | the card | Settings → Privacy |
| `<tool>`, `task_commands` | the card ("Always allow"), as today | Settings → Privacy |
| `network_commands`, `agent_task_commands` | the same card, for an isolated command with a network, or one of an agent that asks first | Settings → Privacy |

- "Continue" on Automatic's card keeps `without_isolation` for Automatic only (`Grant::automatic`). The modes that ask about each command go on asking until "Always allow".
- A yes to an isolated command is kept as that and never under the tool's name, so it says nothing of the same command on this computer.
- Keys hold a host, an agent id or a tool name, never arguments. They are listed under plain names. No tool can write a grant.
- Grants are looked up by the owner chat (`store::owner_chat`), so workers share the task's and leave none behind. A worker's folders and network never exceed the parent's.
- A `scope::current` helper replaces the turn-long copy for decisions and dispatch: it re-reads the approved folders, the agent and the grants. The turn-long copy may only narrow it.
- A folder added to a chat can be taken off while it answers: the next call no longer reaches it. A file call already admitted runs to its end with the folders it was admitted with, and its result reaches the model; what was read before stays in the chat. The app says both when the person takes the folder off during a reply. Commands never had these folders. A folder added during a reply counts from the next message, as the turn may only narrow.
- The verdict is computed again after a card is answered and right before dispatch, for the exact arguments shown. A yes covers the same verdict only, including what it could keep. If the folder went away meanwhile, that is another question, and the connector refuses the path.
- `Always` answered on a card whose verdict was `Keep::Never` counts as once, also from a messenger or the Activity page.
- A yes that lets work run on this computer without isolation, for one command or for the chat, is given in the app, where the person reads the command. The messenger's message says what the yes covers and has buttons only with "Allow irreversible actions from the messenger".
- A failure to read a grant or a setting counts as "not granted".
- Revoking `without_isolation` stops the background commands that chat started under it. Going back from "Never ask in approved folders" stops the ones of every chat without that grant. A foreground command already running ends by itself within its two-minute limit; the card's text does not promise otherwise.
- "Always allow" in a tool's account settings keeps answering only the untrusted-content gate. It does not grant an external effect.

### D6. Nobody there

`Watching` shows a card; no answer in time refuses. `Pausing` asks whatever a chat would ask, and the card waits. `Nobody` refuses with the reason, and the model is told that nobody could approve, not that the person declined.

Until now a routine that pauses refused what is hard to undo, on the grounds that nobody was looking. But "Pause and notify me" is a person saying "ask me", and what the owner decided is that a routine does not publish or change services by itself: with a yes on a card it is not by itself. Refusing left the person with less than they asked for and nothing safer, since the card shows the call and nothing happens without an answer. A yes to what asks every time is never kept, so the next run asks again, and the answer to such a card is given in the app, not in a messenger. Without an answer in time the call is refused and the run's result says so.

What "Allow changes" already answers is not asked again: a routine that pauses edits, runs commands, sends and acts on websites under it as one that does not pause. A command left running on this computer is the exception. It outlives the step the person allowed, so it asks once, as in a chat. The registry's card for untrusted content waits fifteen minutes, which is not enough here, so the decision shows that card itself for a routine that pauses.

A worker has the presence of the chat it works for. In a routine that pauses, its card is the routine's: the worker's host already sends cards to the parent's, so the run shows as paused and the worker waits like its parent would. A worker is never more present than the parent: where the routine refuses, so does the worker.

The app's own check of a code task (`attempt-check`) has nobody, whoever is watching: the person did not ask for that command, so the app never puts a card in front of them for it. It runs where the rules let the task's commands run: in Automatic, or after the task's one yes. Otherwise its result is "not allowed".

The owner decided on 22 December that a routine with "Allow changes" keeps editing files and running commands, but does not publish work or change a connected service by itself. That waits for a permission of its own (R13.8a2). A routine that did so until now stops doing it, so its result must not leave the person guessing: the app adds to the run's result, itself and not through the model, which calls it did not make for this reason and what the person can do (ask for it in the run's chat, where a card can be answered, or let the routine wait for approval where that helps).

`admit` notes each call refused because nobody could answer with the run (`scheduled_runs::StepLeftOut`, one fixed sentence per kind), and a worker notes it with the run it works for. The sentences go into the report's "What it did not do", the notification and the run's row in Activity, so a routine without an agent, which has no report, says it too. A run that left out something meant for the outside, or a step that nothing else in the run did, counts as failed even when the model answers that it is done. A run that found another way counts as finished, with the note. A step that the untrusted-content gate asked about, with nobody to approve it, is noted the same way. Messengers and the command line tell only the model, whose answer the person reads there.

Whether anybody can answer is a fact of the host (`Host::can_answer`), not of the mode: `-p --code` without `--ask` works in Automatic with nobody there, and is told so.

For the split in the proposal, `Held.act_outside` is one fact for unattended turns. In this change it is "Allow changes is on and Always ask before sending is off", and covers `Send` and `Act`. R13.8a2 replaces that line with a permission of its own. It never covers `Publish`, `Pay`, `Delete`, `Protected` or `Unknown`. "Allow changes" promises to "write files or run commands without asking", so it also counts as `without_isolation` in the folders where the person allowed commands. It is read from the routine before each call, so switching it off stops a run at its next change.

`--unattended-container` stays a named exception: the operator asked for it on the command line and the run checks that it is inside a container. It is a value the CLI passes in memory. No request from the window, setting or stored file can set it.

The registry's own check, a tool that the person set to ask, and the question of an external program follow the same rule: with nobody there they are refused at once. A file after a page is the common case ("read the news and save a summary"), so that refusal tells the assistant what it can still do. A document of Cortex needs no card. The run's result says that the file was not changed; the run has failed only if the text was not saved either.

A card about what the chat has read offers no "Always allow", since the next call would ask again, and it knows whether the turn has read confidential content, as the other cards do.

### D7. Every caller goes through it

`execute_with`, `run_code`, `start_background`, `confirm_change`, `browser_act`, video evidence, the note and task built-ins and the frame calls ask `tools::admit(...)`, which gathers facts, decides, asks and records. `needs_approval*`, `change_gate`, `code_gate`, `start_gate`, `automatic_reason`, `mode_approves` and the `code_auto` verdict are deleted as their callers move. `code_auto`'s command and path reader stays, as a classifier. `waits_on_user` in `steps.rs` uses the same verdict to know if a call will wait. `remote_approval::irreversible` comes from the reasons on the card, so the messenger and the Activity page follow the same rule: what nothing can take back, what opens something the app protects and a yes to work without isolation are answered in the app.

The registry's gate stays behind the decision as an independent check. `browser_view` and `browser_act` start to count as web content there; today what they show is not recorded.

External agents (`external_turn.rs` `permit`) use the same reason table for the requests they send, and always ask. The title they send is a claim, so it can make a card once-only and nothing else.

### D8. What the person sees

Nothing new in the simple view. The missing-isolation card says, in the interface language: "Cortex cannot isolate its work here. If you allow it, it can change files and run commands on this computer in this chat." It offers "Allow in this chat" and "Decline", and nothing else: a yes for one command would only bring the same card back. The website card names the sites that "Always allow" covers in the chat. Both end with where the permission can be taken back: Settings → Privacy & permissions. A card shows every reason that applies, the rule's own first and the others after "Also:". Every sentence on a card is one of the app's, in the interface language; nothing a model wrote about its own action appears there.

Advanced, in Settings → Tools: "When work cannot be isolated": "Ask once per chat" (default) or "Never ask in approved folders". Never asking answers only that one question: what deletes, sends, publishes or pays still asks, and nothing changes in a chat without an approved folder. Choosing "Ask once per chat" again stops the commands left running in chats that have no permission of their own. The result of a routine that left a step out points to "Pause and notify me" where a yes on a card would let it, and to "Allow changes" where that is what is missing. R13.8b writes the general explanation of the scope.

## Approval and sandbox

This change adds no command, file access or destination, and makes no sandbox weaker. It gives up three existing cards: the repeated missing-isolation cards after the first in a chat with an approved folder, deletes inside an isolated task that has a restore point (which already run today), and the model check described in D4.

## Alternatives

- **Keep the gates and test that they agree.** Cheaper now, but each new tool needs the rule in several places, which is how the table above came about.
- **Let a model judge each call.** Flexible, but slow, costly on small local models, and not repeatable. Kept only as a way to add a card.
- **A rules file such as "allow bash(npm *)".** Familiar to developers and precise, but it is another thing to learn, and a command's text does not show its effect. Could come later as an advanced source of `Held`.
- **Sandbox everything and drop the rules.** The best end state for local work. It does not cover mail, websites or services, and ordinary Code folders have no sandbox yet.
- **Follow 20 December literally: no card without isolation.** Fewest interruptions, but the row's acceptance asks for a confirmation before an external effect, and without isolation the app cannot tell which command has one. The owner replaced that answer on 22 December: Cortex asks once per chat, and never asking is the advanced option.
- **Ask per command without isolation.** Strictest, but people stop reading after a few. One clear question is worth more.

## Risks / Trade-offs

- A program allowed without isolation, or on an open network, can do anything the person can. The rules read only the visible command. → The card says so, the grant lasts for one chat, and known outward commands still ask.
- A site allowed for the chat is allowed for everything done on it: the app sees clicks, not what a page does with them. → The grant is per site or machine, and stated sends and payments still ask. `docs/network.md` must say so.
- A click can lead to another site. → `browser_act` checks the page's host before each step and stops when it is not allowed. A redirect caused by the last step still reaches the new site.
- The word tables miss tools with unusual or non-English names. → A tool nobody vetted is `Unknown` and asks anyway.
- More cards for people with hand-added servers or a Code folder without a worktree. → One per tool or chat. The journey counts them.
- Reading scope per call costs file reads. → Small files, read once per call. Measure the twenty-step test and compare with master.
- A large move in security code. → First add the function and a table of today's verdicts, then move one caller per commit and keep every existing refusal test. A test that asserts a behaviour listed here as changing is updated in the commit that changes it, with the requirement named; none is removed.

## Overlap with open work

- **PR #290 (`agent-provider-profile`)** is in this branch's base. Group 5 edits only the body of `permit` in `external_turn.rs` and leaves the waiting and cancellation code alone. Its provider grants live in memory and concern keys, so they are not part of `Held`.
- **`fix/canvas-recovery`** is in this branch's base. It changes `engine/{steps,limits,turn_parts}.rs` and `handlers/team.rs`. Group 5 touches only `waits_on_user` in `steps.rs` and the scope helper in `turn_parts.rs`; writing to the canvas stays a `Note`.
- **`fix/animation-isolation`** is in this branch's base. It moved the approval of `run_code` to `confirm_code`, shared with `make_animation`. Group 5 changes that one place, and the renderer's isolation gives the `Place`.
- **`feat/attempt-check`** is in this branch's base. Its call goes through the same path as the assistant's commands; group 5 only marks it as a call nobody is asked about.
- **`fix/browser-local-files`** is in this branch's base. It checks the address and Private mode inside `webpage::act`. Group 5 must call that check before the site's card, so nobody approves what is then refused.
- **The webhook record of a routine** travels on the turn's host (`Host::webhook_turn`) and workers forward it. Any host this change adds must forward it too.
- **R5.10b and R6.11b** keep their refusals before this decision. Tests cover both orders.
