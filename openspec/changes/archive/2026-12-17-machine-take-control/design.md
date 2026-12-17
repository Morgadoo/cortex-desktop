## Context

R6.5 shows the agent's machine live through a token-protected WebSocket on `127.0.0.1` (`toolkit/machines/stream.rs`) whose bridge drops every input message (`cortex-machines/src/rfb.rs`). R6.4 runs the agent's `computer` calls inside its machine through `podman exec xdotool` (`toolkit/machines/screen.rs`), and marks a call irreversible when the model says so or its intent names a send, submit or pay (`cortex_kernel::approval::machine_outbound`); those calls ask in every mode. Report 07 §6.5 asks that the person's input win, that Esc twice stop the agent, that a 3–5 s review pause precede irreversible actions, and that the panel mark where the agent will click.

## Goals / Non-Goals

**Goals:** the person can take the machine, give it back, or pause the agent; the person's input reaches the machine only while they hold it, decided in the backend; the agent never acts while the person holds the machine or while it is paused; irreversible actions wait a cancellable countdown with their target marked; clicks are marked.

**Non-Goals:** clipboard; killing an in-flight command inside the machine; frames for the model; the panel inside the chat.

## Decisions

### D1. The rules are pure, in `cortex-machines/src/policy.rs` (layer 0 crate)
`Control` is `Agent` (default), `Person` or `Paused`. `next(now, change, acting)` is the only transition function:

| now \ change | Take | GiveBack | Pause | Resume | PersonInput | EscTwice | StreamEnded | MachineStopped |
|---|---|---|---|---|---|---|---|---|
| Agent | Person | Agent | Paused | Agent | Paused if acting | Paused if acting | Agent | Agent |
| Person | Person | Agent | Person | Person | Person | Person | Paused | Agent |
| Paused | Person | Paused | Paused | Agent | Paused | Paused | Paused | Agent |

- Pausing never takes the machine from the person (the agent already waits); Esc twice inside the machine while the person holds it reaches the machine and changes nothing.
- "Acting" (`acting(since_last_action, busy)`) means an action of the agent is waiting, counting down or ran in the last 15 s. Person input or Esc twice while the agent is idle changes nothing: Esc closes dialogs all over the app, and a stray Esc pair must not leave idle agents paused.
- When the stream ends while the person holds the machine, it becomes **Paused**, not Agent: the person may have closed the panel by mistake, and the agent must not resume behind their back.
- `forwards_input(c)` is true only for `Person`; `agent_may_act(c)` only for `Agent`.
- Timing: `review_pause(setting)` is 4 s by default, clamped to 3–5 s; a click mark shows for 1.2 s; an agent's action waits at most 10 minutes for the machine before it gives up with a sentence for the model.

### D2. The person's input path (`rfb.rs`, `stream.rs`)
`rfb::ViewOnly` becomes `rfb::Filter` with `feed(bytes, forward_input) -> Fed { out, input }`. With `forward_input` false it is R6.5's filter, byte for byte. With it true, KeyEvent (4) and PointerEvent (5) are forwarded too; clipboard (6), XVP (250), SetDesktopSize (251) and QEMU keys (255) stay dropped, and the input extensions stay removed from SetEncodings. `input` says that a key, a button or a wheel was seen (a bare pointer move is not input: noVNC sends one whenever the mouse crosses the screen). The filter remembers the keys and buttons it forwarded; `release()` gives the KeyEvent ups and a button-less PointerEvent that let them go, so giving the machine back never leaves a key or button held inside it.

The bridge's pump subscribes to the agent's state (D3): each viewer message is fed with `forward_input = policy::forwards_input(state)`, read from the backend's state at that moment. Input seen while the agent holds the machine is dropped and reported (`PersonInput`), which pauses an acting agent. When the state leaves `Person`, the pump writes `release()` to the machine. When the stream ends, `StreamEnded` is applied.

The window's viewer (noVNC) therefore runs with `viewOnly = false` always, so its clicks reach the bridge and can pause the agent; whether they reach the machine is the bridge's decision only. It takes keyboard focus on click only while the person holds the machine.

### D3. The state while the app runs (`toolkit/machines/control.rs`, layer 1)
`Controls`, kept in `Machines` next to the streams (no new static): per agent a `watch` channel of `{ control, taken (how many times the person took it), countdown, last action, busy }`. Its methods apply `policy::next`, publish `chat://machine-control` events (`ControlEvent::State | Mark | Countdown | CountdownEnd`) on a broadcast channel, and a forwarder to the window is started the first time a command or a turn has the app handle (`forward_to`). The life cycle's `stop` and `destroy` apply `MachineStopped` (and end the stream as before).

Commands, thin, in `agents_commands.rs`:
- `chat_agent_machine_control(id, request?) -> Control` with `take | giveBack | pause | resume | cancel` (cancel the current countdown), or none to read.
- `chat_agent_machines_pause() -> Vec<String>`: Esc twice; applies `EscTwice` to every agent and returns those it paused.

### D4. The agent waits (`screen.rs`)
`screen::run` (every `computer` call on the agent's machine but `start_machine`):
1. Waits until `agent_may_act` (at most 10 minutes). If the person held the machine meanwhile, the action is **not run** and the model gets one line: "The user took control of your machine and has given it back; nothing was done. The screen may have changed: take a screenshot before you act." Old coordinates would land on a changed screen. After a pause without the person's hands, the action runs: the screen is as the agent left it. A timeout returns "… stop and wait for the user's message."
2. Marks the target of a pointed action (`Mark`, machine pixels).
3. If the action is irreversible (`machine_outbound`), counts down `review_pause` seconds (`Countdown` with the point); "Cancelar" or a change of control during it means the action is not run and the model is told the user cancelled it (or stopped it).
4. Runs it. If the person took the machine while it ran, the model is told so in one line after the result.

The countdown follows the approval card that R6.4 shows for these actions: the card approves the step, the countdown shows exactly where it lands and leaves a last moment to stop it. In Unattended mode the call is refused before (unchanged).

### D5. The window
- `agent-screen.ts`: a control bar under the screen with the state ("The agent has the machine", "You have the machine", "The agent is paused") and the buttons that fit it: "Take control" and "Pause" / "Give back" / "Take control" and "Resume". "Take control" opens the screen first when it is hidden. The bar follows `chat://machine-control`. Marks are circles drawn over the noVNC canvas at the machine point (the canvas's `width` is the machine's width; its box gives the scale). A countdown draws a ring at the target and "Irreversible action in {0} s" with "Cancel" over the screen.
- `machine-control.ts` (app-wide, started once with the app): Esc twice within 600 ms (`escTwice`, pure, tested) calls `chat_agent_machines_pause` and toasts how many agents were paused; a countdown for an agent whose screen is not shown appears as a bar at the bottom of the window with "Cancel".
- Owner rule (a doubt becomes a default plus a setting): the countdown's length. Default 4 s; "Pause before irreversible actions" (3, 4 or 5 s) under "Mostrar opções avançadas" in Settings → Permissions → Computer use, stored as `ComputerSettings.reviewPause`. Clipboard was considered for a setting and left out: it is a second path out of the machine, and typing covers logins.

## Approval and sandboxing

Nothing here widens what the agent may do: it only makes the agent wait or not act. The person's input path opens only with (a) the R6.5 session token and Origin check for the WebSocket and (b) the backend state `Person`, set only by the `take` command from the window. The machine keeps its sandbox (no network by default, no capabilities, no host folders). Irreversible actions still ask (R6.4) and now also wait the countdown.

## Security review

Reviewed on the branch's diff with the `/security-review` criteria (authorization, injection, exposure, input validation, races, resource use).

- **The input path needs the token and control mode.** The WebSocket is R6.5's: one connection, its token, the app's Origin. The forwarding decision is read per message from `Controls`, which only `chat_agent_machine_control(take)` sets to `Person`; nothing in the RFB stream can change it except towards pausing (person input). Tested: input in `Agent` and `Paused` never reaches the machine; in `Person` it does; after `GiveBack` it stops at once and held keys are released.
- **Nothing from the machine reaches the host.** The machine→window direction is unchanged (pixels and cursor to noVNC); clipboard both ways stays dropped (ClientCutText is dropped in every mode; extended clipboard never negotiated); no file or text crosses. The countdown and marks carry only coordinates and a number, never page or model text, so nothing the model or a page writes reaches the window here.
- **A malicious page cannot take control.** Model output and page content never reach the command (the model has no tool for it; the window calls it on a click).
- **Races.** A `take` during the agent's action: the in-flight command finishes (D4), both may act for that moment; the next action waits. Release-on-give-back runs in the pump, which serializes writes to the machine.
- **Esc twice cannot be used to keep an agent paused silently**: only acting agents are paused, and a toast says so.
- **Resource use.** Waiting is bounded (10 min); events go through a bounded broadcast channel (a slow window drops old events, never blocks the agent).
- **Audit.** Every change of who holds the machine (take control, give back, pause, resume, pause on input, on Esc, on screen closed, machine stopped) goes to the R6.11 activity log through `chat/storage/audit` from the one event forwarder, with the agent id and the new state only, no screen content.
- **Held across a pause.** The person's hold counts from the agent's last action, not from when its next action starts waiting, so an action approved while the person held the machine and then resumed after a pause looks again instead of running blind (found in the real run; regression test).
- **Accepted:** the window can call `take` for any agent id (one window, every agent is the person's); the id is validated before it is used.

## Real run

Done on 2026-12-17 on the host's rootless Podman (image `localhost/cortex-desktop:98bb7e109bdf`), on a private Xvfb `:166` with a fresh HOME, one agent "Preenche Forms" filling a local HTML form in Chromium in its machine, Claude Sonnet 5.5.

- **Take control and type:** "Assumir controlo" showed "Tens o controlo da máquina. O agente espera."; clicks and keys from the panel reached Chromium in the machine and filled the form. With the agent holding it, the same input did not reach the machine.
- **Give back and continue:** taken while the agent was working, its next action waited; after "Devolver" it looked again and went on, and told the person someone else had acted.
- **Marks:** each click showed a ring at its target on the screen panel.
- **Countdown:** before the approved submit, the bar read "Ação irreversível dentro de 3 segundos" with Cancelar; left alone, it submitted and the page confirmed. A second time, Cancelar stopped it and the agent said it had not submitted because the person cancelled.
- **Esc twice:** pressed in the chat while the agent clicked, the toast read "1 agente em pausa." and the agent page showed it paused; "Retomar" gave it back.
- **Activity log:** `pause_on_esc`, `resume`, `take_control`, `give_back` entries appear in Settings, Activity log, with the agent id.
- **Found and fixed:** the hold was counted from when the action began waiting, so an action approved while the person held the machine, then paused by leaving the page and resumed, ran without looking again. Fixed by counting from the agent's last action, with a test.
- **Changed after the run:** the countdown bar moved to the top of the window (it covered the composer) and the setting became a select (three stacked buttons did not fit); the setting is now found by searching "irreversible".
- **Test-tool note:** `xdotool type` into the noVNC canvas on Xvfb dropped spaces and colons; `xdotool key` sent them. Not a product issue.
- Screenshots kept outside the repo. The machine was destroyed from the app; no container or volume remains; the image stays.

## Platforms

Linux only for machines (Podman, R6.1); on macOS and Windows no agent has a machine, so no panel or countdown appears; the Esc-twice listener there pauses nothing. The code is platform-neutral.

## Risks / Trade-offs

- An in-flight `xdotool` command is not interrupted → it is short (a click, a key); a long `type` can overlap with the person's first keys. Killing it would need a process kill inside the container.
- Two countdown places (panel overlay and app bar) → exactly one shows: the bar only when that agent's screen is not visible.
- Stopping the stream while holding the machine pauses the agent → the bar says "The agent is paused" with "Resume" on the agent's page.

## Follow-ups

- The review pause depends on `machine_outbound`, whose `irreversible` hint comes from the model: an action the model does not mark gets no countdown.
- The agent's icon renders as an empty square on the agent page.
- A run's transcript seems to repeat after a pause and resume; not yet reproduced or traced.
