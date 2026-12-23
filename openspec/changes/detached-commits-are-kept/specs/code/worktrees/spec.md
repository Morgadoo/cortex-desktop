## ADDED Requirements

### Requirement: Commits that only a task's folder has get a branch before it goes
Before a task's folder is deleted, by archiving or by cleaning up, commits of its HEAD that no branch has SHALL get a new branch in the repository, named after the task's with `-kept`. When it cannot be made, nothing SHALL be deleted. The question SHALL name the branch that the commits are on or will be on, which may be another than the task's own. A folder that was deleted by hand SHALL leave its commits the same way before git forgets it.

#### Scenario: A detached HEAD
- **WHEN** the folder's HEAD is detached with a commit that no branch has, and the user archives the task or cleans it up
- **THEN** nothing is removed until the user confirms a question that names the new branch, and afterwards that branch has the commit

#### Scenario: The branch cannot be made
- **WHEN** the user confirms and git cannot make the branch
- **THEN** the folder stays with its commits, the task stays active, and the user is told why

#### Scenario: The folder is on another branch
- **WHEN** the folder is on a branch other than the task's, with a commit that no remote has
- **THEN** the question names that branch, and no new branch is made

#### Scenario: A folder deleted by hand
- **WHEN** the folder of a detached HEAD was deleted outside Cortex and the user archives the task
- **THEN** a branch has its commits, and the message names it

### Requirement: Restoring says what did not go back
When the uncommitted changes kept for a task were made on other commits than those of its branch, restoring SHALL NOT put them on that branch. It SHALL keep them and say where they are.

#### Scenario: Changes made on a detached HEAD
- **WHEN** a task is restored whose uncommitted changes were made on a detached HEAD
- **THEN** the folder is on the task's branch, and the message names where the changes are kept
