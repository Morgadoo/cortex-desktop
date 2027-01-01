# Proposal: project-entries-follow-their-chat

## Why

What the assistant writes in a project's notebook, decisions and tasks is read by the project's other chats. A chat that is confidential writes nothing there, but one that becomes confidential later leaves what it wrote before open to any model. The three are artifacts with a classification, and the window has no control for it. Roadmap phase R5, maintenance of R5.10 (confidential content; report 09 §6.1 and §6.6).

## What Changes

- Each section, decision and task is confidential while a chat it came from is, also after that chat was deleted for good and after the person corrected a word.
- A model elsewhere gets none of them: in the prompt, from `search_project`, the task tools, `propose_decision`, `rules_check` and the notes tools, when a task is delegated, and when the notebook is updated.
- A model on this computer is told how many there are, and looks them up when it needs them.
- The notes tools ask the same about what the notebook and the decisions left in a folder, also under another name.
- The notebook, the decisions and the tasks have the control that other artifacts have. It says what the mark does, and that what is in a connected folder stays there.

Out of scope: a class for each section, decision or task that the person sets by hand, agents' notebooks, learned skills, and the notes that are only files in a folder.

## Capabilities

### Modified Capabilities
- `artifacts/classification`: what a project's notebook, decisions and tasks hold follows the chats it came from, and the three are classified in the window.

## Impact

One more file in the data folder, one command, the prompt, the project's tools, the notes tools and three views of the window. New notebooks, logs and lists start as Internal, as before. No network request is added.
