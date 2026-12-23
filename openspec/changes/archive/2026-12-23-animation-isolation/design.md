# Design

## Context

`run_code` decides with `sandbox::code_gate`, from the approval mode, whether the run is isolated, the user's "Always allow" and whether the run can pause for an answer. Its sandbox is a Podman workbench or bubblewrap. HyperFrames serves the page on a loopback port of its own, opens it in a headless Chrome and encodes the frames with FFmpeg. ManimGX is a Python program the user installs.

## Decisions

**One gate.** The approval in `Runner::run_code` moves, unchanged, to `Runner::confirm_code` (`turn/engine/runner/code.rs`, turn layer), and both tools call it. A second policy could drift from the first.

**Refuse before asking.** The arguments, and whether Privado allows the call, are checked before the card, so nobody approves something that cannot run. Privado is checked again after the answer, since it may have changed while the card waited.

**bubblewrap only.** The workbench image has no renderer. Where bubblewrap is missing the render counts as not isolated, even if Podman exists: it asks every time and is refused when nobody can answer. `sandbox/render.rs` (toolkit layer) builds the command from the allow-list that already confines a code task's shell (`task_shell::bwrap_args`): no network namespace shared, system folders read-only, an empty home, all capabilities dropped. It adds the animation's folder, a private scratch folder and the renderer's files, one by one. The environment is built from nothing, so no key or session address passes.

**Fetch, then draw offline.** A render with network, even restricted to public addresses, would let the page send out what it can read. Nothing a render needs changes between runs, so the renderer is fetched once: `npm ci --ignore-scripts` with the lock file in `assets/animation/`, then HyperFrames' own `browser ensure`. Both write to a staging folder that is renamed when complete, under the app's `cache/renderers/`. The fetch runs fixed code outside the sandbox with a cleared environment and touches nothing the model wrote.

**Offline whether Privado is on or off.** The tool loses pictures and fonts from web addresses. In exchange the result is repeatable, and there is one behaviour to explain. HyperFrames has 18 font families built in, and other files can be placed in the animation's folder.

**Privado needs the sandbox.** Without it nothing holds a scene off the network, so with Privado on the render is refused with the reason.

**No links.** Earlier code in the same workspace can leave links. The animation and video folders must be real folders, the source is written to a new file that replaces the old name, and the result must be a regular file.

## Risks

- Without a sandbox, an approved render has the user's own access, as an approved `run_code` has. The card says so.
- A `run_code` in the same chat that swaps the animation's folder for a link between the check and the mount could expose another folder to that render. It still could not send it anywhere.
- The Chrome build is fetched over HTTPS from Google's storage by HyperFrames, which does not compare it with a fixed checksum.
- The sandbox has no graphics card: drawing uses the processor, and `mp4` needs an FFmpeg with an H.264 software encoder. The error names `webm`.
