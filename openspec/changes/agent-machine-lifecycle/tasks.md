# Tasks: agent-machine-lifecycle

## 1. The manager

- [x] 1.1 `toolkit/machines/mod.rs`: `MachineConfig`, `MachineState`, `Machines` state part (D3, D5)
- [x] 1.2 `toolkit/machines/lifecycle.rs`: names, labels, `create_args`, list parsing, status, create, start with the limit, stop, destroy (D1–D4)
- [x] 1.3 `image.rs`: `Runner::output` and removal of old tags after a build (D7)
- [x] 1.4 Tests with a fake runner: the command lines of create, start, stop and destroy; network off by default and on when set; labels; the limit of 2 and the refused ids; recovering state from labels after a restart; a container without the label is left alone; old tags removed

## 2. The agent

- [x] 2.1 `Agent.machine`; `save` keeps it; `automation/agents/machine.rs` with create, start (names in the refusal), stop, destroy, status, network; deleting an agent destroys its machine, and `manage_agents` will not remove an agent with one (D6)
- [x] 2.2 Tests: the editor's save keeps `machine`; deleting the agent destroys the machine (fake runner); refusal names
- [x] 2.3 Commands in `agents_commands.rs` (D8); `chat_delete_agent` async; generated commands and types

## 3. The window

- [x] 3.1 `pages/agent-machine.ts`: the Machine section with state, actions, build progress, network option and warning; the refusal sentence (tested); CSS on tokens
- [x] 3.2 The delete confirmation says the machine goes too
- [x] 3.3 Strings in pt (tu), es, fr, de, ar; `npm run check:i18n`

## 4. Real run

- [x] 4.1 In the app on an own Xvnc/Xvfb with a fresh HOME: create an agent, create and start its machine on the host's Podman, see it running, refusal of a third, stop, destroy; screenshots; remove every test container and volume; keep the R6.2 image; log host changes

## 5. Checks

- [ ] 5.1 CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, `bash scripts/openspec.sh validate agent-machine-lifecycle --strict`
