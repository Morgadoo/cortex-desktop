## Decisions

### D1. One rule for every folder
The look for another repository moves out of the two places that served folders added to a chat, and answers for whichever folder the command can change: a Code folder, a code task's worktree or an added folder.

### D2. Each command asks
A yes to one command says nothing of the next, which can do something else to the same repository. So the yes is not kept, in any approval mode, as in an added folder. The repository is a reason of its own on the card, beside what cannot be saved, and the card is answered in the app, unless the person let their messenger answer cards about what cannot be undone. The answer is checked against what is in the folder by then, before it keeps anything. Isolated commands that only read do not ask, also when they are left running.

### D3. Not on this computer
A command that runs on this computer already asks about all of it, and one yes there can cover the chat. A second question would add nothing. An added folder keeps asking there too, because the yes to change it was given for isolated commands.

### D4. Looked for before each command
A command can make or bring a repository, so the answer is not remembered. The look goes through the names in the folder, without following links, and stops at the first repository found. What cannot be read counts as one.

Measured in a debug build: about 1 ms with 900 files and folders, 20 ms with 32,000 and 83 ms with 80,000 (250 ms the first time). A command that only reads does not wait for it.

### D5. Reading does not write
`git status` counts as reading, and by default writes the index again. Isolated commands of the shell get `GIT_OPTIONAL_LOCKS=0`, with which it does not, and no secret is given under that name. A pattern that could become an option or a second file, and a redirection that goes on after `>&1`, do not count as reading.

## Limits
- A pattern that starts with `*` does not count as reading where its program has options that write or run something, as in `rg x *.rs`: a file can have the name of an option. After `--`, or with a folder before it, it does.
- Code that `run_code` runs on this computer in an added folder asks as all code there does, without naming the repository.
- A Git command that reads runs the programs that the repository's own settings name, such as a filter, inside the isolation. It does not ask for that.
- A worktree of a code task has no submodules until they are filled. Once they are, each command that could change files asks there, and a run with nobody to answer cannot do such work.
- A repository that the command itself makes is seen by the next command, not by that one.
- A command that was already running when a repository appeared goes on.
- An external agent in a code task runs its own commands under its own profile, and does not pass here.
- The file tools are not commands and keep their own rules for `.git`.
