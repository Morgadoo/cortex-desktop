## ADDED Requirements

### Requirement: A task's column is its work state
Each active task SHALL sit in the column of its work state (capability `code/tasks`, "Work states use one vocabulary in every view"): Na fila, A trabalhar, Precisa de ti, Para rever, Concluída, and Interrompida, which SHALL be shown only while it holds a task. Each column's heading SHALL have a tooltip that says what it holds. The board SHALL NOT let the user move a task to another column.

#### Scenario: Three tasks in three states
- **WHEN** a repository has one task whose turn is running, one waiting for an approval and one whose last run finished with changes
- **THEN** the board shows them in A trabalhar, Precisa de ti and Para rever, one in each

#### Scenario: No dragging
- **WHEN** the user tries to drag a card to another column
- **THEN** the card does not move

#### Scenario: Nothing interrupted
- **WHEN** no task of the repository failed or lost its worktree
- **THEN** the board shows no Interrompida column

### Requirement: Pull request states sit in Para rever, a merge in Concluída
A task whose pull request is open SHALL sit in Para rever whatever its checks say, its badge showing them. A merged task SHALL sit in Concluída, and an orphan task in Interrompida with Restore and Forget.

#### Scenario: A failing check
- **WHEN** a task's pull request is open and one of its checks fails
- **THEN** its card stays in Para rever and its badge reads "CI a falhar"

#### Scenario: Merged and orphaned
- **WHEN** one task is merged and another's worktree is gone
- **THEN** the first is in Concluída and the second in Interrompida, with Restore and Forget

## REMOVED Requirements

### Requirement: A task's column is its status
**Reason**: "Inativa" and failed runs no longer sit in Na fila and Precisa de ti; columns follow the shared work states.
**Migration**: Replaced by "A task's column is its work state", which keeps both scenarios.

### Requirement: Pull request statuses have their columns
**Reason**: "Precisa de ti" is only for approvals and answers; a failing check is shown on the card's badge, and merges and orphans use Concluída and Interrompida.
**Migration**: Replaced by "Pull request states sit in Para rever, a merge in Concluída", which keeps both scenarios with the new columns.
