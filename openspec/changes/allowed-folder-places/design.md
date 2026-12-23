## Context

An allowed folder is used by many parts: the file tools, commands on this computer, isolated commands in Bubblewrap or Podman, code tasks and their worktrees, the panels of a Code chat, hooks and external agents. They need one answer to where it is.

## Decisions

**One type for an allowed folder.** `cortex_tools::allowed_folder::AllowedFolder` holds the real place, what the person chose when that is another path, a mark, and whether it waits for a confirmation. A session's scope, the connectors and the code tasks take this type, so a use of a folder without its check does not compile by accident. It is in the `cortex-tools` crate because the scope is.

**The links are followed once.** `follow` walks the path itself instead of asking the system for the answer, so that it also says whether each link is the system's own: the link is not the person's and its folder is not writable by them, as `/home` → `/var/home` on Fedora. After that, `check` walks the kept place and accepts no link on it.

**The mark is the folder's number and the time it was made.** The device number is left out because Btrfs and others give another one at every start. The mark is kept only on file systems that keep both for a folder's life. A folder that is deleted and made again is another folder and is chosen again.

**Whoever opens a folder checks what it opened.** The file tools hold the folder open (`support::folder`) and compare the mark with what they hold; everything below is opened from there. A command on this computer starts in the held folder. Bubblewrap and Podman find a folder by its path, so the first thing that runs inside compares the numbers of what is mounted with what the app holds, and the command starts only when they are the same. This is one `sh` and one or two `stat` for each command, with the network and the files that the command itself has. An image without `stat` is refused.

**The closest allowed folder decides, and one around it still counts.** With `app` and `app/part` allowed, a chat in `app/part` uses that folder's own state first. When it is refused as `app/part`, the same path is still a folder inside `app`, and is used as such when no link is on the way.

**A refused folder stays the chat's folder.** Without a folder, a chat's commands would follow the rules of an ordinary chat. The folder stays in the scope, every use says why it is refused, and a turn does not start.

**Settings keep the two lists of paths.** `folder_places` beside them holds the places. A folder that waits is listed under the path it was allowed as, so that its answer is about the folder the person was shown. The page never writes the lists: it asks the app to allow, confirm or forget one folder.

**One question, then Settings.** At the start the page asks once about each folder that waits. "Leave it off" is an answer too: the folder stays in the list and is turned on there.

## Risks / Trade-offs

- A project cloned again in the same place, restored from a copy or moved to another computer is chosen again. An allowed folder around it covers it without a question.
- The folders added to one chat and the folder a routine watches are kept as paths. A link in their place is refused; another folder is not noticed. They are only read.
- macOS and Windows have the check for links and no mark.
