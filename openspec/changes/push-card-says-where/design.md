## Decisions

- **Git says where.** The reading of `git-shows-where-a-push-goes` (`agreed`) is split, so that one function gives the addresses of a remote for the question and for the card. It refuses a group of remotes with that name and names the address of large files for `origin`. For a push that names no remote, Git is asked which one the branch pushes to (`%(push:remotename)`); where it says none, that is `origin`, and a repository without one is not certain.
- **It asks as the app's Git does.** No program that the repository names is started, nothing is fetched and no network is used.
- **Certain is a short list.** The line has only plain words, by the strict reader of `read_only.rs`. One command in it is `git push` with known options, at most one remote and its branches. The others only read, and none is `cd`, or are `git add` and `git commit`, as an assistant usually writes a push. Anything else is not certain: a variable, `;`, a text for a shell, `git -C`, `git -c`, a variable set before the command, an address in place of a remote, an unknown option. So is a line with a second push or with any other `git` command, such as `remote`, `config`, `checkout` or `switch`.
- **Only on this computer.** An isolated command does not see the person's own Git settings, and in a code task not the remotes either, so what the app reads may not be what it uses. There the card says that Cortex cannot tell. So it does when the app itself, or the secrets of the agent, set Git's variables, and when the settings of the repository or the person push submodules too.
- **Where the sentence comes.** On commands that name `git` and `push`, and on those that the kernel already takes for publishing by another program (`gh pr`, `npm publish`, `deploy`). Not on `git clone` and `git remote`.
- **What is hidden.** User name and password as in the app's question, then everything after a `?`, for which `…` stands, then what looks like a key and the values of the vault. An address with characters that cannot be seen counts as not certain. Addresses are compared before the last two steps, so a change there counts.
- **The yes.** The addresses are read again where the gate already reads the tool and the agent again after the card. Others than those of the card, or none where there were some, end the call with a sentence for the model. Where the card could not tell, the yes was for that, and nothing is compared. The pin itself is not used: it is what "Always allow" is kept for, and a push never keeps a yes.
- **The phone.** Addresses come from the repository, not from a model, and are in the message as on the card. A confidential chat and Privado have neither them nor the sentence. Which cards have buttons does not change.

- **The assistant is asked for a plain push.** Both tools that run a command say: "Give `git push` a command of its own", without `cd`. Both, because a chat with the Shell off has only `terminal_start`. Measured with Claude Haiku 5.5 on 20 requests that end in a push, half of them in Portuguese: the first card of the push named the address in 15, and in 7 and 7 of two runs without the sentence. The bar was 14, set before. A first run had the sentence in the Shell's tool alone, which those chats do not have, so it counts as one without. One run each, so the numbers are rough. Ten other requests, twice, needed no more commands or cards beyond the limits set before.

## Limits

- A `pre-push` hook can send to other places. A hook or a filter of the repository that runs in `git add`, `git commit` or a command that reads, earlier in the same line, can change the settings before the push. Git LFS, which is such a hook, sends large files by its own settings: their address is named for `origin` and the commits of now only, so not for those that the same line makes.
- Between the last reading and the push there is a moment. When the chat reads from outside while the card waits, a second card about that comes after it, without the addresses.
- The command may find another `git` than the app does, with other settings of the system.
- This change brings no card, so what runs without one today still does: `sh *.sh`, `make`, a command after a changed `PATH`, and a file that is written and run with the action inside a string. There nothing is said of a push either.

## Approval and isolation

Nothing new runs for the assistant and no card comes or goes. The app runs `git` to read, outside the isolation, as it does for its own pushes.

## Layers and platforms

The reader of the line is in `cortex-kernel` and does no I/O. Asking Git is in `chat/turn/tools`. All three platforms; on Windows a line with `%`, `^` or a single quote is not certain, as `cmd` reads those in its own way.
