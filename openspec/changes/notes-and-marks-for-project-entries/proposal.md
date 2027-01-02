# Proposal: notes-and-marks-for-project-entries

## Why

The sections and decisions that came from a confidential chat are kept from a model elsewhere, but a project with a connected folder has them there as files too. The notes tools, the search of notes and `rules_check` read that folder without asking. The window does not show which entries are confidential, and has no control for a project's notebook, decisions and tasks. Roadmap phase R5, maintenance of R5.10 (confidential content; report 09 §6.1 and §6.6).

## What Changes

- The notes tools, the search of a project's notes and `rules_check` give a model elsewhere no note that holds a confidential section or decision, also when the file was renamed or moved, and change none for it.
- A rule or a vision note made from a decision follows the chat of that decision.
- The notebook, the decisions and the tasks have the control that other artifacts have. It says what the mark does, and that what is in a connected folder stays there.
- An entry that is confidential because of its chat has a badge.

Goes in together with `project-entries-follow-their-chat`.

Out of scope: a class for each section, decision or task that the person sets by hand; notes that are only files in a folder; the file tools, the Shell and other programs that open the folder; agents' notebooks; learned skills.

## Capabilities

### Modified Capabilities
- `artifacts/classification`: the notes in a folder do not go around the class of a project's entries, and the three are classified in the window.

## Impact

The notes tools, the project's search, `rules_check` and three views of the window. New notebooks, logs and lists start as Internal, as before. No file, tool or network request is added.
