## 1. The list

- [x] 1.1 Build the list from `task_shell::SYSTEM` in `sandbox/mounts.rs` and use it for runs and for the bubblewrap check.
- [x] 1.2 Refuse the run when the list cannot be made.

## 2. Tests

- [x] 2.1 Layouts of Fedora Atomic, Debian and Ubuntu, NixOS, Homebrew, pyenv, nvm, uv and virtual environments.
- [x] 2.2 Real runs: the run's own folder, the system files, Python, Node.js, pip and npm in an agent's environment, fonts, certificates and name servers.

## 3. Checks

- [x] 3.1 Run the checks in CONTRIBUTING.md under "Before you push" and the journeys that run code.

  Passed on Linux on 2026-12-23 at 852a07f28: the full local checks (2820 Rust tests, 21
  ignored) and the 23 journeys of `run.sh ci`.
