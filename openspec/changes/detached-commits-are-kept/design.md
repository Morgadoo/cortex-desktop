## Decisions

- **A branch, not a ref of Cortex's own.** `refs/cortex/archive/` would keep the commits too, but nobody looks there. A branch is in every git tool, and the person can delete it. A commit that only a tag or `refs/cortex/` has gets a branch as well.
- **Git makes it only if it is new.** `update-ref` gets an empty old value, so a branch made in the meantime is an error and not overwritten. The name gets `-2`, `-3`… while it is taken.
- **An answer that git does not give is an error.** The count of commits was read as none when git wrote something else. It now stops the removal.
- **A folder deleted by hand** is found in `git worktree list`: detached, prunable, and with a commit that still exists. `git worktree prune` runs only after its branch is made.
- **A run without a person** makes no branch in the repository. Its worktree stays, as with files that nothing else has.

## What is still missed

Only what HEAD is at is looked at. Commits that the person had left before, by amending one, resetting, or switching away from a detached HEAD, are in the folder's own reflog, which goes with it. Git counts those as discarded, and warns when it leaves some behind.
