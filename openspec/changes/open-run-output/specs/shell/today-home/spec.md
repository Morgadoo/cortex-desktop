# Spec Delta

## ADDED Requirements

### Requirement: Reach routine files from Recent results
In simple mode, Recent results SHALL keep the primary Report action and allow expansion of a single routine's recorded outputs on demand, without opening the Library or reading all file previews on page load. Expansion SHALL be available to keyboard and pointer users and SHALL NOT activate a containing row.

#### Scenario: Two similar routines on Today
- **WHEN** the person asks for more results on one of two similarly titled rows
- **THEN** only that invocation's results appear, the report first, and the fifth result is reachable in place
- **AND** refreshing the list does not move the selection to another invocation

#### Scenario: The original result is no longer available
- **WHEN** the person requests a result whose version cannot be verified
- **THEN** the app explains that the result is unavailable and does not substitute a newer version or send the person to the gallery
