## Decisions

### D1. The owner is an agent of an installation
`cortex_machines::snapshots::Owner` holds both and gives the names and the labels, so no caller builds one by itself. The installation's id is the digest of the folder of its image context, which the image cleanup already uses. The names carry its first twelve characters, so two installations do not compete for a name; the label carries all of it, and decides.

The label is `cortex.machine.install` and not `cortex.install`. A container takes over the labels of its image, and the image may have been built by another installation.

### D2. Podman filters by installation, the app checks the rest
Podman may join two label filters as "or" or as "and" depending on the command and its version. The app asks for one label and compares both itself. A container counts only under the name of its owner, so an agent never has two machines.

### D3. The home is looked at after it is made
`podman volume create --ignore` succeeds for a volume that is already there and does not add labels to it (tried with Podman 6.2.1). So the home is read back from the list, and a machine is made only when it is there with the owner's labels.

### D4. A stop is a request until Podman confirms it
A new change, `Stopping`, pauses from any state, before the wait for another machine's change. `MachineStopped` follows only a confirmed end. Any other end leaves `Paused`, which the page already shows with "Resume" and "Take control".

The proxy closes with the request. While an agent is paused, neither the page's look at the state nor an action opens it again; the first action after "Resume" does. A proxy that already runs keeps running when the person only pauses.

A stop that Podman refuses is tried once more after `unpause`: a copy that was cut short leaves the container frozen, and Podman refuses to stop one.

### D5. Deleting an agent without Podman
The agent goes, as before, and its proxy and live screen are closed. Its container may still run without a network.

## Approval and isolation
Nothing new runs and nothing asks. The machine's isolation is unchanged.

## Risks
- Moving the app's data folder makes its machines someone else's. The page then shows none, and starting makes a new one with an empty home. The old volumes stay in Podman.
- Someone who writes Podman labels by hand can still make a volume look like the app's. They already have the person's account.
