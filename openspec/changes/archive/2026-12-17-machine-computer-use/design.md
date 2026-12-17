## Context

R6.1 put the screen behind `trait Screen` (`toolkit/computer.rs`) with one implementation, `HostScreen`. R6.2 built the image `localhost/cortex-desktop:<hash>` (Xvnc on `:1`, openbox, Chromium, xdotool, ImageMagick; `DISPLAY=:1` and `USER agent` in the image). R6.3 gave each agent a machine: container `cortex-agent-<id>` labelled `cortex.machine.agent=<id>`, found by label, run through `machines::image::Runner` (Podman's command line), no network by default. Report 07 §6.1 says `computer` gets a target: the person's screen (off by default) or the agent's machine (the default when it exists); §6.6 lists the approvals; §8 makes the machine's screen untrusted.

## Goals / Non-Goals

**Goals:** an agent with a machine sees and drives only its machine; fewer approvals inside it, except for actions that send, submit or pay; what it sees there counts as untrusted; the image stops cleanly.

**Non-Goals:** live view, take control and the review pause (R6.5, R6.6), browser/terminal/code tools inside the machine and the proxy (F3), Docker (F2).

## Decisions

### D1. `MachineScreen` (`toolkit/machines/screen.rs`, layer 1)
`MachineScreen { runner: &dyn Runner, id: String }` implements `Screen`, where `id` is the container id from the labelled list (R6.3 D1: never a bare name).
- `capture`: `podman exec <id> import -window root png:-`, read as raw bytes. `Runner` gains `bytes(args) -> Result<Vec<u8>, ChatError>` (default: `output` as bytes, which fakes use; `Podman` reads stdout untouched).
- `act`: the X11 command lines the host already uses, moved into one pure function `computer::xdotool_plan(action, at, input) -> Vec<Vec<String>>`, each run as `podman exec <id> xdotool …`. Text and keys are argv items after `--`; no shell anywhere.
- `active_window`: `podman exec <id> xdotool getactivewindow getwindowname`, so the per-app rules (Settings → Permissions → Computer use) apply inside the machine too: a blocked "bank" stays blocked in its Chromium.
- Every exec has a 30 s limit; the image's `ENV DISPLAY=:1` and `USER agent` make it act as the screen's user.

### D2. Dispatch by target (`computer.rs`, `turn/tools.rs`, `turn/engine/{runner,turn_parts}.rs`)
`computer::Target { Host, Machine { agent } }`. The turn's runner derives it from its agent: `Machine` when `Agent.machine` is set, otherwise `Host`. It goes with every call into `tools::execute`; `execute_from_frame` (mini apps) stays `Host`, as today.
- Offer: `computer` is offered when computer use is on **or** the agent has a machine. For an agent with a machine it is added after the agent's tool list is applied: giving an agent a machine gives it the machine's screen, even when its list (often written before it had one, e.g. by the creation wizard's draft) does not name `computer`; the composer's Tools menu can still turn it off. Found in the real run: the wizard's draft lists tools, and the agent never saw `computer`. for a machine the definition says it is the agent's own sandboxed desktop, adds `start_machine` to the actions and requires `intent` (D3).
- Run: `Host` → `computer::run` (unchanged). `Machine` → `machines::screen::run`: list the labelled machines; the agent's running → `computer::run_on(&MachineScreen …)`; stopped or missing → the call fails with "This agent's machine is not running, so nothing was done. Tell the user in one sentence and offer to start it; if they agree, call computer with action start_machine."; Podman unreachable → "This agent's machine cannot be reached (Podman is not available), so nothing was done." `start_machine` runs R6.3's `agents::machine::start` (the limit of two applies; a refusal names who runs).
- There is no code path from `Target::Machine` to `HostScreen`: `screen_for` returns `MachineScreen` or an error, and the test asserts every Podman call is an `exec` on the machine's id.

### D3. `Effects::InsideMachine` (`cortex-kernel/src/approval.rs`)
`enum Effects { Host, InsideMachine }` and `needs_approval_in(tool, input, mode, effects)`; `needs_approval` is `needs_approval_in(…, Effects::Host)`, unchanged. Inside the machine:
- reads (a screenshot) → no card, as on the host;
- `risk()` (smart-approve's patterns, e.g. typing `rm -rf`) → asks in every mode, as on the host;
- `machine_outbound(input)`: the action's `irreversible: true`, or its `intent` matched as words against R5.9's `SENDS` and `PAYS` lists plus `submit` and `order` → asks in every mode; refused in Unattended (needs approval) and Autonomous (`risk_here` includes it). The tool asks for the intent in English and for `irreversible` on anything that submits, sends, posts, publishes, buys or pays. Found in the real run: with only the word list, Sonnet wrote its intents in Portuguese ("submeter o formulário") and the submit ran without a card; the boolean does not depend on the language;
- a non-read action without an `intent` (other than `start_machine`) → asks, as on the host (fail-safe: a model that does not say what it does gets no discount);
- Plan → refused, as every change;
- anything else → runs without a card in Ask, Accept edits, Auto, Unattended and Autonomous. Auto's quick model check is skipped for it, since Ask would not have asked.
The Decisor (R5) is still consulted for every call that Ask mode would confirm on the host (`approval_risk::consulted` keeps the host rule on purpose) and can only add a card; an agent's "ask first" list (`ask_tools`) still asks before `computer`. That per-agent list is the setting for whoever wants every machine click confirmed (owner rule: default plus a setting); no new setting is added.
The words and the flag come from the model, which may have read an injected page: they are hints that add cards, never a guarantee. The real limits are the sandbox (no network by default, no host folders) and D4.

### D4. The machine's screen is untrusted (`cortex-tools/src/exposure.rs`)
Machine calls meet the registry's gate as connector `machine` (`computer::MACHINE_GATE`), tool `computer`. `exposure_of("machine", _)` is `web` (untrusted, not private: the machine holds none of the person's data); `sends_data("machine", _)` is true for every non-read action (a click can submit a form). So after a screenshot of the machine, file writes on the host ask (untrusted alone), and outbound host tools ask once private data was also read, as after a web page; in scheduled runs they are refused. A user's "Always allow" for `computer` on the host does not carry over to the machine (a different connector id).

### D5. The image stops cleanly (`assets/desktop/start-desktop.sh`)
Measured in R6.3: `podman stop` ends the container with 139. The script is PID 1 with `trap 'kill 0' TERM INT`; `kill 0` signals the script's own group, the script included, so the trap re-enters itself until the shell crashes. The trap becomes `trap "" TERM INT; kill 0; wait; exit 0`: it ignores further signals, stops its children, waits for them and exits 0. The recipe's hash changes, so the tag changes: `localhost/cortex-desktop:98bb7e109bdf` replaces `0744e949165e` (built with `machine_image_builds_for_real`, which removed the old tag, R6.3 D7). Checked: `podman stop` on the old image exits 139; the same container with the new script exits 0 in under a second.

## Approval and sandboxing

The model acts only through `podman exec` on its own agent's labelled container: rootless, no capabilities, no new privileges, no network unless the person turned it on, no host folder. Each command is a fixed argv. Actions run without a card only inside that sandbox, and only when the model's `intent` names nothing outbound; everything the machine shows raises the untrusted-content gate for host tools.

## Platforms

Linux only for machines (Podman, R6.1). On macOS and Windows `workbench::podman()` is `None`, so an agent can never be given a machine there; if one were set, its calls fail with "cannot be reached", never reaching the person's screen.

## Risks / Trade-offs

- A model can describe a submit as "click the blue button" and skip the card → the machine has no network by default; with network on, the Decisor and the untrusted gate remain; F3's proxy and action check are the real fix.
- Exec per action costs about 100 ms and a `ps` per call → acceptable next to a 700 ms settle wait.

## Follow-ups

- The `irreversible` flag and the intent words come from the model, so a model that leaves them out skips the card; only the sandbox and F3's proxy close that.
- The approval card's reasons ("asks even in the current mode") come from the kernel in English, as in R5.9; they need translating.
- The card for an agent's `computer` call reads "Permitir Computer to use Computer?": the agent's and the tool's names are both "Computer" and the sentence mixes languages.
