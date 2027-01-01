## Context

Built on `automatic-scope`. One pure function, `cortex-kernel` `approval/decide.rs`, answers Run, Ask or Refuse from facts that `chat/turn/tools/facts.rs` establishes and `tools/admit.rs` acts on. Paths are relative to `src-tauri/src/` unless they name a crate.

What is there today for a run with nobody watching:

- `Held.act_outside` is true when "Allow changes" is on and "Always ask before sending messages and paying" is off. It lets `Send` and `Act` run and covers nothing else.
- The registry's gate asks about a call that sends data when the chat has read both private data and content from outside. For a run it counts as a refusal, or as a card where the run pauses.
- `StepLeftOut` keeps, for a scheduled run, one fixed sentence per kind of step it did not make. A messenger's turn has no such record.
- `exposure::outside` numbers what a chat read from outside, by place, and what the person allowed knowing it. Only the yes to work on this computer and the yes to a website use it.

## Goals / Non-Goals

**Goals:** a permission of its own for what reaches other people; no send, by a run that has read what others wrote, that nobody saw; nobody surprised by a routine that goes quiet.

**Non-Goals:** publishing or paying with nobody there; judging the text of a message; containing a program that "Allow changes" lets run on this computer. A script of the routine's own folder that sends mail is a command, and the app cannot tell. That is as today.

## Decisions

### D1. One fact, from a switch of its own

`Held.act_outside` becomes: nobody is watching, the switch is on, and "Always ask before sending messages and paying" is off. "Allow changes" leaves the expression.

- A routine's switch is `Task.act_outside: Option<bool>`; `None` is "not answered" and counts as off. `scope::current` reads it with "Allow changes" before each call, so turning it off stops the next one.
- A messenger's is a `bool` in its settings. `ScheduledRuns` keeps it for the turn that a message started, where a worker of the turn finds it too. It counts from the next message.
- It is independent of the mode, so a routine without "Allow changes" can send. Plan mode still refuses.
- A worker has its routine's.
- Only the window's own commands save it. `schedule_task`, the agent wizard, imports and the learning review create routines with it unanswered or off, and no tool can change it.

"Always ask before sending messages and paying" stays: it is the one switch that stops every routine at once. While it is on, the routine's switch is shown off and disabled, with that reason.

### D2. What it covers

| | Switch off | On | On, after content from outside |
|---|---|---|---|
| send a message, or a web request that is not GET | asks / left out | runs | asks once more / left out |
| act on a website | asks / left out | runs | the same website's pages: runs; anything else: asks once more / left out |
| the agent's machine, networked | asks / left out | runs, also when it says that it sends | its own screen: runs; anything else: asks once more / left out |
| the same, saying that it pays, or saying nothing | asks / left out | asks / left out | asks / left out |
| publish, pay, delete, change a connected service, unknown tool | asks / left out | asks / left out | asks / left out |
| edit files, run commands | "Allow changes", as today | the same | the same |

"Asks" is a routine that pauses, "left out" one that refuses and continues, or a messenger. The same rows go in `policy_tests.rs`.

**Less strict than `automatic-scope`,** each with its requirement in this change:

1. a routine or messenger without "Allow changes" can send and act on websites, with the new switch on;
2. on an agent's machine, an action that says it sends runs with the switch on. Otherwise a model that says "send the form" is stopped and one that says "press the button" is not. One marked irreversible, one that says it pays or says nothing, and a risky pattern still ask.

**Stricter:** "Allow changes" alone sends nothing; and with the new switch on, content from outside stops the next send until the person answers.

### D3. A payment on a website

`Pay` is known by a tool's name. On a website the app sees a click, so "never pays" needs a check of the page. Before each click and each Enter of a run that acts under this switch, `toolkit/webpage.rs` asks the page, through the browser, two things about the element: whether its own label says that it pays or orders (a fixed list in the app's six languages), and whether its form, or a frame inside it, holds a card field (`autocomplete="cc-…"`, or the frame of a known payment service). Either stops the sequence there, and the result says: "It stopped before a payment on a website. Do that step yourself."

This is a stop for the ordinary case, not a guarantee: a page can call its button anything, and one-click orders exist. So the switch does not promise it, and `docs/network.md` says so. Posting on a website is acting on it; "publish" in this policy is work: a push, a pull request, a package, a release.

### D4. Content from outside

The number of the last reading, in `exposure::outside`, already answers "has it read anything from outside since". The switch is an answer given ahead of time, before any reading, so it starts at zero:

- `Send` runs while nothing from outside has been read. `Act` runs while nothing has been read from anywhere but that website or machine.
- After that, a routine that pauses asks once, the card says why, and a yes covers what was read until then. One that cannot ask leaves the step out (`StepLeftOut::AfterReading`).
- Where the chat has read private data as well as content from outside, the check that stands behind the decision asks about each message, as in any chat, so a yes there keeps nothing and the card does not promise more.
- The answer of a web request that sends is content from outside too, so a second request in the same run asks.
- What counts is what counts in R13.8a, D4a. In addition, the titles and links of the new items that start a feed routine are in its first message, so its run starts as having read them. So does a run that a program starts through the local API with an input of its own: the program is the person's, but what it passes on may be a form or a message that anyone wrote.
- The path of a new file that starts a folder routine, and the files of its folder, did not count here. Since `approvals-cover-what-runs` every run of such a routine counts from its start: what arrives there can be a download or an attachment.
- A follow-up that continues a chat has read what that chat read.

**What this costs.** "Every morning read my mail and send me a summary" reads mail and then sends, so each run asks. With "Pause and notify me", which is the default, it is one card per run; with "Refuse and continue" it does not send. The switch fully answers a routine that works from its folder, its commands, its notes and one website. Two things make this less than it looks: a run's result already reaches its person without the assistant sending anything (the notification, the chat, and the routine's own webhook), and an exact rule can lift it later. If the instructions name the recipient ("send it to ana@example.com") and the call goes to that recipient and nobody else, content from outside cannot have chosen the destination. The app can compare the two by itself. It needs a reader of recipients per service, so it is left for R13.8a4, together with the easier half: the app itself delivering a run's result to the messenger or address that the person chose in the routine.

Alternatives: *let the switch cover it anyway*, which would let what others wrote choose what is sent and to whom; *count only mail*, when a page can say as much as a message.

**A messenger's chat lasts for weeks,** so after its first web search it would never send again: nobody can answer a card there, and the reading does not go away, since the text is still in what the model reads. Where it cannot ask there (D8), its reply says so and that `/new` starts a chat that has read nothing. A person's next message is not taken as a yes: they saw the answer, not the page.

### D5. Saying it

`StepLeftOut::Send`, `SendWithoutChanges` and `Website` say which switch to turn on. `Send` keeps today's sentence where "always ask" is the reason. Each sentence is the app's, translated, and never the model's.

A messenger's turn gets the same record as a run: `ScheduledRuns` keeps what a chat's turn left out, and `run_message` adds the sentences after the answer, in the app's language, naming the switch and Connections. The model's own words stay as they are; the app's come after them.

### D6. A routine that sent until now

A routine needs an answer when all of these hold: "Allow changes" is on, the switch has no answer, "always ask" is off, and its runs sent something or acted on a website without a card. The last one is read once, at start, from the activity log: the calls of its runs' chats and of their workers, classified by the same function that classifies a call. The log keeps the first 300 characters of the arguments and may have been cleared, so when it cannot tell, the answer is yes, it needs one: a needless question costs a click, a missing one costs a message.

- `Task.act_outside_asked: bool` keeps the result, so the log is read once and the notification shows once.
- `chat_tasks` returns it as `needsChoice`. The row in Routines, the agent's page and "Needs you" read the same field. The notification at start names the routine, or says how many there are.
- While it is set, a run waits with a card at a step that sends or acts on a website, whatever its "When a run needs approval" says, for the routine's own number of hours. Its other steps follow its setting. This is the one exception to "Refuse and continue", and ends with the answer.
- Saving the routine from its editor, with the switch on or off, is the answer. Pausing it, or "Run now", is not.

The config rule against planning data migrations holds: nothing stored is converted, and a missing field already means "not answered". The notice is about behaviour that changes, not about a format.

Alternatives: *turn the switch on for these routines*, which the owner ruled out; *ask about every routine with "Allow changes"*, which shows a question to people it does not concern; *only say it in the result*, which is how a missing message is found out.

### D7. In the interface

Read `docs/design-system.md` first.

- **Routine editor**: one row under "Allow changes", the same `setting-row` with a switch. "Send messages and act on websites" / "Let runs do this without asking. To publish or pay, or after reading pages or messages, a run still asks." Not in the agent wizard: a new routine starts with it off and its first result says how to turn it on.
- **Row of a routine that needs an answer**: the sentence and one `button`, "Choose". It takes the place of nothing.
- **Messengers**: the same row in the three cards, made by one function, since "Allow changes" is written three times today. The Telegram help text of "Allow changes" loses "send".
- **Activity**: a row under "Needs you", with the action "Choose".

European Portuguese for the switch: «Enviar mensagens e agir em sites».

### D8. Asking in the messenger

"Look this up and email it to Ana" is what somebody asks from the phone, and the person is there. Today such a turn has nobody to ask, although the app can already send a card to Telegram and read its buttons.

- With "Ask for approval through the messenger" and "Allow irreversible actions from the messenger" both on, a turn started from Telegram asks as a routine that pauses does. One mechanism answers both: `ScheduledRuns` says that the turn waits, and the card goes out as every card does.
- **The card goes to the chat that asked and to no other paired account.** It shows every argument of the call in full: recipients, subject and text, or the command. That chat already carries the conversation, and a yes to "send_email" without the text would be a yes to nothing in particular. No list of fields per service is needed, so none can be missing.
- **It has buttons only when it can show everything.** A confidential chat, Privado, an argument with a secret or with characters that cannot be seen, or more text than fits in one message: the message says to open the app, as today.
- A card waits as long as one in the app does. With no answer the turn stops there and its reply says so.
- The loop that reads Telegram waited for the answer to each message before it read the next update, so it could not see a button pressed meanwhile. Messages now go to one task for each paired chat, which takes that chat's in order, and the loop reads presses at once. One person's open card does not hold up another person's messages.
- Cards of other chats and of routines stay as they are, without arguments.

Slack and Discord have no buttons. There, and without the setting, the step is left out and the reply says so (D5).

## Layers

`cortex-kernel` keeps the rule and reads nothing. `exposure::outside` (`cortex-tools`) gets one key, for sending. The reading of the log and the notice are in `chat/automation/tasks/`, which may use storage and is not used by it. The page check is in `chat/toolkit/webpage.rs`. No new module reaches a layer above its own (`scripts/check-layers.py`).

## Approval and sandbox

Nothing runs in a new place. The change removes a permission from "Allow changes" and adds one that only the person can give. Every step that it lets run without a card is written to the activity log as today. Refusals that stand before this decision (a confidential read, a missing receipt, Private mode, a website the agent may not open) are not touched.

## Risks / Trade-offs

- **A routine that reads and sends asks each run.** D4 says why, what softens it and what would lift it.
- **The payment stop misses a button with another name.** It is one more stop, after a switch that is off by default; not a promise.
- **The log may name a routine that never sent.** Only when it cannot tell. The question goes away with one click.
- **Two switches in the editor instead of one.** Each says one thing. One switch with two meanings is what this change undoes.
- **Holding a run of a routine set to refuse** may surprise a person who chose never to be asked. It happens only until the first answer, and the alternative is a lost message.

## Answers to the open questions (23 December)

1. A "Refuse and continue" routine is held at its first send until its person answers: yes (D6).
2. Recipients named in the instructions are a package of its own after R13.8b: R13.8a4, which also covers delivering a run's result to its person (D4).
3. Files that arrive in a watched folder do not count as content from outside, as in R13.8a: one rule. Replaced by `approvals-cover-what-runs`: every run of such a routine counts from its start.
4. A messenger's chat that has read a page asks there when it may (D8). `/new` is the fallback.
