## Why

Roadmap phase **R6 (Agentes)**, package R6.6, from the canonical vision §5 ("Ecrã ao vivo e 'Assumir controlo'"; "o rato do utilizador tem prioridade, Esc duas vezes para parar, pausa de 3 a 5 s antes de ações irreversíveis, marcar onde vai clicar") and report 07 §6.4–§6.5 ("Prioridade ao utilizador", "Pausa de revisão", "Anotações"). Goal point 5: each agent's machine is one the person "vê ao vivo e pode assumir". Since R6.5 the person watches the machine, but cannot step in: a login, a captcha or a wrong turn needs the person's hands, and an irreversible click happens with no last look.

## What Changes

- **Who holds the machine** is a server-side state per agent, decided by pure rules in `cortex-machines/src/policy.rs`: the agent (default), the person, or paused (nobody acts).
- **"Assumir controlo"** in the live screen panel gives the person the machine: the bridge forwards the person's keys and pointer to the machine **only while the person holds control** (checked per message in the bridge, never trusted from the window). The agent's actions wait meanwhile. **"Devolver"** gives it back; the agent's waiting action is not run and the model is told in one line that the person took over, so it looks again before acting.
- **"Pausar"** stops the agent (its actions wait) without giving the person input; **"Retomar"** lets it continue.
- **The person has priority:** a click, scroll or key on the screen while the agent acts pauses it. **Esc pressed twice** anywhere in the app pauses every agent that is acting.
- **Review pause before irreversible actions** (R6.4's `irreversible` and intent rule): a 4 s countdown with "Cancelar" over the live screen (or as a bar when the screen is not shown), with the target point marked. The length is an advanced setting (3–5 s).
- **Click marks:** every click on the machine is marked briefly on the live screen just before it happens.
- New strings in five languages; CSS on tokens.

## Capabilities

### New Capabilities

- `agents/machine-take-control`: who holds the agent's machine, the person's input path, pausing, Esc twice, the review pause and the click marks.

### Modified Capabilities

None. (`agents/machine-live-screen` is still a change, not yet archived; its "The panel is view only" requirement keeps holding while the agent holds the machine, which this change states in its own spec.)

## Impact

- New `src-tauri/crates/cortex-machines/src/policy.rs` (pure, layer 0 crate); `rfb.rs`'s filter gains a control mode and releases held keys and buttons when control ends.
- New `src-tauri/src/chat/toolkit/machines/control.rs` (layer 1): the per-agent state in `Machines` (no new static), waiting, countdown, events `chat://machine-control`. `stream.rs` reads it per message; `screen.rs` waits on it; the life cycle resets it.
- Two commands in `agents_commands.rs`; `ComputerSettings` gains `reviewPause`.
- Webview: `agent-screen.ts` (control bar, marks, countdown overlay), a new app-wide `machine-control.ts` (Esc twice, the countdown bar), tests; CSS on tokens.
- No network call; nothing new listens.

## Out of scope

- The clipboard between the person's computer and the machine, both ways (stays dropped; a later package with its own review).
- Interrupting a single in-flight command inside the machine (a running `xdotool type` finishes; the next action waits).
- Frames from the bridge for the model, the "stable screen" wait, replay of annotations (report 07 §6.5, F2).
- The panel inside the chat in Agentes mode (the agent's page holds it; the countdown bar shows anywhere).
- Audit entries for take, give back and pause: R6.11 (`audit-log`) is not merged; left as a task.
- Windows and macOS: machines need Podman on Linux (R6.1); the rules and the window code are platform-neutral.
