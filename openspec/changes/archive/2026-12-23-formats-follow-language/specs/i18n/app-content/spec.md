## MODIFIED Requirements

### Requirement: Dates are written as the language writes them
A calendar date shown to the person SHALL be written as the interface's language writes it, never as ISO and never in the language of the computer or of the web engine when that is another one. The computer's region SHALL refine it only when it is a region of the interface's language. The built-in models' notes SHALL be in the string catalog.

#### Scenario: A date in Portuguese
- **WHEN** a once-only task runs on 2026-12-18
- **THEN** its schedule shows 18/12/2026, not 2026-12-18

#### Scenario: A Portuguese interface on a computer in English
- **WHEN** the interface is in Portuguese and the computer's region is the United States
- **THEN** dates are written as 18/12/2026

## ADDED Requirements

### Requirement: Times follow the computer's clock
A time of day SHALL be written with 12 or 24 hours as the person chose in the desktop's settings. When there is no such choice it SHALL follow what is usual in the computer's region, and without a region what is usual in the interface's language.

#### Scenario: A desktop set to 24 hours
- **WHEN** the desktop's clock has 24 hours and the interface is in English
- **THEN** a reply written at two in the afternoon says "14:05"

#### Scenario: Nothing known about the computer
- **WHEN** the environment names no region and the interface is in Portuguese
- **THEN** the same reply says "14:05", not "02:05 PM"

### Requirement: Numbers, sizes and prices follow the language
Numbers, file sizes and prices of the interface SHALL use the separators of the interface's language, and a price SHALL put its currency where the language puts it, also inside a translated sentence. A cost above zero and under one cent SHALL say that it is under one cent.

#### Scenario: What a reply cost
- **WHEN** a reply cost 0.0031 dollars and the interface is in Portuguese
- **THEN** its line says "< 0,01 $"

#### Scenario: A sentence of the engine
- **WHEN** a reply stops at its limit of 5 dollars after spending 5.20
- **THEN** the Portuguese sentence has "5 $" and "5,20 $"

#### Scenario: A large count
- **WHEN** a chat used 12,345 tokens and the interface is in German
- **THEN** the count reads "12.345 tokens"
