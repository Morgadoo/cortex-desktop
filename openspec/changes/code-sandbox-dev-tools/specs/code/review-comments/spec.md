## MODIFIED Requirements

### Requirement: The review sets apart files that tools made
Alterações SHALL separate new bytecode, tool caches and installed packages behind a count that opens their list. Only ordinary checkouts may use `CACHEDIR.TAG`. Task reviews SHALL show every committed path. "Confirmar tudo" SHALL omit generated files. Task commands SHALL set `PYTHONDONTWRITEBYTECODE=1` and keep pytest, mypy and Ruff caches outside the worktree in a task-specific folder.

#### Scenario: Python wrote bytecode
- **WHEN** a test run leaves `__pycache__/calc.cpython-315.pyc` in the worktree
- **THEN** the panel does not list it as a new file, and shows "1 ficheiro gerado ignorado", which opens on its path

#### Scenario: Committing everything
- **WHEN** the user presses "Confirmar tudo" with `calc.py` changed and `node_modules/` new
- **THEN** the commit holds `calc.py` and nothing under `node_modules/`

#### Scenario: Task tries to hide a source file
- **WHEN** a task leaves `* -diff` in `.gitattributes` and a cache tag beside a committed source file
- **THEN** the branch review shows the file, its changed lines and their counts

#### Scenario: Literal paths and review failures
- **WHEN** a path contains tabs, newlines or the text ` => `
- **THEN** the panel and PR draft use the literal Git path
- **AND** if Git cannot compute the review, the panel explains the failure and offers no commit or PR action
