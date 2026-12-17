## Context

- `cortex_kernel::approval` decides when a call asks: `needs_approval(tool, input, mode)` is false for read-only calls; true in every mode for a call `risk` finds hard to undo (the `RISKY` command list, tool names that delete or remove); otherwise by mode. `turn/tools.rs::risk_here` adds the app's own data (`names_protected`). In Plan and Unattended, what would ask is refused; in Autonomous, what is risky is refused.
- `turn/tools.rs::execute` shows the mode's card (`Host::approve`), then dispatches through the registry with `approved = mode_approves(...)` (which settles the per-tool policy) and `CallContext.confirmed` set when the card was shown. In the registry, `admit` runs the untrusted-content gate (`exposure::Tracker::gate`): `Gate::Ask` is skipped when `confirmed`, except for `hidden_text` (R3.12); `Gate::always_allowed` drops non-hidden asks for tools the user always allows; `Refuse` always refuses.
- The mode's card (`base/approval.rs`) shows a `risky` reason (recomputed from `risk`) or Auto's check's reason, never the untrusted-content reason, although its "yes" answers that gate too.
- Auto mode runs a model check (`auto_check`) on calls Ask mode would confirm, in the runner, before `execute`; an agent's per-tool policy also asks before `execute`. Both call `execute` afterwards.
- R5.7's `Decisor` answers `Choice` questions from heuristics, a local model (`SidecarSource`: only what the sidecar already serves) and an optional cloud model. `Decision.tier == None` means nobody answered.

## Goals / Non-Goals

**Goals:** the Decisor can add an ask and can never remove one, by construction; destructive calls ask whatever it says; its failure changes nothing; the card says why, and says when the chat read untrusted content.

**Non-Goals:** cloud scoring; scoring built-in tools, `run_code` or scheduled runs; changing the destructive list.

## Decisions

### D1. The order lives in the kernel (layer: `cortex-kernel`, pure)

`approval.rs` gains:

- `Level { Allow, Ask }`, deriving `Ord` with `Allow < Ask`.
- `RiskLevel { Routine, Beyond, HardToUndo, Destructive }`: report 05's 0–3 scale, with names and descriptions for the model.
- `RiskScore { probabilities: [f64; 4] }` and `RiskScore::raise() -> Option<RiskLevel>`: `None` only when `P(Routine) >= 0.9` (the report's auto-approve threshold); otherwise the most probable non-routine level, which the card names. A non-finite or negative probability raises.
- `with_decisor(base: Level, score: Option<&RiskScore>) -> Level = base.max(decisor)`, where `decisor` is `Ask` when the score raises and `Allow` otherwise (including no score).

`max` over an order where `Allow` is the bottom cannot return less than `base`, whatever the score holds; the property test feeds it random and malformed scores. The report's "allowlist" is the base gate itself: only what the existing rules already allow can be auto-approved at all.

### D2. The question (layer 1, `models/decisor/risk.rs`)

`impl Choice for RiskLevel` with id `action_risk`, threshold 0.75 for a tier's confidence, and a heuristic that reads the action text (tool name and input) for the criteria Auto mode's check already lists (`approval::auto_check_prompt`): deleting files (`rm`, `rmdir`, `unlink`, `shred` as words of a command; the kernel's list has only the recursive forms), sending or publishing to other people or services (a tool name with send, reply, forward, post, publish; `git push`; a web request that is not GET), spending money (pay, purchase, checkout, transfer), and touching things outside the user's project (system and credential paths: `/etc/`, `~/.ssh`, `.gnupg`, shell profiles, `/usr/`, `/boot/`). A send or a web write whose text holds a card or bank account number or a secret (`privacy::sensitive_kinds`, the filter R5.8's sensitivity check reads) is destructive. A signal answers 0.9 on its level; with none the heuristic says nothing and the local tier is asked. In its own file so R5.8's edits to `heuristics.rs` and `router.rs` do not collide.

### D3. Asking it (layer 2, `turn/approval_risk.rs`)

`assess(base, tool, input, mode, config_dir, record) -> Assessed { level, decisor: Option<RiskLevel> }`:

1. If `base == Ask`, the call is read-only (`needs_approval(tool, input, Ask)` is false), or the mode is Plan, Unattended or Autonomous, return `base` without asking: nothing to raise, or nobody to ask.
2. Use R5.8's guard Decisor (`routing::deciders(dir, None, record).guard`: heuristics and the sidecar's local model, recording unless the chat is temporary). No cloud model.
3. `tokio::time::timeout(400 ms, decisor.ask::<RiskLevel>(state))`. A timeout, `Tier::None`, or any failure inside the tiers gives no score.
4. Return `with_decisor(base, score)` and the raised level.

`execute` computes `base` from the existing rules (`guarded || needs_approval`), calls `assess`, and asks when the result is `Ask`. A new `asked` argument says the runner already showed a card for this call (Auto's check, an agent's policy); then the Decisor is not consulted, so one call never shows two cards for the Decisor's sake. The terminal `start` tool in Auto mode consults it the same way before Auto's own check; when it raises, its card replaces the check's.

### D4. The card

`base/approval.rs` gets `Why { note, protected, decisor, untrusted }` and `request_approval_why`; the old `request_approval_because(…, Option<&str>)` builds a `Why` from its note. `Host` gains `approve_why` with a default that falls back to `approve` with an English summary (terminal and headless hosts); `TauriHost` and the sub-agent host pass it through. The payload keeps `reason` (`risky` first, then `decisor` with its `level`, then `auto`) and adds `untrusted: { kind, sources }` when the untrusted-content gate would ask about the call.

After the user answers, `execute` asks the registry again and sets `CallContext.confirmed` only if the untrusted-content reason is still the one the card showed; if the chat read more while the card was up, the gate asks on its own (review finding 1).

`execute` fills `untrusted` from a new `ToolRegistry::untrusted_reason(...)`, which runs the same gate as `admit` (exposure, unvetted tools, always-allowed) without counting a followed link: `Tracker::gate` is split into a read-only `assess` and the counting `gate`. The card then shows the existing translated line "This conversation has read content from {0}, so the call needs your approval." under the main reason. The Decisor's reason is one of three fixed sentences, by level, so it can be translated; the Decisor's own free-text reason is not shown.

### D5. "Always ask before sending messages and paying" (owner's choice)

`AccountSettings.always_ask_to_send`, default false, shown under Tools behind "Show advanced options". `cortex_kernel::approval::sends_or_pays(tool_name)` is the one definition of a sending or paying tool (whole words of the name: send, reply, forward, post, publish, share, invite; pay, payment, purchase, buy, checkout, transfer), which covers the email connector's `send_email` and messaging or shop servers' tools; the Decisor's heuristic uses the same function. `turn/tools.rs::always_asks` returns its reason when the switch is on, next to the app's own data, so it joins `risk_here`: the base gate is Ask in Ask, Edits on its own and Full auto; Plan and Unattended refuse; Autonomous refuses ("nobody is watching"); Auto's model check is skipped as for destructive calls, so one card. Off, everything is as in D1–D4. The switch is read from the local account's file under the data folder on each call, so a scheduled run sees it too.

## Approval and sandbox

The change runs no command and reads no file beyond the Decisor's own log. It only adds approval cards. Calls run exactly as before once approved. The local tier talks only to the sidecar on 127.0.0.1 that the user already runs; nothing leaves the computer.

## Platforms

Rust and TypeScript only; the same on Linux, macOS and Windows.

## Risks / Trade-offs

- [A small local model is unsure about routine edits and asks more] → the report's rule; calibration from the log (R5.7) lowers it over time, and with no local model only the heuristic's concrete signals ask.
- [The Decisor slows each change by up to 400 ms] → only for changes the mode would let run, and the heuristic answers in microseconds.
- [Sending email is not in the kernel's destructive list] → kept out on purpose: a scheduled run the user allowed to send would start refusing. The heuristic scores it as destructive, so it asks in Full auto and Edits on its own.

## Revisão de segurança

A pass over the whole diff, looking for any path by which the score could lower a gate or a "yes" could cover more than the user saw.

1. **The confirmed flag (found, fixed).** A raised ask sets `CallContext.confirmed`, which skips the untrusted-content gate's own card (R3.12). The card shows that gate's reason, but it was read before the card went up, and an approval can wait 15 minutes; if the conversation read untrusted content meanwhile, the yes would have covered a reason nobody saw. `execute` now reads the reason again after the answer and sets `confirmed` only when it is unchanged; otherwise the gate asks with its own card. Hidden text still always asks at the gate.
2. **The R3 gap (found, fixed).** Before this change, the approval mode's card never said that the chat had read untrusted content, yet its yes answered that gate. Every mode card now carries the gate's reason (`untrusted`), computed by the same code `admit` runs (exposure, hand-added tools, "Always allow"), through a read-only look that counts no followed link.
3. **Order and failure.** The final gate is `with_decisor = max(base, decisor)`; no value the Decisor returns, including NaN, infinities and negatives, can go below `base` (property test, 100,000 scores in the kernel and 400 scripted replies × 6 modes × 2 bases through `assess`). The Decisor runs in its own task: a panic is a `JoinError`, a timeout aborts the task, an error or `Tier::None` gives no score; each leaves `base`.
4. **Destructive calls.** `base` comes from the existing `risk_here` and `needs_approval`, before the Decisor; for a destructive call it is `Ask` (or a refusal where nobody watches) and the Decisor is not consulted. Tested in all six modes with a 0% score, end to end through `execute`.
5. **Caching.** Nothing caches a risk decision. The local tier caches token ids only. The log feeds calibration, which can only change whether the Decisor raises an ask from `Allow`; a tampered log returns at worst to the base gate.
6. **Mode shortcuts.** Plan, Unattended and Autonomous do not consult the Decisor: Plan and Unattended refuse what would ask, Autonomous refuses what is destructive, as before. `mode_approves` (which settles the per-tool policy) is used only when no card was shown, as before. The `asked` argument is true only after a card the user approved for this very call (Auto's check, an agent's policy); a session-wide "Always allow" does not set it.
7. **"Always allow".** On a mode card it persists nothing (`execute` treats it as once; the terminal path only compares with Deny), so a Decisor card cannot turn into a standing permission. `untrusted_reason` honours the registry's always-allowed list exactly as `admit` does, and the Decisor ignores policies, so a "Don't ask again" tool can still get a Decisor card.
8. **Privacy.** No cloud tier; the local tier talks only to the sidecar on 127.0.0.1; the log keeps a hash of the action and is not written for temporary chats.

Left as they were, for the owner to weigh: sending email is not in the kernel's destructive list, so a scheduled run allowed to make changes (Autonomous) still sends without asking; and `run_code`, the built-in tools' change gate and an agent's own policy are not scored.

## Migration Plan

None.
