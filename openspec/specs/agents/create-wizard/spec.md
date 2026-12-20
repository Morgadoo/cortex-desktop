# agents/create-wizard Specification

## Purpose

Creating an agent in three steps (what it does, what it needs to reach, when it runs), with the connections and schedule a description needs offered before anything is saved, and the ready-made templates in the interface language.

## Requirements

### Requirement: Creating an agent takes three steps and saves only at the end
"New agent" SHALL open a wizard with three steps: what the agent does (free text or a ready-made template), what it needs to reach, and when it runs. Nothing SHALL be saved, neither the agent nor a schedule, before the user presses "Create agent" on the third step. Closing the wizard at any step SHALL save nothing. An "Advanced" action on every step SHALL open the full agent form with what the wizard has so far.

#### Scenario: Closing before the end
- **WHEN** the user describes an agent, goes to step 3 and closes the wizard
- **THEN** no agent and no scheduled task are created

#### Scenario: Creating with a schedule
- **WHEN** the user creates an agent on step 3 with "Every day at 08:00" chosen
- **THEN** the agent is saved, and a scheduled task runs the description as that agent every day at 08:00

#### Scenario: The full form
- **WHEN** the user presses "Advanced" on step 2
- **THEN** the wizard closes and the full agent form opens with the description and tools so far, and nothing is saved until that form is saved

### Requirement: The connections a description needs are offered
Step 2 SHALL list the connections (Email, Calendar, Web, Files) the description or the chosen template needs, found by keywords in the interface's five languages and by the template's tools. Each connection that is not set up SHALL show a "Connect" button that opens that connection's own set-up on top of the wizard; when the set-up closes, the wizard SHALL be on step 2 with the connection's state refreshed. The saved agent SHALL have the tools of every connection ticked on step 2.

#### Scenario: The email agent of ux-47
- **WHEN** the user describes "um agente que lê os meus emails todas as manhãs e me resume" and Email is not set up
- **THEN** step 2 shows Email with "Connect Email", and step 3 has "Every day at 08:00" chosen, before anything is saved

#### Scenario: Connecting returns to the wizard
- **WHEN** the user presses "Connect Email" on step 2 and closes the email set-up
- **THEN** the wizard is still open on step 2, and Email shows as ready if the set-up succeeded

#### Scenario: The saved agent can use its connection
- **WHEN** the agent from the email description is created with Email ticked
- **THEN** its tools include the Email connection

### Requirement: Detection is deterministic and the model is only a local fallback
Which connections a description needs SHALL be decided by keywords and template tools, the same way every time. Words that only hint at a connection MAY be put to the Decisor's local tier, and only when a local model is already being served; the cloud SHALL never be asked. When the local tier cannot answer, the hinted connection SHALL be shown as a suggestion, not ticked. An advanced setting SHALL turn the local tier off.

#### Scenario: A hint with no local model
- **WHEN** the description only says "summarise my messages" and no local model is being served
- **THEN** Email is offered unticked, and no request leaves the computer

#### Scenario: A false friend
- **WHEN** the description says "small reports about pasta recipes from the web"
- **THEN** Web is ticked, and neither Email nor Files is ticked

### Requirement: The schedule is offered from the text
Step 3 SHALL pre-choose a schedule when the description implies one: mornings at 08:00, evenings at 19:00, every day, weekdays, a named weekday, every week or every month, and a time written in the text. Without such words it SHALL pre-choose "Only when I ask".

#### Scenario: Every morning
- **WHEN** the description says "every morning" or "todas as manhãs"
- **THEN** step 3 has "Every day at 08:00" chosen

### Requirement: Templates are in the interface language
The ready-made agents' names, descriptions and instructions SHALL be shown in the interface language (five languages, European Portuguese addressing the user as "tu"), and an agent added from one SHALL be saved with that text.

#### Scenario: Portuguese interface
- **WHEN** the interface is in Portuguese and the user adds the "News Briefer" template
- **THEN** the wizard shows and saves its Portuguese name and description

### Requirement: The agent form and page are simple first
The agent form SHALL show the name, avatar, what it does, instructions, tools and when it runs, with every other field under "Advanced". The agent's page SHALL keep its actions on screen at any window width, name the composer's model "Chat's model", show the title without brackets, and show an idle agent with a neutral badge.

#### Scenario: Editing an agent
- **WHEN** the user opens an agent's form
- **THEN** the budget, backup model, vault, members and manager fields are hidden until "Advanced" is opened

### Requirement: The wizard offers the agent its own computer
The wizard's second step SHALL offer "Este agente tem o seu próprio computador" as one choice with a one-line explanation, only when the containers Ligação reports Podman ready; otherwise it SHALL show a short hint with "Ligar o Podman", which opens Ligações. Choosing it SHALL create the agent's machine when the agent is saved, with the build's progress shown on the agent's page.

#### Scenario: Podman is ready
- **WHEN** Podman is ready and the person ticks the choice and creates the agent
- **THEN** the agent is saved, its page opens, and its machine is created there with each build step shown

#### Scenario: Podman is missing
- **WHEN** the containers Ligação does not report Podman ready
- **THEN** step 2 shows the hint and its "Ligar o Podman" button instead of the choice

### Requirement: Web and Files say where they run
The wizard's Web and Files choices SHALL say where they run: on this computer, and, when the agent has its own computer, that sites it uses like a person open in that computer while searches, page reads and the folders the person allows stay on this computer.

#### Scenario: With a machine
- **WHEN** the machine choice is ticked
- **THEN** Web reads "Pesquisa e lê páginas a partir deste computador; os sites que usa como uma pessoa abrem no seu próprio computador" and Files reads "Pastas que permitires neste computador; o seu próprio computador guarda os ficheiros à parte"

### Requirement: The suggested name is short and clean
An agent made from its description alone SHALL be named from the words before the first colon, comma, semicolon, full stop or dash, at most three, without a trailing article or preposition, capitalised.

#### Scenario: A description with a colon
- **WHEN** the description is "Navegador web: usa o Chromium da sua máquina para abrir sites"
- **THEN** the suggested name is "Navegador web"

### Requirement: Choosing a machine withdraws desktop Web and Files grants
The wizard SHALL explain that Web and Files run on the desktop. When a machine is selected it SHALL explain why these tools are unavailable and omit them from the saved grants, including those from a draft.

#### Scenario: With a machine
- **WHEN** the person chooses a machine for an agent whose draft includes Web and Files
- **THEN** the wizard explains that the agent can use its own browser and files through its screen and grants neither desktop connection, even if machine creation fails

### Requirement: Show the work and its requirements
The wizard SHALL separate creation instructions from recurring work and the agent page SHALL lead with purpose, next run and missing connections.

#### Scenario: An agent without a machine
- **WHEN** the person visits its page
- **THEN** connection fixes are visible and machine creation is under Advanced
