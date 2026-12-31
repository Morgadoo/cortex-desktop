## MODIFIED Requirements

### Requirement: Pushing asks first, and a repository without a remote merges locally
The app SHALL ask before pushing a task's branch, naming the branch, the remote and every address that Git pushes to, without user names and passwords. When the task's repository has no remote, the app SHALL offer no PR and SHALL offer a local merge into the default branch instead.

#### Scenario: Pushing asks first
- **WHEN** the user sends the edited draft
- **THEN** the app asks to push the branch to the named remote, and nothing is pushed if the user declines

#### Scenario: Git pushes to other addresses than it reads from
- **WHEN** the settings give `origin` one address for reading and two for pushing
- **THEN** the question names the two for pushing

#### Scenario: No remote
- **WHEN** the task's repository has no remote
- **THEN** no PR is offered and the task offers a local merge into its default branch

## ADDED Requirements

### Requirement: A push goes only to the addresses the user agreed to
The app SHALL read the addresses again right before sending. When they are not the ones the user agreed to, it SHALL send nothing there and ask again. This SHALL hold for a task's pushes, for a pull request from a chat without a task, and for deleting a task's branch on the remote.

#### Scenario: The addresses change after the question
- **WHEN** the user agrees and the settings have another address by the time the branch would be sent
- **THEN** the branch is not sent and the question comes again with the present address

#### Scenario: A clean-up deletes the branch on the remote
- **WHEN** the user cleans up a merged task whose branch is on the remote
- **THEN** the question names the addresses, and the branch is deleted at no other

#### Scenario: The addresses change during a clean-up
- **WHEN** the addresses change after the clean-up has begun to remove the task
- **THEN** the branch stays on the remote
