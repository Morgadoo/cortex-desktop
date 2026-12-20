# agents/routine-suggestions Specification

## Purpose

Help people start a scheduled routine with suggestions relevant to their profile.

## Requirements

### Requirement: Agendado suggests routines for the person's profile
The routines Agendado suggests SHALL depend on the place chosen in the welcome. "Personal", and no place, SHALL get everyday routines: a morning summary, bills and deadlines, a weekly plan, local weather and something to read. "Work" and "Study" SHALL get their own lists. A suggestion SHALL be left out when the person already has a routine with its title, in English or in their language. A routine made from a suggestion SHALL be filled in the interface language.

#### Scenario: A personal profile
- **WHEN** a person who chose "Pessoal" opens Agendado
- **THEN** it suggests "Resumo da manhã", "Contas e prazos desta semana", "Planear a semana", "Tempo na minha zona" and "Algo para ler", and no AI-industry news

#### Scenario: A suggestion already used
- **WHEN** the person made "Resumo da manhã" from the suggestion
- **THEN** Agendado no longer suggests it
