# Proposal: project-entries-follow-their-chat

## Why

What the assistant writes in a project's notebook, decisions and tasks is read by the project's other chats. A chat that is confidential writes nothing there, but one that becomes confidential later leaves what it wrote before open to any model. Roadmap phase R5, maintenance of R5.10 (confidential content; report 09 §6.1 and §6.6).

## What Changes

- Each section, decision and task is confidential while a chat it came from is, also after that chat was deleted for good and after the person corrected a word.
- A model elsewhere gets none of them: in the prompt, from `search_project`, the task tools and `propose_decision`, when a task is delegated, and when the notebook is updated.
- A model on this computer is told how many there are, and looks them up when it needs them.

**Not closed yet.** When a project has a connected folder, its notebook is also there as files. The notes tools, the search of a project's notes and `rules_check` read that folder without asking about the class, so they can still give these texts to a model elsewhere. The next change, `notes-and-marks-for-project-entries`, closes that, and no release goes out between the two.

Out of scope: the notes tools, the search of notes, `rules_check`, and the control and the badges in the window (all in the next change); a class for each section, decision or task that the person sets by hand; agents' notebooks; learned skills.

## Capabilities

### Modified Capabilities
- `artifacts/classification`: what a project's notebook, decisions and tasks hold follows the chats it came from.

## Impact

One more file in the data folder, the prompt and the project's tools. New notebooks, logs and lists start as Internal, as before. No network request is added.
