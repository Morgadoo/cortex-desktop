# Tasks: machine-disk-snapshots

## 1. Rules (pure, `cortex-machines`)

- [x] 1.1 `snapshots.rs`: names and labels, the trigger and the automatic setting, the person's name cleaned, reading Podman's volume list (home and points), the next number, retention, whether a moment makes a point, the space rule (D3, D6, D7)
- [x] 1.2 Tests: naming and labels; the list ignores volumes without the labels or with a name that disagrees; retention keeps the last `keep` automatic points, never a manual one, never the protected one; each setting against each moment and network mode; the space rule at its edges

## 2. The machine (`toolkit/machines/`)

- [x] 2.1 `MachineConfig.restore` (`auto`, `keep`); `Machines` remembers the chats that already got their point
- [x] 2.2 `snapshots.rs`: the command lines; `points`, `create_point` (pause, shared copy, fallback, unpause, cleanup on failure), `restore` (stop, save current, swap the home, who holds the machine), `delete_point`, `prune` (D4, D5)
- [x] 2.3 `control.rs`: what a restore does to who holds the machine (look again, paused if acting); pause around a manual point
- [x] 2.4 The fake Podman keeps volumes with labels and content and answers `unshare`, `pause`, `unpause`
- [x] 2.5 Tests with the fake: command lines; a point is labelled and holds the home; a running machine is paused and unpaused, also when the copy fails; the fallback copy and its space check; low space refuses and leaves nothing; restore saves the current state first and brings the point back; restore leaves an acting agent paused; delete touches only the agent's labelled point; destroy removes the points

## 3. The agent's side and commands

- [x] 3.1 `automation/agents/restore_points.rs`: list, create, restore (then start again and prune), delete, settings, the automatic moments, the audit entries (D6, D8)
- [x] 3.2 `on_machine.rs` asks for the point before a chat's first action; `chat_agent_machine_control` makes it before giving back
- [x] 3.3 Commands; regenerate commands and types
- [x] 3.4 Tests: the audit entries for create, restore, delete and a pruned point; the automatic moments by setting; a failed automatic point does not block; retention after automatic points

## 4. The window

- [x] 4.1 `agent-machine-points-model.ts` (labels, sentences, totals, the settings' options) with tests
- [x] 4.2 `agent-machine-points.ts`: list, create, go back with undo, delete, advanced settings; the destroy confirmation counts the points; CSS on tokens
- [x] 4.3 Strings in five languages ("tu" in pt, plural forms)

## 5. Verification

- [x] 5.1 Real run on the host's rootless Podman in the app: create a machine, write a file, create a point, break it, go back, undo; screenshots; remove what was made by name; log the host changes
- [x] 5.2 The checks in CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check`, `scripts/openspec.sh validate machine-disk-snapshots --strict`
