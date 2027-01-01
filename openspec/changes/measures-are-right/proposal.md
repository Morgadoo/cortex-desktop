## Why

The owner asked on 2027-01-01 to be able to measure how Cortex works before version 1: which tools are used most, how long they take, tokens and models, so that the person and an agent can find what could be better. Cortex already records this in `chat/traces.db`, but some numbers are wrong and the window shows none of them:

- The time of a tool includes the time its approval card waited for the person.
- A model call that is tried again includes the failed attempts and the waits before it.
- A question to the person, a stopped tool call and a stopped model call leave no record.
- Nothing is ever deleted, and a chat deleted for good keeps its id there.
- Recording one tool call waits for the disk four times.

Roadmap phase: R13 (reliability). Source: the owner's request of 2027-01-01, on top of phase 5 (Traces) of `docs/agent-kernel-plan.md`.

## What Changes

**O1a, `feat/measures-are-right`, and O1b, stacked on it**

- A tool call keeps apart how long it ran and how long it waited for the person. A request has its own totals, in which no moment counts twice.
- Each attempt of a model call has its own record, with the wait before it, the time to its first piece and the cache tokens.
- Recorded where it is certain: size of the result, how the call ended, where it ran. What is not known is stored as not known.
- The built-ins give the median and the 95th percentile beside the average.
- Detail stays 35 days. Older days become totals by day, tool and model, kept 366 days, with a limit on the names of a day.
- When a chat is gone for good, its numbers stay and nothing in them leads to it.
- One write for each call, which does not wait for the disk.

**O2, `feat/performance-page`**

- A page "Performance" takes the place of the dialog "Usage this month": where the time went, tools, models, what failed, and one request step by step, for 7 or 30 days.
- The month's cost in the sidebar and in Settings comes from the same measure as the page.

## Capabilities

### New Capabilities
- `performance/usage-measures`: what is measured, what each number means, how long it stays and what is never stored.
- `performance/usage-page`: the page.

### Modified Capabilities
- `shell/home-and-footer`: where the month's cost comes from.

## Impact

`cortex-traces`, `cortex-tools` (the clock of a call), the turn engine, the local API, four built-ins, one page, the footer, one row of Settings, five translations. Linux, macOS and Windows alike. No new dependency, no network call, no telemetry.

## Out of scope

Suggestions for improvement, findings such as a search without a folder, and export by OpenTelemetry. How an external coding agent (Claude Code, Codex, ACP) spends its time: only its whole time and what it reports are known. Calls made by mini apps and by interfaces of MCP servers. The zip of a month comes after O2, before version 1 (design, decision 8).
