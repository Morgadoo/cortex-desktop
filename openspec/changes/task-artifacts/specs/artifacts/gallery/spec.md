## ADDED Requirements

### Requirement: A code task's artifact says its task and repository
A card of an artifact whose origin names a code task SHALL say where it came from as the task and its repository ("Task Login refactor · shop-api"), in place of the chat. When the task no longer exists it SHALL say so, with the repository's name while the repository is still listed.

#### Scenario: A diagram made in a task
- **WHEN** the assistant creates a diagram in the chat of the task "Login refactor" of the repository "shop-api" and the user opens Library → Artifacts
- **THEN** the diagram's card says "Task Login refactor · shop-api"

#### Scenario: The task was deleted
- **WHEN** the task an artifact came from no longer exists and its repository is still listed
- **THEN** the card says "From a deleted task · shop-api"

### Requirement: Artifacts are found by repository or task
When at least one artifact came from a code task, the gallery SHALL offer an Origin filter listing "All origins", each repository with such artifacts and, under it, each of its tasks with such artifacts. Choosing a repository SHALL keep the artifacts of all its tasks; choosing a task SHALL keep only that task's. The filter SHALL combine with the type filter, the search and the sort. With no artifact from a task, the filter SHALL NOT be shown.

#### Scenario: Filtering by task
- **WHEN** the gallery holds a diagram of task A, a document of task B in the same repository and a document from a plain chat, and the user chooses task A in the Origin filter
- **THEN** only the diagram is listed

#### Scenario: Filtering by repository
- **WHEN** the user chooses that repository in the Origin filter
- **THEN** the diagram and the task B document are listed, and the plain chat's document is not

#### Scenario: No task artifacts
- **WHEN** no artifact came from a code task
- **THEN** the gallery shows no Origin filter
