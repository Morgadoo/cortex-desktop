## Decisions

- **The app decides, the window only says it earlier.** Each rule is checked in Rust, where the key is read. The Email dialog repeats its rule so that the person is told before a test starts.
- **A password is for an account on a pair of servers.** The host names compare without case. The sender address is not part of it, because it is not used to sign in.
- **The key comes after the address.** Whoever writes an OpenAPI description chooses where calls go. Asking for the key first would mean sending it to an address nobody has seen. The command that keeps the key names the address, so a description that changed in between is refused.
- **A move is refused, not asked.** Removing the server and adding it again shows the new address and asks for the key, which is the same decision with no second path to maintain.
- **Choosing a file is not agreeing to run it.** The servers of an imported agent start turned off, and off is saved before the server is. The window shows the command with its arguments and environment, not only a name, because the name is chosen by the file.
- **Off means stopped.** Turning a connector off closes its program or connection. Turning it on starts it, so its tools are listed without another step.

## Approval and isolation

Nothing new runs. The changes remove two starts without consent: a server in an imported file, and a connector that was off when the app opened.

The code stays in the connector layer (`src/tools`, `cortex-tools`), in `chat/models` and in the interface.
