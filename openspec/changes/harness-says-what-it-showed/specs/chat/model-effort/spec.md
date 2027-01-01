## ADDED Requirements

### Requirement: A model is asked for an effort it takes
A request SHALL ask for the effort nearest to the wanted one among those that the catalog lists for the model, the lower of two as near, and for none where the model takes none.

#### Scenario: A model without the wanted level
- **WHEN** an answer with figures is checked and its model takes only low, high and max
- **THEN** the check asks for low, and runs

#### Scenario: A model the catalog does not know
- **WHEN** the catalog has no levels for the model
- **THEN** the request is the same as before
