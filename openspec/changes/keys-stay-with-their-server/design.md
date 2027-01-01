## Decisions

- **The app decides, the window only says it earlier.** Each rule is checked in Rust, where the key is read. The Email dialog repeats its rule so that the person is told before a test starts.
- **A password is for an account on a pair of servers.** The host names compare without case. The sender address is not part of it, because it is not used to sign in. The settings are in a file and the password in the keychain, so the password is kept with what it was given for and compared before every connection; the settings alone cannot point it elsewhere.
- **The key comes after the address.** Whoever writes an OpenAPI description chooses where calls go. Asking for the key first would mean sending it to an address nobody has seen. The command that keeps the key names the address, so a description that changed in between is refused.
- **The address of a call is checked once it is built.** What the model fills in can change the path, never the origin the person approved. A key is neither kept nor sent for an address without encryption, except on this computer.
- **A key and its server are one entry.** The keychain holds both, and the client compares the server before each request, so settings that point elsewhere find no key. Changing an address drops the key before the settings are saved: after a failure in between no server gets it.
- **Rig reads nothing from the environment.** Key and address are always given to it, so no address is used that the settings do not show.
- **Off is asked again.** A connector asks its switch after each wait, right before it sends. An OpenAPI server that is turned off stays off in memory when that cannot be saved.
- **A move is refused, not asked.** Removing the server and adding it again shows the new address and asks for the key, which is the same decision with no second path to maintain.
- **Choosing a file is not agreeing to run it.** The servers of an imported agent start turned off, and off is saved before the server is. The window shows the command with its arguments and environment, not only a name, because the name is chosen by the file.
- **An imported agent brings its own tools only.** It keeps the tools of the servers in its file, its plan, its skills and its memory. What is already here is listed in the window with switches, also "All tools" when the file asked for all: an empty list in a file never means every tool.
- **Off means stopped.** Turning a connector off closes its program or connection. Turning it on starts it, so its tools are listed without another step. A call that was let through before is refused when it reaches a connector that is off. When the saved state cannot be read, every known connector counts as off until it is turned on.

## Approval and isolation

Nothing new runs. The changes remove two starts without consent: a server in an imported file, and a connector that was off when the app opened.

The code stays in the connector layer (`src/tools`, `cortex-tools`), in `chat/models` and in the interface.

## Limits

Each says what can still happen, and when.

- **A server without a key may use HTTP.** When the person adds one at such an address elsewhere, what is sent to it can be read on the way, and nothing in the window says so. The address is shown before it is added.
- **A service with a key that redirects to another origin fails.** The person has to enter the address the service redirects to.
- **A password saved by an earlier version** has no place kept with it. It is taken to be for the settings of the first connection after the update, and is bound to them from then on. An older version of the app cannot use a password saved by this one.
- **A key saved by an earlier version** is taken to be for the address in its settings, and is bound to it at its first use. An older version of the app cannot use a key saved by this one.
- **A save that fails halfway can leave the settings saying that a key is there** when it is not. Nothing is sent with it, and the person enters it again. Two changes of one OpenAPI server at the same moment can end the same way.
- **Two agents imported at the same moment** can lose one of their servers from the list; it is then neither started nor used.
- **The machine of an imported agent** is not cleared from the file. Whether it starts, and its network, are asked about as for any agent's machine.
- **A mail server at `localhost` with a certificate of its own** is refused; the address `127.0.0.1` accepts it.
- **The note under the wake word** looks for `localhost` in the text of the address, so an unusual address can be described as this computer. What is sent is decided by the real address.
- **A server on the local network that needs a key needs HTTPS** too. The network is not this computer.
- **Signing in to a connector that is off is allowed.** It is part of setting one up, and contacts its server when the person asks for it; no session opens and no tool runs.
- **A connector state that cannot be read turns all of them off.** The person turns on again what was on.
