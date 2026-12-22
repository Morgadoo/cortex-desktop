## Context

A failed model call is made again up to 3 times in a chat and 12 times in a headless run (`turn/engine/finish.rs`, `retry.rs`), then the backup model is tried, then the turn fails. Its finished steps are in the saved conversation, so Continue works, but only when somebody presses it.

## Decisions

**What counts as work done.** The turn has run a tool, or it continues a turn that had. A plain question has nothing to lose and a person in front of it, so it fails as before.

**The order.** First the short attempts of today, then the backup model with its own short attempts, then the long wait, with the model the turn is on by then. The wait doubles from where the short attempts stopped (8 s, 16 s, … ) to five minutes. The last try is made when the limit is reached.

**Which errors.** An error is waited for when it is worth another try as today, and `provider_error::may_pass` agrees: no answer at all, a request limit, or trouble at the service. A refused key, no credit, a model, region or request that is not allowed, and a chat that is too long end the turn. There is no second list.

**A reply that breaks off.** In a chat, a call that failed after some words had arrived was never made again, because the words would appear twice. An outage often begins there. With work done, the retry now happens, and the event tells the window to take back the words and thoughts of the broken call. Tool calls run only from a finished reply, so nothing runs twice.

**Time.** Two clocks. The limit and the turn's time budget use the clock that stops while the computer sleeps, so a night with the lid closed uses up neither. The moment of the next try is on the wall clock, checked every few seconds: once it has passed, also in sleep, the try is made. After a sleep the intervals start small again, since the network takes a moment to return.

**Waiting is not working.** Each wait moves the start of the turn's time budget forward by its length. Sub-agents of one batch wait at the same time, so the parent's budget is moved by the time during which at least one of them waited, not by the sum. A failed call reports no tokens, so the wait costs nothing.

**Stop and Try now.** Stop ends the wait as today. `chat_try_now` ends only the current interval, in the turn and in the sub-agents it started. It takes a chat id and can do nothing but bring forward a call already due.

**Who waits**

| Run | Behaviour |
|---|---|
| Chat, project chat, Code task, messenger | As above, by the person's setting. |
| Sub-agent (`delegate`) | Waits from its first call: the turn that started it has work done. Its row says so, and the parent's Stop and Try now reach it. |
| Routine, agent run | As a chat. A run that fails on its first call lost nothing and says so in its report; one with steps done waits. A routine never runs twice at once, so the next one is skipped, not piled up. Its report comes after the wait. A routine that keeps the computer awake does so during the wait, which the limit bounds. |
| Headless (`-p`, benchmarks) | Its 12 attempts (about seven minutes) as today; with work done, then up to the setting. `--time-limit` is a promise to whoever started it: waiting counts, and the wait ends before that limit, so the run reports the service's error and is not killed. |
| Titles, cards, summaries, errands | Never wait. They are not the person's work. |

**Closing Cortex.** Nothing new is stored. Every finished step is saved before the next call, and a turn is marked as unfinished when it starts. The reopened chat offers Continue. Starting by itself after a restart could spend money or change files with nobody there, so it does not.

**The setting.** `TurnLimits.outage_minutes` in the existing sealed file, 60 by default, 0 for "Do not keep trying", at most 24 hours. It is a row of its own among the advanced ones.

**The status of a service.** The engine, errands and the Test button already make every real call; each records how it ended, per provider, in memory: answered at, or since when not and the kind of failure. Settings reads it when it opens and when a call ends there. After a restart, and before any call, it says only "On". Alternatives: asking the service when Settings opens (sends something the person did not ask for) and keeping the record on disk (old news shown as current).

## Risks

- A turn can now stay open for an hour. It is visible in the chat, in Activity and in Today, and Stop works.
- A service that words a permanent refusal as trouble is asked about 15 times in an hour, at no cost.
- The clock that stops during sleep is what Linux and macOS give; on Windows it keeps running, so there a sleep counts towards the limit.

## Approval and sandbox

No new tool, file access or destination. A step approved before the wait is not asked for again, and none is approved by waiting.
