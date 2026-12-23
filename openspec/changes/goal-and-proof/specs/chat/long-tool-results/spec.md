## ADDED Requirements

### Requirement: A long result is cut between lines
When a request carries only a part of a tool's result, or `read_tool_output` returns a part of a saved one, the part SHALL end at the end of a line and the next one SHALL begin with the next line. A line longer than a fifth of the part MAY be cut inside. The offset that the note names SHALL be the one where the next part begins, so that the parts together are the whole result.

#### Scenario: A table read in two parts
- **WHEN** a saved result is a table of 28,804 characters and the model reads it in two parts
- **THEN** each row is whole in one of the parts, and none is in both
