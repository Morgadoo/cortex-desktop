## ADDED Requirements

### Requirement: The view follows only settings that stay inside it
Where a repository says that it is stored in a way that the app does not know, or in another folder, a Git command in the view SHALL be refused with a sentence that names the setting. Git MAY have read where the branches are before that. A merge that is to check signatures SHALL NOT use another program than the person's: it SHALL be refused, with the way to let that repository use it.

#### Scenario: Another folder
- **WHEN** a repository's settings say that its branches are kept in another folder
- **THEN** the command that was asked for does not run, and the message names the setting

#### Scenario: Usual ways to store
- **WHEN** a repository uses SHA-256, the reftable format or a partial clone
- **THEN** the view is not refused for that, and objects that are not on this computer are not fetched

#### Scenario: The repository says not to check
- **WHEN** the person's settings ask for signatures to be checked and the repository's say not to
- **THEN** the person's count

#### Scenario: Signatures
- **WHEN** the person's settings ask for signatures to be checked and a merge would run in the view
- **THEN** the merge stops and says how to go on, and no other program checks them
