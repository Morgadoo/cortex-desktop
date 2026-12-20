# agents/unattended-trust Specification

## Purpose

What makes unattended runs trustworthy: a scheduled run pauses for approval instead of refusing, failures are reported with why, and the model, price and waiting calls shown are the true ones.

## Requirements

### Requirement: A scheduled run that pauses for approval asks wherever it used to refuse
When a scheduled task's policy is to pause for approval, its runs SHALL ask on the approval card, and wait, before running code, starting a background command, or using a tool its agent asks about first; they SHALL NOT refuse these. Code that would run without a sandbox SHALL ask with that reason, also when the task allows changes. A command that is hard to undo SHALL still be refused in a scheduled run, and a task set to refuse SHALL keep refusing.

#### Scenario: Code in a paused run
- **WHEN** a scheduled run of a task that does not allow changes and pauses for approval calls `run_code`
- **THEN** an approval card asks, the run waits, and it is listed under "Precisa de ti" in Atividade
- **AND** no error saying the run may not run code is returned

#### Scenario: An ask-first tool in a run allowed to make changes
- **WHEN** a scheduled run of a task that allows changes and pauses for approval calls a tool its agent asks about first
- **THEN** an approval card asks before the tool runs

#### Scenario: A hard-to-undo command is still refused
- **WHEN** a pausing scheduled run starts a background command that deletes files recursively
- **THEN** it is refused without a card

#### Scenario: Refuse and continue
- **WHEN** the task's policy is to refuse and continue and its run calls `run_code`
- **THEN** the call is refused as before

### Requirement: A failed run is reported as failed, with why
A scheduled run SHALL be recorded as failed when it ends without an answer, when nobody approved its step in time, or when a step it needed failed and no later call of the same tool succeeded. The task's recent runs SHALL keep each run's status and reason. Atividade SHALL show such a run as failed with the reason in the interface language, never under "Concluído", and the run's report SHALL say "Failed" with the reason.

#### Scenario: Refused steps and an apology
- **WHEN** a run's `bash` and `run_code` calls both failed and the model then answered that it could not do the task
- **THEN** the task's last status is failed, its activity log entry ends as failed, and Atividade shows the run as failed: "2 steps could not run"

#### Scenario: A step done another time
- **WHEN** a run's first page fetch failed and a later one succeeded
- **THEN** the run is recorded as finished

### Requirement: What the agent wizard chose reaches the agent
"Advanced" in the new-agent wizard SHALL open the full form with the description, the ticked connections, the schedule and the model chosen so far, and the full form SHALL save the schedule as the agent's task when the agent is saved, unless removed. An agent the wizard makes SHALL get the tools of its connections, or in-app tools only when it needs none, and never every tool unasked. The agent card SHALL say the agent is scheduled, with its next run, when it has enabled scheduled tasks.

#### Scenario: Advanced keeps the schedule
- **WHEN** the wizard read "weekdays at 09:00" and only the web, and the person presses Advanced on step 3
- **THEN** the full form shows that schedule and the web tools, and "All tools" is off
- **AND** saving creates the agent and its weekday task

#### Scenario: A scheduled agent's card
- **WHEN** an agent has a task whose next run is tomorrow at 09:00
- **THEN** its card says "Agendado" and "Próxima execução: Amanhã às 09:00", not "Inativo"

### Requirement: The composer shows and uses the model that answers
In a chat with an agent that has a model of its own (a new chat with it, a chat it already has, or one of its scheduled runs), the composer SHALL show that model and messages SHALL be sent with it. An external agent (an agent program or an ACP agent) SHALL NOT become the default model only because it is installed. The agent programs' group SHALL be translated, and the `claude` program SHALL be labelled "Claude Agent".

#### Scenario: An agent's run chat
- **WHEN** the default model is an installed agent program and the person opens a run of an agent set to Claude Haiku 5.5
- **THEN** the composer shows Claude Haiku 5.5, and a follow-up is answered by it

#### Scenario: Only an agent program installed
- **WHEN** the only model available is the `claude` program and the person has not chosen a model
- **THEN** there is no default model, and the composer asks to choose one

### Requirement: An unknown price is said, never shown as zero
An agent's page SHALL say the cost is unknown when its chats this month used a model elsewhere whose price is not known, and SHALL show "$0" only when every chat ran on a model on this computer.

#### Scenario: A gateway model with no price
- **WHEN** an agent used 134k tokens this month on a gateway model with no known price
- **THEN** its page says "Custo desconhecido"

### Requirement: Waiting calls and messenger texts say what is true
While a call waits for approval, its step SHALL say what it wants to do ("Quer executar um comando", "Quer editar um ficheiro"), or that it waits for approval, never that it was done. The Telegram card SHALL say that chats started from Telegram follow "Permitir alterações", and that approvals by message are for steps waiting in the app.

#### Scenario: An edit waiting for approval
- **WHEN** a code task's edit of `calc.py` waits on its approval card
- **THEN** its step reads "Quer editar um ficheiro", and "Ficheiro editado" only after it ran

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
