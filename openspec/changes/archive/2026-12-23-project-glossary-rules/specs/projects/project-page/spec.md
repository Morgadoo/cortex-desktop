## MODIFIED Requirements

### Requirement: Notebook and Decisions promise nothing
The Rules tab SHALL list rule check results and retain a Decisions section with all operations and citation links defined by `projects/decision-log`. Until it has content, the section SHALL say that the project has no decisions yet and how one is recorded. The Notebook tab SHALL show the project's notebook as capability `projects/project-notebook` defines it.

#### Scenario: The Notebook before it exists
- **WHEN** the user opens the Notebook tab of a project with no notebook
- **THEN** it says Cortex writes the notebook from the project's chats and offers to write it or update it now

#### Scenario: Decisions before they exist
- **WHEN** the user opens the Rules tab of a project with no decision
- **THEN** it says no decisions are recorded and how to record one, and offers a field to type one

#### Scenario: Follow a decision citation
- **WHEN** a person follows a decision citation from chat
- **THEN** Rules opens at the cited decision in the Decisions section

### Requirement: Project overview and sections
Projects SHALL open on Overview unless an explicit section or advanced Notebook preference applies. The visible order SHALL be Overview, Tasks (open count), Code when linked or enabled, Agents, Notebook, Rules, Files, Chats and Memories, retaining available counts. Overview SHALL link to the project's pending requests, open tasks, agents at work, recent chats and activity. A searchable project switcher SHALL change the project without moving work.

#### Scenario: Switch during a run
- **WHEN** the person switches from Garden with a running agent to an empty project
- **THEN** the new overview offers a first chat or task and shows no Garden data, while the run continues in Garden
