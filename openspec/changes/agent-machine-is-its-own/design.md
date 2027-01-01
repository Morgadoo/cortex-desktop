## Decisions

### D1. The owner is an agent of an installation
`cortex_machines::snapshots::Owner` holds both and gives the names and the labels, so no caller builds one by itself. The installation's id is the digest of the folder of its image context, which the image cleanup already uses. The names carry its first twelve characters, so two installations seldom meet in a name; the label carries all of it, and decides. Where names do meet, the second machine is refused.

The label is `cortex.machine.install` and not `cortex.install`. A container takes over the labels of its image, and the image may have been built by another installation.

### D2. Podman filters by installation, the app checks the rest
Podman may join two label filters as "or" or as "and" depending on the command and its version. The app asks for one label and compares both itself. A container counts only under the name of its owner, so an agent never has two machines.

### D3. The home is looked at after it is made
`podman volume create --ignore` succeeds for a volume that is already there and does not add labels to it (tried with Podman 6.2.1). So the home is read back from the list, and a machine is made only when it is there with the owner's labels.

### D4. A stop is a request until Podman confirms it
Asking for a stop, a removal or a return to a restore point makes an `Ending` before anything is waited for. While one lives the machine is nobody's: Resume, Take control and Give back change nothing, and no proxy opens. There can be several at once, and the machine waits for the last; if one of them failed, the agent stays paused whatever the others did.

What the agent had begun ends with the request: an action on the screen sends nothing more, and a request to a website that is not connected yet goes no further. An action can have done part of its work by then, and the agent is told so. A command that runs in the container is ended there too, because a `podman exec` that is given up leaves it running. An agent that does not hold the machine cannot start it either; the person can.

Changes to machines wait for each other. A start reads the agent's settings when its turn comes, and a removal takes the machine off the agent's record before it lets the next one go on. So a start that waited for a removal finds no machine and makes none. A start that the agent asked for before a stop was over is refused too: the last word is the person's. It counts as asked for when the app first looks at who holds the machine, in one look with the number of stops.

An `Ending` is over in one of two ways. `done` is called when Podman confirmed the end and nothing of the request is left to do, so a removal is not done while a volume or the relay folder is still there. Then the agent has the machine again, for its next start. Dropped without `done`, it leaves the agent paused. The page then shows "Resume" and "Take control" as for any pause, and the person decides.

The look at who holds the machine and the opening of a proxy happen under one lock, so a stop asked between the two closes the new proxy as well.

The app pauses the agent for a moment while a restore point is copied. That pause is lifted only when nobody asked for anything meanwhile.

A stop that Podman refuses is tried once more after `unpause`: a copy that was cut short leaves the container frozen, and Podman refuses to stop one.

### D5. Deleting an agent without Podman
The agent goes, as before, and its proxy and live screen are closed. Its container may still run without a network.

A stop that failed is remembered while the app runs. After a restart the agent holds the machine again, as it does after any pause; the page shows the machine running, with "Stop".

Going back to a restore point starts the machine again when it ran. If that start fails, the agent keeps the machine as it had it: the person asked for the disk of before, not for a stop.

### D6. Machines from before the installation's label
No published version makes machines: the last one, 0.6.0-beta.3, is older than them. They exist only where somebody built the app from its source, so they are not moved over and the page does not look for them. The relay folders have a new place, so the app opens no proxy for one of those that still runs. Podman lists them with `podman ps -a --filter label=cortex.machine.agent`.

## Approval and isolation
Nothing new runs and nothing asks. The machine's isolation is unchanged.

## Risks
- Moving the app's data folder makes its machines someone else's. The page then says that the machine is stopped, also when the old one still runs, and starting makes a new one with an empty home. The app opens no proxy for the old one. The old volumes stay in Podman.
- Someone who writes Podman labels by hand can still make a volume look like the app's. They already have the person's account.
