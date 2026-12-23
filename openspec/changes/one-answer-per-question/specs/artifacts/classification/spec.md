## MODIFIED Requirements

### Requirement: The person sets the classification
New artifacts SHALL be `internal` unless the advanced setting "Classification of new artifacts" says otherwise. With advanced options on, or for an artifact that is not `internal`, the artifact panel's menu and the gallery card's menu SHALL let the person set any of the four levels without adding a version. Confidential and restricted artifacts SHALL show a badge.

#### Scenario: Default
- **WHEN** a new canvas is made with the setting untouched
- **THEN** its envelope's classification is `internal`

#### Scenario: Changing the default
- **WHEN** the person sets "Classification of new artifacts" to Confidential and a canvas is made
- **THEN** its classification is `confidential`

#### Scenario: Marking an artifact confidential
- **WHEN** the person picks Confidential in the panel's menu
- **THEN** the envelope's classification is `confidential`, the version history is unchanged and the panel shows the badge

#### Scenario: Without advanced options
- **WHEN** advanced options are off and the person opens the menu of an app that is `internal`
- **THEN** the menu has no classification

#### Scenario: Undoing a mark without advanced options
- **WHEN** advanced options are off and the person opens the menu of a confidential artifact
- **THEN** the menu has the four levels

### Requirement: Libraries carry a classification
Each library SHALL have a classification with the artifact levels, `internal` when none was set, and a new library SHALL take the classification of new artifacts. The person SHALL set it from the Libraries page, with advanced options on or when the library is not `internal`.

#### Scenario: A library kept before
- **WHEN** a library saved before classifications existed is loaded
- **THEN** it is `internal`

#### Scenario: New content is confidential by default
- **WHEN** the classification of new artifacts is `confidential` and the person creates a library
- **THEN** the library is `confidential`
