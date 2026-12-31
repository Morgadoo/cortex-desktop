## Context

`git remote get-url origin` gives the address for reading. `remote.<name>.pushurl` and `url.<base>.pushInsteadOf` change where a push goes, and ordinary projects use both.

## Decisions

- **Git says where.** `git remote get-url --push --all origin` answers after every rewriting, so the app has no rules of its own.
- **One way to ask.** Each command that pushes takes the addresses the person agreed to. Without them, or with others than those of now, it answers with the present ones before anything is stopped or changed, and the page asks. So no path can push without the question, and a change needs no other code than the first time.
- **When they are read.** When the command starts, before the files of Git LFS are sent, and before the branch is. The last one matters because sending files can take minutes.
- **Known extensions.** `objectFormat`, `compatObjectFormat`, `refStorage`, `partialClone`, `preciousObjects`, `relativeWorktrees`, `submodulePathConfig` and `worktreeConfig`, and none with a `:`, which is how a value names another folder. Git itself refuses one that it does not know.
- **Signatures.** The person's program needs their keys, which the view does not show. To check with another program could accept or refuse something else than the person's would, so the merge stops and says how to go on. A merge made in the app is a new commit, signed when the person signs their commits.
- **The name and email in a commit.** A name that only the repository's settings have counts, as in any Git: people use it to work under another name in one project. It is not a program and reaches no network.

## Risks

- Addresses are compared without the user name and password: when only those change, the question does not come again.
- A secret in another part of an address, such as after a `?`, is shown.
- When the addresses change while a clean-up is already removing the task, the branch stays on the remote and only the log says why.
- Between the last reading and Git's own there is still a moment. That is not new.
- The way out for signatures lets the Git of that repository use the whole computer, not only that program.
