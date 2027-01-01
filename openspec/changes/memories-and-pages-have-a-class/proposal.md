# Proposal: memories-and-pages-have-a-class

## Why

A person can choose that new content is confidential, and a chat can be confidential, but a memory and a knowledge page have no classification. They go with the prompt to any model. Roadmap phase R5, maintenance of R5.10 (confidential content; report 09 §6.1 and §6.6).

## What Changes

- A memory and a knowledge page have a classification: the setting for new content, and never less than the chats they came from.
- Everything that gives them to a model asks the gate that artifacts already use.
- A model on this computer is told that there are confidential entries, and looks them up when it needs them.
- The Library and a project's Memories show the classification and change it, with the control that artifacts have.
- A device with an earlier Cortex keeps the confidential entries in its sync and gives them to no model.

Out of scope: what the assistant writes in a project's notebook, decisions and tasks (the next change), agents' notebooks, learned skills, and pages saved from the web.

## Capabilities

### Modified Capabilities
- `artifacts/classification`: memories and knowledge pages have one.

## Impact

Two more files in the data folder, one command, the prompt, four tools, "Search everything", "Improve" and two pages of the window. No network request is added.
