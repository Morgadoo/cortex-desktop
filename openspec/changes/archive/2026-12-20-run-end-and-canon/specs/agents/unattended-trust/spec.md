## ADDED Requirements

### Requirement: Every exit of a run records an end
A scheduled run that stops before its turn, because its chat cannot be saved or the chat it continues is busy, SHALL be recorded as failed because it could not start, in its task, its recent runs and the activity log, and the person SHALL be notified. When the app starts, before any run can start, every task still marked running SHALL be recorded as failed because the app closed while it ran.

#### Scenario: A run whose chat cannot be saved
- **WHEN** a scheduled run starts and its chat cannot be saved because the disk is full
- **THEN** the task's last status is failed, its latest run says "Falhou: não conseguiu começar", the activity log's run ends as failed, and Atividade lists it under "Terminado" as failed, never under "A trabalhar"

#### Scenario: The app closed during a run
- **WHEN** the app closes while a scheduled run works and is started again
- **THEN** the run is recorded as failed with "Falhou: a app fechou-se durante a execução", and Atividade shows nothing under "A trabalhar" for it

### Requirement: Hoje shows a failed run as failed
Hoje's "Resultados recentes" SHALL show a failed run as failed with its reason in the interface language, never as a finished result.

#### Scenario: An interrupted run on Hoje
- **WHEN** a scheduled agent run was closed at start because the app closed during it
- **THEN** Hoje's "Resultados recentes" shows it with "Falhou: a app fechou-se durante a execução", not "Execução agendada"

### Requirement: A failed reply says what happened and what to do
The chat's error card SHALL say in one sentence what happened and what to do, and SHALL keep the raw error, with any path or system code, behind "Detalhes" and in "Copiar detalhes". An error already written for the person SHALL be shown as it is.

#### Scenario: A raw error with a path
- **WHEN** a reply fails with "could not write /…/chat/conversations/….json.tmp: Quota do disco excedida (os error 122)"
- **THEN** the error card says the disk is full and to free some space, then press Continuar, and the path and the code show only under "Detalhes"
