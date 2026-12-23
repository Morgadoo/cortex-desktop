## MODIFIED Requirements

### Requirement: On this computer a code run touches nothing of the user's
Without `--unattended-container`, the run SHALL work in a temporary git worktree of the folder's repository, with the app's data in a temporary folder holding only a copy of the provider settings. Both SHALL be removed at the end, but the worktree SHALL stay with `--keep`, or when it holds files that are in no commit and not in the report's diff, and the run SHALL then say where it is. A folder outside a git repository SHALL be refused.

#### Scenario: The checkout is untouched
- **WHEN** the run edits files and ends
- **THEN** the changes are reported in the report's diff and the original checkout has none of them

#### Scenario: A file that the report cannot show
- **WHEN** the run ends without `--keep` and its worktree holds an ignored `.env`
- **THEN** the worktree stays, and the report and the error output say where it is
