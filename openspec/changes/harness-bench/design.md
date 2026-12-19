## Context

The Harness Leaderboard runs each harness headless, inside each task's own container, through Harbor (`harbor==0.24` there, 0.29 here), on Terminal-Bench 2.1 (87 tasks) and DeepSWE v1.1 (108 tasks), three attempts each, behind a metering proxy that counts tokens and enforces the reasoning effort. Cortex's code agent lives in the desktop app: the turn engine (`chat/turn/engine`), the Filesystem and Shell connectors, the code task's sandbox (R3.18) and the stuck guard and limits of R3.19. `cortex-desktop -p` already runs a turn with no window on `HeadlessHost`, with read tools only.

## Goals / Non-Goals

**Goals:** measure the same agent the app runs, not a copy; run it in any Linux task image; make the comparison with another harness like for like (same model, same tasks, same proxy, same machine); keep the desktop's safety exactly as it is.

**Non-Goals:** a static build; submitting to the board; fixing what the pilot finds (R13.4, R13.7).

## Decisions

**D1. One more mode of `-p`, not a new binary** (layer: `chat/cli`, the command-line modes; it calls `chat/turn` and `tools`, as `headless.rs` does). `--code <dir>` switches `-p` to `headless_code::run`, which builds a `TurnRequest` the way a code task's message does: the folder as `workdir`, Automático (`ApprovalMode::Auto`), the code tools only (`fs_read/search/write/edit`, `bash__run`, `read_tool_output`; the terminal comes with the folder), the user's standing instructions off, and 200 steps (a code task's default) unless `--max-turns`. A separate `cortex-code` binary would link the same crate and add a build target for no gain.

**D2. The safety line is who could be harmed.** On this computer the run gets a detached git worktree of the repository and a throwaway data folder (only `chat/providers.json` copied; keys stay in the keychain). The worktree is admitted as a code task's (`code::admitted` → `RootOrigin::Worktree`), so `run` goes through the task's sandbox exactly as in the app, and `HeadlessHost::approve` says no to every card: "yes to the sandbox, no to the rest". Inside a container there is nothing of the user's, and the task needs `apt-get`, services and files outside the folder: `--unattended-container` gives the file tools `/` (the run's data folder refused), a shell over `/`, and a host and registry gate that answer yes. Approval stays the engine's: the gate decides as always and only the answer differs.

**D3. The container check.** The flag is refused unless `/.dockerenv` or `/run/.containerenv` exists. Both are created by the runtime (Docker, Podman) at the container's root; creating them on a desktop takes root. An environment variable would be trivial to set by mistake, so it is not accepted. The check is a function of the root path, tested with temporary roots.

**D4. The report counts what the engine did.** Steps come from the turn's `ToolStart`/`ToolEnd` events (as `-p`'s export), usage from the last `Usage` event (input, output, cached, cost), model calls from the assistant messages kept. The stuck guard's nudges and stop are found by replaying the kernel's own `StuckGuard` over the steps, with the nudge text (`NUDGE_MARK`, now public) cut from each result, so the count cannot drift from the engine's rule. A model the catalog does not price costs 0; `--prices in,cached,out` prices it, as the board prices tokens.

**D5. A bundle instead of a static build.** The app links WebKitGTK and GTK; a musl build is out of reach. `bundle.sh` copies the binary (debug symbols stripped), every library `ldd` lists, the glibc loader and a CA file into one folder, and a launcher runs `ld-linux --library-path lib bin/cortex-desktop`. Programs the agent starts keep the container's own libraries, because the path is given to the loader, not through `LD_LIBRARY_PATH`. The bundle is about 570 MB, uploaded once per trial by Harbor. `-p` runs before Tauri builds a window, so no display is needed; the keychain is missing in a container and the app says so and goes on.

**D6. Chat Completions for the benchmark.** The owner's gateway serves GLM-5.3-Flash on the Responses API with a fault: it turns earlier reasoning into a field its own validation then refuses (422). Cortex's `openai` provider uses the Responses API; its `llamacpp` provider is plain OpenAI-compatible Chat Completions, as Pi, Oppi and the board use. The adapter runs Cortex on `llamacpp/<model>` pointed at the meter. The agent and its tools are the same; only the wire format differs.

**D7. A meter, like the board's.** `meter.py` (standard library only) sits between every harness and the gateway at `<base>/t/<trial>/v1`. It records each call's tokens by trial, prices them at the board's table (GLM-5.3-Flash: 0.15 / 0.03 / 0.50 USD per million input / cached / output), sets the same `reasoning_effort` on every call, refuses calls once the run's spend reaches its budget, and keeps the real key on the host (the containers get a placeholder). It also hides three gateway differences that would break one harness and not another: list `content` with thinking parts (becomes `content` + `reasoning_content`), `reasoning_content` on earlier assistant turns (dropped), and request fields the gateway refuses (`store`…). The same fixes apply to every harness.

**D8. The reference is the board's own code.** Oppi's repository ships `oppi_harbor:Oppi` (Harbor's Pi adapter, Pi 1.2.0 from the board's lockfile, plus the extension). `cortex_harbor.MeteredOppi` subclasses it only to put the trial tag in its endpoint. Oppi has no licence, so it is cloned outside the repository and run, never copied.

**D9. Network.** The headless run reaches the network only through the model connection every chat uses (`connect_model`), which the egress gate and `check-network.py` already cover; the meter and Harbor are developer tools outside the app, like `e2e/`.

## Risks / Trade-offs

- A pilot of 10 + 10 tasks with one attempt has a wide error bar; the document says so and gives the per-task pass rates of the board's harnesses on the same tasks.
- The gateway's GLM-5.3-Flash may not be the board's weights or quantization (the board admits providers after an equivalence test).
- DeepSWE runs offline behind Harbor's egress sidecar, which needs nftables in rootless Podman; if it fails here, the pilot runs Terminal-Bench only and says so.

## Migration Plan

None: a new command-line mode and developer files.
