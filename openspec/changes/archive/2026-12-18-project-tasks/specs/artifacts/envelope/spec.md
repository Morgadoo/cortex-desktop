## MODIFIED Requirements

### Requirement: The type comes from the closed v1 vocabulary
An envelope's `type` SHALL be one of the 31 values of the v1 vocabulary: the user types `document`, `sheet`, `slides`, `app`, `image`, `diagram`, `code`, `whiteboard`, `data`, `model3d`, `page`, `audio`, `video`, `notebook`, `form`; the internal types `skill`, `tool`, `agent`, `workflow`, `memory`, `knowledge-page`, `instruction`, `project-notebook`, `decision`, `task-list`, `template`, `policy`; and the Hub types `source`, `recipe`, `topic`, `entity`.

#### Scenario: A listed type is accepted
- **WHEN** a manifest has `"type": "whiteboard"`
- **THEN** the type check passes

#### Scenario: An unlisted type is rejected
- **WHEN** a manifest has `"type": "spreadsheet"` or `"type": "mindmap"`
- **THEN** validation fails on `type`

#### Scenario: A variant is a subtype, not a type
- **WHEN** a mind map is saved
- **THEN** its manifest has `"type": "diagram"` and `"subtype": "mindmap"`

#### Scenario: A task list is an internal type
- **WHEN** a project's task list is saved
- **THEN** its manifest has `"type": "task-list"` and the Artefactos gallery does not list it
