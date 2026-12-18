## ADDED Requirements

### Requirement: The review shows each changed file's content
The Alterações panel SHALL show a new, not yet tracked file's whole content as added lines, a deleted file's content as removed lines, and the path a renamed file came from. A new file's diff SHALL accept line comments and SHALL NOT offer "Reverter bloco". Each file's status SHALL be shown as a translated word.

#### Scenario: A new test file
- **WHEN** a task adds `test_calc.py` without committing it
- **THEN** the panel shows every line of `test_calc.py` as an addition, under the status "Novo ficheiro"

#### Scenario: A renamed file
- **WHEN** a task renames `calc.py` to `maths.py`
- **THEN** the panel shows "Renamed from calc.py." above that file's diff

### Requirement: The review sets apart files that tools made
The Alterações panel SHALL leave out of its files and its diff any new file that a tool made while building or testing: bytecode, test and linter caches, installed packages, and anything under a folder marked with `CACHEDIR.TAG`. It SHALL show their count on one line that opens on their list. "Confirmar tudo" SHALL NOT commit them. A task's commands SHALL run with `PYTHONDONTWRITEBYTECODE=1`, and with the pytest, mypy and Ruff caches in a folder of the task's own outside the worktree.

#### Scenario: Python wrote bytecode
- **WHEN** a test run leaves `__pycache__/calc.cpython-315.pyc` in the worktree
- **THEN** the panel does not list it as a new file, and shows "1 ficheiro gerado ignorado", which opens on its path

#### Scenario: Committing everything
- **WHEN** the user presses "Confirmar tudo" with `calc.py` changed and `node_modules/` new
- **THEN** the commit holds `calc.py` and nothing under `node_modules/`
