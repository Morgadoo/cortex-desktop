## Purpose

Explain where time and money went in local requests and which steps failed.

## ADDED Requirements

### Requirement: Inspect performance
The page SHALL show 7 or 30 days of requests, tool use, median and slowest durations, failures, model replies, tokens, cost and median time to first output, preserving monthly chat totals by model and agent.

#### Scenario: Overlapping work
- **WHEN** several calls wait together
- **THEN** the five time categories sum to the measured request total and nested work adds no extra elapsed time

#### Scenario: Incomplete records
- **WHEN** a price or timing is missing
- **THEN** the page identifies unknown values, counts unpriced replies beside known cost and explains when separate timing became available

### Requirement: Local inspection
The page SHALL send nothing and expose no arguments, paths, addresses or raw errors.

#### Scenario: Inspect a request
- **WHEN** a person opens a request with the keyboard
- **THEN** its recorded steps appear without revealing confidential, temporary or deleted chat titles

#### Scenario: Locked storage
- **WHEN** encrypted data is locked
- **THEN** the page explains the lock without reading traces or claiming the history is empty
