## Context

R6.3 gives each agent one rootless Podman container `cortex-agent-<id>` with a home volume `cortex-agent-<id>-home` mounted at `/home/agent`; both carry the label `cortex.machine.agent=<id>`, nothing about a machine is remembered by the app, and every call acts on what Podman's labelled list returns (`toolkit/machines/lifecycle.rs`). At most two machines run (C11). R6.6 keeps who holds a machine (`control.rs`, rules in `cortex_machines::policy`), R6.11 records machine actions (`audit::machine`), and R6.12 gives the machine network through the app's proxy only. Decision C10 says snapshots keep "só o disco"; report 07 §6.2 sketched "`commit_container` plus a `tar` of the home volume".

## Goals / Non-Goals

**Goals:** create a restore point by hand and at a few risky moments; go back to one, undoably; list, size and delete them; never touch anything that is not Cortex's; refuse before the disk fills; everything in the activity log.

**Non-Goals:** process state (CRIU), the container's writable layer, export or transfer of points, a tool for the agent, Docker, macOS and Windows (machines are Linux-only).

## Decisions

### D1. What the "disk" is: the home volume, and only it

A machine has two writable places: its home volume and the container's writable layer.

- The **layer** is already disposable by design: R6.3 removes and recreates the container whenever the image tag or the network label changes, keeping only the home. The agent runs as uid 1000 with every capability dropped and `no-new-privileges`, so it cannot install packages or write outside its home except in world-writable folders (`/tmp`, `/var/tmp`): measured on the image, `/opt` and the rest are root's.
- The **home** holds everything the person would miss: files, downloads, the Chromium profile with its sign-ins (`~/.config/cortex-browser`).

So a restore point is a copy of the home. Going back also removes the container, and the next start makes it again (R6.3 already does this for a missing container): the person gets the home as it was and a fresh layer, never a `/tmp` that refers to files that no longer exist. Report 07's `commit` half is dropped: measured, `podman commit` copies nothing of a volume (the committed image's `/home/agent/data` does not exist), adds a 1.44 GB-tagged image per point to the list of images, and restoring from it would fight R6.3's rule that a container whose image label differs from the current tag is recreated.

### D2. How the home is copied: measured on this computer

Host: Fedora Silverblue, Podman 6.2.1 rootless, overlay driver, volumes under `~/.local/share/containers/storage/volumes` on btrfs. Test home: 352 MB in 12 000 small files and 101 large ones, written in a machine made from the R6.12 image with the same flags as R6.3.

| Option | Time | Extra disk | Verdict |
|---|---|---|---|
| `podman volume export` to a tar, `podman volume import` to go back | 1.39 s + 1.16 s | 332 MB per point (a tar, never shared) | Works anywhere, always full size, and the tar lives outside Podman's labels |
| `podman commit` | 0.24 s | none for the home | Does not contain the volume at all (D1) |
| `podman unshare cp -a --reflink=always <home>/. <point>/` | **0.60 s** | **0 B exclusive** (`btrfs filesystem du`: 304 MiB shared) | Chosen |
| the same with `--reflink=never` (what ext4 gets) | 1.25 s | 304 MiB | The fallback |
| a helper container from the machine image, both volumes mounted, `cp -a --reflink=always` | 0.78 s | 0 B | Works (reflinks cross mount points on one filesystem), but needs the image present and one more container start |
| `podman container checkpoint` (CRIU) | fails | — | `Error: checkpointing a container requires root` |
| `podman pause` / `unpause` | 0.05 s each | — | Rootless freezing works (cgroups v2) |

**Chosen:** a restore point is a Podman volume, filled by `podman unshare cp -a --reflink=always -- <home mountpoint>/. <point mountpoint>/`. `podman unshare` runs `cp` in the user namespace rootless Podman keeps its storage in, so every owner in the home (the person's uid, mapped subuids) is readable and preserved; the mount points come from Podman's own labelled volume list, never built from a name. The command goes through the same `Runner` as every other Podman call, so it also works from a Flatpak or toolbox (the host's Podman). If the first copy fails (a filesystem without shared blocks answers "Operation not supported" or "Invalid cross-device link"), the point's volume is made again and filled with `--reflink=auto`, after the fuller space check of D7.

A volume, not a folder under the app's data directory: Podman's label says whose it is, `podman volume ls` finds the points after any restart with nothing remembered by the app (R6.3's rule), R6.3's destroy already removes every volume with the agent's label, and volumes sit on the same filesystem as the home, which is what lets blocks be shared.

Sources: Podman's manuals for `podman-unshare`, `podman-volume-export`, `podman-container-checkpoint` (https://docs.podman.io/en/latest/markdown/podman-unshare.1.html, …/podman-volume-export.1.html, …/podman-container-checkpoint.1.html); GNU `cp --reflink` (https://www.gnu.org/software/coreutils/manual/html_node/cp-invocation.html).

### D3. Names, labels and the list (`cortex-machines/src/snapshots.rs`, layer 0 crate, pure)

- Volume `cortex-agent-<id>-snap-<n>`, `n` counting up from 1 per agent (the highest existing plus one, so a number is not reused while a newer point exists).
- Labels: `cortex.machine.agent=<id>` (R6.3's, so destroy finds it), `cortex.machine.snapshot=<n>`, `cortex.machine.snapshot.trigger=manual|give_back|before_run|before_restore`, `cortex.machine.snapshot.name=<text>` (the person's name, trimmed, at most 60 characters, control characters removed; empty for automatic ones), `cortex.machine.snapshot.size=<bytes>` (the home's apparent size when the point was made, from `du -sb`).
- The list is `podman volume ls --filter label=cortex.machine.agent=<id> --format json`: the home (no snapshot label) and the points, each with its `Mountpoint`, `Labels` and `CreatedAt`. A volume without the agent's label is never listed, so never copied from, written to or removed. A volume whose name and labels disagree (`snap-3` labelled 4) is ignored.
- `RestorePoint { number, name, trigger, createdAt, bytes }` is what the window gets, newest first.
- The size shown is the home's size at that point. On btrfs or XFS the point takes less than that until the home changes; the section says so under advanced options instead of pretending to an exact figure (`btrfs filesystem du` needs a tool the app does not ship).

### D4. Creating a point (`toolkit/machines/snapshots.rs`, layer 1)

Under the machines' one-change-at-a-time lock (R6.3 D5):

1. Read the list; the home must be there (else "This machine has no home yet").
2. `podman unshare du -sb <home>` and `podman unshare stat -f -c "%a %S" <home>`; apply D7's rule.
3. `podman volume create` with the labels.
4. If the machine runs: `podman pause <id>`. The copy then sees one moment of the disk (files written but not yet flushed are in the host's page cache, which `cp` reads). The agent's desktop is not closed and nothing it runs is lost; an action of the agent in flight freezes with it and goes on. Stopping instead would close the browser and the agent's work for a copy of 0.6 s. `podman unpause` always follows, whatever the copy did.
5. Copy (D2). On failure the point's volume is removed and the error returned.
6. For an automatic point, prune (D6).

By hand, while the agent holds the machine, the agent is paused for the copy (`Change::Pause`, then `Change::Resume` only if this paused it), so it does not start a new action against a frozen machine. One action that starts in the instant between is told Podman's error and tries again; that is accepted.

### D5. Going back (`restore`)

1. Find the point in the labelled list; apply D7's rule.
2. Note whether the machine runs and whether the agent is acting (R6.6's `acting`).
3. Stop the machine as R6.3 does (live screen and proxy closed, `podman stop --time 10`, after a best-effort `unpause`: Podman 6.2 refuses to stop a paused container, measured). Any `computer` action in flight ends with the machine. This is R6.6's rule that nothing of the agent runs on a machine the person is changing.
4. Create a point of the current home with the trigger `before_restore` (stopped, so fully consistent). This is what "undo" goes back to.
5. Remove the agent's labelled containers, `podman volume rm` the home, create it again with R6.3's arguments, and copy the point into it. Measured: a new volume that already has files when it is first mounted is not overwritten by the image's `/home/agent` (Podman's copy-up skips a volume that is not empty), and Chromium starts on the restored profile.
6. Who holds the machine afterwards: the agent's "taken" count is raised, so its next action is not run on coordinates read before and the model is told to look again (R6.6 D4's sentence); and if the agent was acting, it is left **Paused** (`cause: disk_restored`), so it goes on only when the person presses "Retomar".
7. The automation layer then starts the machine again if it ran (R6.3's `start`, which makes the container, applies the limit of two and gives it its proxy), and prunes with the restored point protected.

If step 5 fails midway, the home may be empty; the error says that the state before is saved as point `n`, and the list shows it. Nothing is lost.

### D6. Automatic points and retention (owner's rule: a default plus a setting)

Which moments are risky was a real doubt, so there is a default and an advanced setting per machine (`MachineConfig.restore = { auto, keep }`, shown in the Machine section under "Mostrar opções avançadas"):

- `auto: risky` (default). A point is made (a) when the person gives the machine back after "Assumir controlo": what they did by hand (a sign-in, a setup) is the costliest thing to redo, and the agent is about to act on it; and (b) before the agent's first action of a chat on a machine whose network mode is not "Sem rede": with network it can download and install things; without, what it can break is only what it made. "First action of a chat" is remembered per app run in `Machines` (no static), so one chat gives one point, not one per click.
- `auto: everyRun`: (a), and (b) whatever the network mode.
- `auto: off`: none. The point before going back (D5 step 4) is always made: it is what makes going back undoable, not an optional convenience.
- `keep` (default 5, 1 to 20): how many automatic points a machine keeps (`give_back`, `before_run`, `before_restore` together); the oldest go first. Points the person made by hand are never removed by the app: deleting something a person named would be a surprise, and the total size is shown so they can see what they hold. This reads "keep the last 5 per machine" as "the last 5 the app made"; a setting that also counts manual ones was considered and left out as a third control for one idea.
- An automatic point that cannot be made (no space, Podman's error) never blocks giving back or the agent's action: it is recorded in the activity log as failed and the action goes on.

### D7. The disk-space guard (pure, `snapshots::space`)

`RESERVE` is 1 GiB. Before any copy: free space where the home volume lives must be at least `RESERVE` (a shared copy needs only metadata, but a disk that full should not get more). When the shared copy is refused by the filesystem, free space must be at least the home's size plus `RESERVE` before the full copy runs. Going back needs the point before it and the copy back, so twice the size in the full-copy case. A refusal is an outcome with the free and needed bytes (`PointOutcome::LowSpace`), so the window writes the sentence in the person's language. A constant, not a setting: it protects the computer, it is not a taste.

### D8. The agent's side, commands and audit (`automation/agents/restore_points.rs`, layer 2; `commands/agents_commands.rs`)

`restore_points.rs` loads the agent, calls the toolkit, writes the audit entry and applies the settings:

- `chat_agent_machine_points(id) -> Vec<RestorePoint>`
- `chat_agent_machine_point_create(id, name?) -> PointOutcome` (`done { point }` | `lowSpace { free, needed }`)
- `chat_agent_machine_point_restore(id, number) -> RestoreOutcome` (`done { state, undo }` | `lowSpace { … }`), `state` being the machine's state after the restart and `undo` the number of the point made first
- `chat_agent_machine_point_delete(id, number)`
- `chat_agent_machine_restore_settings(id, settings)`
- `chat_agent_machine_control` becomes async: a `giveBack` while the person holds the machine makes the automatic point first.

Audit (R6.11): `audit::machine` entries with the actions `restore_point_create`, `restore_point_restore`, `restore_point_delete`, the agent, and `{ number, name, trigger }` (for restore also `undo`); a failure carries its error. Pruned points are recorded as deletes with `"pruned": true`.

### D9. The window (`webview/pages/app/pages/agent-machine-points.ts` and `-model.ts`)

A "Restore points" part of the Machine section, shown when the agent has a machine and Podman answers:

- "Create restore point" asks for an optional name (`promptText`).
- Each row: the name (or, without one, what made it), the date and time in the interface's language, the size, what made it ("By you", "Before going back", "When you gave it back", "Before the agent started"), "Go back to this point" and a delete button.
- Under the list: "{0} restore points, {1} in total" with plural forms.
- "Go back" confirms: everything in the machine's home since that moment is lost (files, downloads, sign-ins), the current state is saved first so it can be undone, and the machine restarts. After it: a toast with "Undo" (which goes back to the point made first).
- Delete confirms. "Destroy machine" says how many restore points go with it.
- Advanced: "Automatic restore points" (Off / At risky moments / Before every chat) and "Automatic points to keep", plus the note on sizes (D3).
- The list is asked again when who holds the machine changes (`chat://machine-control`), so the point made on "Devolver" shows without reopening the page.
- Icons: existing names only (`plus`, `trash`, `undo`); no new icon paths.

### D10. The real run (2026-12-18, this computer, the app on a private Xvfb with a fresh profile)

A machine made by the app from `localhost/cortex-desktop:ad72a91a6a50`, a home of 267 MB (a 250 MB file and 2 000 small ones, plus Chromium's profile):

- "Criar ponto de restauro" on the running machine: done in about a second; the volume has the five labels; the machine was running again afterwards.
- A file deleted, 1 100 more deleted, 30 MB of junk written, a file left in `/tmp`; "Voltar a este ponto": about 8 s from the confirmation to the machine running again (most of it `podman stop` and the desktop starting). The deleted files were back, the junk and the `/tmp` file gone, Chromium running on the restored profile.
- Going back to "Antes de voltar atrás" brought the junk state again, and "Anular" on the toast did the same in one click.
- "Assumir controlo" then "Devolver" made a `give_back` point; the second one was the sixth automatic point, and the oldest automatic one was removed while the named one stayed.
- After the app was restarted, the machine and its points were found again from Podman's labels alone.
- "Destruir" said "Os seus 5 pontos de restauro também são apagados." and left no container or volume.

Found in the run and fixed: what made a point was not translated when joined to the date in one text, and the list did not follow "Devolver". Left as it is: every going back, an undo included, adds an "Antes de voltar atrás" point, so a few of them pile up until retention removes them; and the toast's "Anular" lasts 8 s (the app's undo time), after which the same undo is the top row of the list.

## Approval and sandboxing

Only the person creates, restores or deletes a point, from the agent's page; no tool gives the model any of it. The automatic points are made by the app at the two moments above, never by the model's request. Every command has fixed arguments, no shell, and paths that come from Podman's own labelled list. `podman unshare cp` runs on the host inside the user namespace of rootless Podman: it has the person's rights and nothing more, reads only the home volume's folder and writes only into a volume the app just made. A restored home is mounted into the same locked-down container as before (R6.3, R6.12); a restore point never changes a machine's network mode or approved domains, which live in the agent's settings, not on the disk.

## Platforms

Linux only, as machines are. On macOS and Windows the machine state is "unavailable" and the section does not show.

## Risks / Trade-offs

- A point taken while the machine runs is as consistent as a disk at one instant: a program with data only in its own memory has not written it. Databases recover (Chromium's SQLite journals); going back always stops the machine first, so the saved "current state" is clean.
- If the app is killed during the 0.6 s copy, the machine stays frozen. Its state shows as running; stop then fails until `podman unpause`. Going back and creating a point both unpause first, so creating any point heals it.
- On a filesystem without shared blocks every point costs the home's full size; the guard and the total shown are the protection, and `keep` bounds the automatic ones.
- A sign-in made after a point is lost by going back, and one revoked on the site since is not revived: the confirmation names sign-ins.
- The size label is the home's size, not the point's exclusive use (D3).
