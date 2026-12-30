## MODIFIED Requirements

### Requirement: Deleting follows what can be put back
A delete SHALL run without a card only for named paths that the app can put back: inside a task's worktree after this turn's restore point was saved, or inside another folder of the chat's own once this request saved all of it. It SHALL do so only where the work is isolated, or the person is watching and allowed the chat to work without isolation. Any other delete SHALL ask every time.

#### Scenario: A Code folder that is saved
- **WHEN** Automatic deletes a named file in the person's own folder, isolated or in a chat that may work without isolation, and the whole folder was saved first
- **THEN** no card is shown, and going back brings the file back

#### Scenario: No restore point
- **WHEN** the restore point could not be saved, or leaves out what Git ignores, and the assistant deletes a file
- **THEN** a card asks and says why it cannot be undone, even if the chat may work without isolation

#### Scenario: A pattern
- **WHEN** the command deletes by a pattern or a variable
- **THEN** a card asks, as what it deletes is not known before
