# grounding/memory-retrieval Specification

## Purpose

Keep useful personal facts available within a predictable prompt budget and explain where they came from.

## Requirements

### Requirement: Bounded local recall
The app SHALL include a small priority core and retrieve additional applicable facts by local vectors and `recall`, respecting disabled memory and scope.

#### Scenario: Large collection
- **WHEN** a question concerns one of 500 facts outside the core
- **THEN** its match and the core fit in eight facts and the tool can find the match

### Requirement: Traceable corrections
The app SHALL migrate saved facts and preserve provenance across replacement without recalling old text.

#### Scenario: Correct a migrated fact
- **WHEN** a person corrects a fact saved in an earlier chat
- **THEN** the old source and text remain inspectable and only the correction is active in the original scope
