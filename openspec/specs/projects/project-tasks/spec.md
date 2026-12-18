# projects/project-tasks Specification

## Purpose

A short task list per project: tasks the person adds or accepts from a chat, ticked off and kept sealed with the project.

## Requirements

### Requirement: A project keeps a list of tasks
Each project SHALL have a task list stored as one `task-list` artifact in the app's sealed store, every change a version, deleted with the project. A task SHALL have a title and a status (proposed, open, done or declined), and MAY have a due day, a reminder time and a note. A project without the artifact SHALL have an empty list. The list SHALL NOT have subtasks, priorities or assignees.

#### Scenario: Adding a task by hand
- **WHEN** the person types "Ligar ao Rui Silva" in the Tarefas tab's field and presses Enter
- **THEN** the list has an open task with that title, added by the person, and a new version of the artifact

#### Scenario: Completing and reopening
- **WHEN** the person ticks a task, then unticks it
- **THEN** the task is done with the time it was done, then open again with no such time

#### Scenario: Sealed
- **WHEN** a task is added to the project "Viagem a Lisboa"
- **THEN** the list is kept in the sealed artifact store, no folder or file name shows the project's name, and the Artefactos gallery does not list it

#### Scenario: A deleted project takes its tasks
- **WHEN** a project with tasks is deleted
- **THEN** its task list is deleted

### Requirement: A project has at most one next step, chosen by the person
A list SHALL have at most one next step, which is one of its open tasks. Only the person SHALL set or clear it. The assistant MAY suggest one; the suggestion SHALL wait until the person accepts or dismisses it and SHALL NOT be shown as the next step. Completing or deleting the task that is the next step SHALL clear it. When no next step is chosen or suggested and the list has open tasks, the Tarefas tab SHALL offer one of them as a suggestion without writing anything.

#### Scenario: The person picks the next step
- **WHEN** the person chooses "Marcar como próximo passo" on a task
- **THEN** that task is the project's next step and shows on top of the Tarefas tab and on the project's row in the Projects list

#### Scenario: The assistant only suggests
- **WHEN** the model calls `update_todo` with `next_step` for a task
- **THEN** the list's next step is unchanged and the task is shown as a suggestion with "É este" and "Agora não"

#### Scenario: Completing the next step
- **WHEN** the next step is ticked
- **THEN** the project has no next step

### Requirement: A project has a state
A project SHALL be active, paused or finished, active unless the person says otherwise. The person SHALL change it in the project's settings; the project page and the Projects list SHALL show a paused or finished project's state, and the Projects list SHALL list active projects first.

#### Scenario: Pausing a project
- **WHEN** the person sets a project to "Em pausa"
- **THEN** the project page and the Projects list show it as paused, and the overview no longer gives its next step among the active projects'

### Requirement: The Tarefas tab works from the keyboard
The Tarefas tab SHALL show the next step, a field that adds a task with Enter, the proposals waiting, the open tasks and the done ones folded. Each task's tick SHALL be a checkbox that Space toggles; ↑ and ↓ SHALL move between tasks; Enter on a task SHALL open its details (note, due day, reminder, next step, delete) and Escape SHALL close them. An empty list SHALL say in one sentence how tasks get in. An overdue task SHALL say so in words, not by colour alone.

#### Scenario: Adding with Enter
- **WHEN** the field has text and the person presses Enter
- **THEN** the task is added, the field empties and keeps the focus

#### Scenario: Toggling with Space
- **WHEN** a task's tick has the focus and the person presses Space
- **THEN** the task is done

#### Scenario: An empty list
- **WHEN** a project has no tasks
- **THEN** the tab says to write what there is to do or to ask in a chat to turn it into tasks

#### Scenario: Deleting by hand can be undone
- **WHEN** the person deletes a task and chooses Undo on the toast
- **THEN** the task is back as it was

### Requirement: The person has a list outside any project
The app SHALL keep one task list that belongs to no project, shown on the Projects page, with the same behaviour as a project's list except that it has no state. A chat outside a project SHALL read and change this list.

#### Scenario: A reminder outside a project
- **WHEN** the person asks a chat that is in no project to remind them of something tomorrow at 9:00
- **THEN** an open task with that reminder is in the person's own list

### Requirement: The assistant reads and changes tasks through tools
The model SHALL be offered `list_todos`, `add_todo`, `complete_todo`, `update_todo`, `propose_todos` and `delete_todo` in every chat that is not temporary. The list they act on SHALL be the chat's project's, or the person's own outside a project, set by the engine and never chosen by the model. Adding, completing, changing and proposing SHALL NOT ask for approval.

#### Scenario: Adding from a chat
- **WHEN** the person writes "adiciona uma tarefa: enviar a proposta até sexta" in a project chat
- **THEN** the model calls `add_todo`, no approval card shows, and the project's list has the open task with that due day

#### Scenario: The model cannot reach another project
- **WHEN** the model passes `_project` naming another project
- **THEN** the engine replaces it with the chat's own project

### Requirement: Deleting a task follows the approval mode
`delete_todo` SHALL follow the approval mode: it asks in Ask, and is refused in Plan and in a run nobody watches. A turn that read confidential content on a model on this computer SHALL be refused the tools that write tasks.

#### Scenario: Deleting asks
- **WHEN** the model calls `delete_todo` in Ask mode
- **THEN** an approval card shows, and the task is deleted only if the person approves

#### Scenario: Deleting in Plan mode
- **WHEN** the model calls `delete_todo` in Plan mode
- **THEN** the call is refused and the task stays

### Requirement: What the assistant changes shows in the chat and can be undone
A task the assistant added or completed SHALL show in the answer with its title and an Undo control, which removes the added task or reopens the completed one. The control SHALL show only while the change still stands.

#### Scenario: Undoing an added task
- **WHEN** the person chooses Undo on "Tarefa adicionada: Enviar a proposta"
- **THEN** the task leaves the list and the line says it was undone

### Requirement: A refused change is said in the person's language
Every refusal of a change to a task list, from the window or from a tool, SHALL carry a code from a closed set, and the window SHALL show the person that refusal as a sentence in the interface language, never the English message written for the model.

#### Scenario: Accepting a proposal twice
- **WHEN** the person accepts a proposed task that was already accepted, with the interface in Portuguese
- **THEN** the message shown is "Esta tarefa já foi adicionada ou deixada de fora."

#### Scenario: A tool call that could not be read
- **WHEN** the model calls `add_todo` with a due day of "sexta"
- **THEN** the model gets the English correction with what it gave, and the card in the answer says the day was not understood, in the interface language

### Requirement: Tasks proposed from a chat wait for the person
`propose_todos` SHALL file its tasks as proposals. A proposal SHALL NOT be in the list, be a next step or remind until the person accepts it, in the chat's card or in the tab's "Para rever" box; the person MAY decline it, and a declined title SHALL NOT be proposed again. A title that an open or proposed task already has SHALL NOT be proposed.

#### Scenario: Turning a chat into tasks
- **WHEN** the person writes "transforma isto em tarefas" and the model proposes three tasks
- **THEN** the chat shows the three with ticks, and the list is unchanged until the person chooses to add them

#### Scenario: Accepting some
- **WHEN** the person unticks one and adds the rest
- **THEN** two tasks are open in the list and the third is declined

#### Scenario: A declined proposal stays declined
- **WHEN** the model proposes a title the person declined
- **THEN** nothing is added to the proposals

### Requirement: A reminder only notifies, once
A task MAY have a reminder time. At that time the app SHALL show one desktop notification with the task's title, and SHALL NOT call a model or the network. A reminder SHALL fire once; changing its time SHALL arm it again. A reminder whose time passed while the app was closed SHALL fire once at the next start and say it is late. Proposed, done and declined tasks SHALL NOT remind. Asking a chat to be reminded of something SHALL create such a task and SHALL NOT create a scheduled agent task.

#### Scenario: A reminder fires once
- **WHEN** a task's reminder time passes while the app runs
- **THEN** one notification shows, and no other shows for it later

#### Scenario: The app was closed
- **WHEN** a reminder's time passed yesterday while the app was closed, and the app starts
- **THEN** one notification shows for it, saying when it was for, and none on the start after that

#### Scenario: Privado
- **WHEN** Privado is on and the person adds a task with a reminder through a chat on a local model, and the reminder fires
- **THEN** no request leaves the computer for the task, the list or the reminder

#### Scenario: "Lembra-me" in a chat
- **WHEN** the person writes "lembra-me de ligar ao Rui amanhã às 9"
- **THEN** the model is told to use `add_todo` with a reminder time, and `schedule_task` is described as work the assistant does later

### Requirement: An overview of today can be read
The app SHALL give, in one read: the open tasks due today or earlier across all lists, soonest first; the open tasks whose reminder is today in the person's time zone; and each list's state, count of open tasks and next step.

#### Scenario: Today
- **WHEN** one project has a task due today and its next step chosen, and another has a task due next week
- **THEN** the overview's due tasks are the first project's task only, and its lists carry both projects with the first one's next step

### Requirement: Hoje shows today's tasks and each active project's next step
The Hoje start screen's "Today" section SHALL list the open tasks that are due today or earlier or that remind today, each once, with its time when it has one and "overdue" in words when it is late, and SHALL let the person mark one done there. Its "Active projects" section SHALL show a project's next step when the person chose one, and SHALL leave out a paused or finished project, whose tasks SHALL also stay out of "Today". Hoje SHALL read this from this computer only.

#### Scenario: A reminder for today
- **WHEN** the person's own list has a task with a reminder at 17:00 today
- **THEN** "Today" lists it at 17:00, and choosing Done there completes it

#### Scenario: A paused project
- **WHEN** a project is paused and has a task due today
- **THEN** Hoje shows neither the project among the active ones nor its task in "Today"
