## MODIFIED Requirements

### Requirement: A scheduled run that pauses for approval asks wherever it used to refuse
When a scheduled task's policy is to pause for approval, its runs SHALL ask on the approval card, and wait, wherever a chat would ask; they SHALL NOT refuse. What the person allowed ahead of time with "Allow changes" SHALL run without a card. A command or code that would run on this computer in a Code folder, and code without a sandbox outside every folder of the chat, SHALL ask with that reason, also when the task allows changes. A task set to refuse SHALL keep refusing.

#### Scenario: Code in a paused run
- **WHEN** a scheduled run of a task that does not allow changes and pauses for approval calls `run_code`
- **THEN** an approval card asks, the run waits, and it is listed under "Precisa de ti" in Atividade
- **AND** no error saying the run may not run code is returned

#### Scenario: An ask-first tool in a run allowed to make changes
- **WHEN** a scheduled run of a task that allows changes and pauses for approval calls a tool its agent asks about first
- **THEN** an approval card asks before the tool runs

#### Scenario: Publishing in a run allowed to make changes
- **WHEN** a scheduled run of a task that allows changes and pauses for approval runs `git push`
- **THEN** an approval card asks, and nothing is pushed unless the person approves

#### Scenario: A hard-to-undo command waits too
- **WHEN** a pausing scheduled run starts a background command that deletes files recursively
- **THEN** it waits on a card, and the yes counts for that command alone

#### Scenario: A hard-to-undo command is still refused
- **WHEN** a scheduled run that is set to refuse and continue starts a background command that deletes files recursively
- **THEN** it is refused without a card

#### Scenario: Refuse and continue
- **WHEN** the task's policy is to refuse and continue and its run calls `run_code`
- **THEN** the call is refused as before
