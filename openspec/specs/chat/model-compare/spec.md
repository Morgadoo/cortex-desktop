# chat/model-compare Specification

## Purpose

Comparing several models on one prompt: their answers side by side, one of them kept, with no rating of models.

## Requirements

### Requirement: A comparison keeps one answer and rates no model

A comparison SHALL show each model's answer side by side under the model's name, and SHALL let the user keep one answer or discard all. Keeping an answer SHALL make its chat a normal chat and delete the others. The app SHALL NOT record which model won, show a leaderboard, or offer blind comparison.

#### Scenario: Keeping an answer

- **WHEN** the user compares two models and keeps the second answer
- **THEN** the second chat opens as a normal chat, the first is deleted, and nothing is recorded about either model

#### Scenario: No leaderboard

- **WHEN** the user types `/leader` in the composer
- **THEN** no leaderboard command is offered

#### Scenario: Model names are shown

- **WHEN** a comparison is open
- **THEN** each column is headed by its model's name and there is no blind toggle
