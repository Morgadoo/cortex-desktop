## Decisions

**What counts as work.** An ignored path is the person's unless a tool made it, or the main checkout has the same file, byte for byte. Cortex copies no `.env` into a worktree (its copies are in its own data folder), so the comparison is for what the person or their setup copied.

**What a tool made.** Names that only tools use (`node_modules`, `.venv`, `__pycache__`, `.next` and the others of `generated_path`) count wherever they are. `target`, `dist`, `build` and `coverage` are ordinary words too: such a folder counts only with something beside it that says so, such as `Cargo.toml` or `package.json`, or with cargo's cache tag in `target`. The review and the commit keep their own, looser rule, because it deletes nothing.

**Not a record of what commands made.** `erase-everything` first proposed one. A person who writes `.env` while a development server of the task runs would see it recorded as Cortex's and deleted. What the person or another agent installs in a terminal would not be in it, so every removal would ask, and tasks from before the change would have none.

**What is still missed.** A file of the person's inside a folder that counts as a tool's, such as `target/notes.md` beside a `Cargo.toml`, goes without a question. So does an edit that the person told git to hide (`update-index --skip-worktree`).

**What cannot be known counts as work.** A file that cannot be read, a folder that git could not open (it only warns), and anything that is neither a file nor a link are named. When git cannot list the folder at all, nothing is deleted, even after an answer.

**The files are not kept.** A copy in the app's data would need a place, a time to be deleted, encryption when that is on, and a way back at restore. A copy in git would put keys in the repository. The question gives the folder's path instead, so the person can take them first.

**Paths that delete a task's folder.** Archiving, cleaning up after a merge, and the end of a run from the command line. Deleting a chat, a project or a repository's entry leaves the folder; the start of the app marks tasks and deletes nothing; a parallel attempt that was not chosen goes only when it is archived. A folder made a moment ago for a task that could not be saved is still removed without a question: only Cortex has written in it.
