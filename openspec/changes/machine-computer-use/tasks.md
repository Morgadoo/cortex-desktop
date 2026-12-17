# Tasks: machine-computer-use

## 1. Kernel and gate

- [x] 1.1 `cortex-kernel/src/approval.rs`: `Effects`, `needs_approval_in`, `machine_outbound` (D3), with tests over every mode
- [x] 1.2 `cortex-tools/src/exposure.rs`: connector `machine` is web content that can send (D4), with the exposure test

## 2. The machine's screen

- [x] 2.1 `computer.rs`: `xdotool_plan` shared by host and machine; `Target`; the machine's tool definition (D1, D2)
- [x] 2.2 `machines/image.rs`: `Runner::bytes`; `machines/screen.rs`: `MachineScreen`, `screen_for`, `run`, `start_machine` (D1, D2)
- [x] 2.3 Tests with the fake runner: the `podman exec` command lines; a stopped or unreachable machine never reaches the host; text stays one argv item

## 3. The turn

- [x] 3.1 `turn_parts.rs` offers `computer` to an agent with a machine; `runner.rs` passes the target; `tools.rs` dispatches by target and approves with its effects (D2, D3)
- [x] 3.2 Tests: the target of an agent with and without a machine; approvals inside the machine per mode

## 4. The image

- [x] 4.1 `start-desktop.sh`: the trap (D5); check `podman stop` exits 0; rebuild the tag and remove the old one

## 5. Real run

- [x] 5.1 On host Podman, an agent with a machine (no network) fills and submits a local form page with `computer` on claude-haiku-5-5 or claude-sonnet-5-5; screenshots of the machine and of the untouched own Xvfb; remove the test containers and volumes; log host changes

## 6. Checks

- [ ] 6.1 CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, `bash scripts/openspec.sh validate machine-computer-use --strict`
