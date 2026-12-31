# Sheets that calculate

## Why

A person asked for a spreadsheet for a renovation budget, with totals per room, differences and a warning, that keeps working when values change. The assistant made an app instead, and the CSV it exported gave 12 errors in 19 formulas in LibreOffice. Cortex's own sheet would not have done better: the grid does not calculate, and the Excel export writes `=SUM(...)` as text.

Roadmap phase: R8 (row R8.24 of `docs/plano-de-implementacao.md`, brought forward). Report 09, section 14, and decision B11, which had put formulas off.

## What Changes

- A cell of a sheet that starts with `=` is a formula. The stored format stays the CSV it is today.
- The grid shows the calculated value. The cell being edited shows its formula, and a change recalculates the rest.
- The Excel export writes real formulas with their results. The CSV export writes values.
- When the assistant creates or changes a sheet, the result of the call names the cells that give an error, and says nothing more when there is none.
- The Excel import keeps a formula when Cortex can calculate it and gets the result saved in the file. The others come as values and are counted, as today.
- Only the functions on a list are calculated or exported as formulas. None of them reaches the network, runs a program or reads a file.
- New dependency: `ironcalc_base` (MIT or Apache-2.0).

## Decision for the owner

The plan calls this an optional package. `design.md` gives the measured size and a recommendation. This change builds it in always, and says what making it a feature would take.

## Out of scope

- Formulas that fill several cells (`FILTER`, `SORT`, `UNIQUE`, `SEQUENCE`), names, `LET` and `LAMBDA`.
- Function names and separators in other languages.
- Charts, cell formats chosen by the person, conditional formatting, and moving references when a row is inserted.
- Showing calculated values to the assistant beyond the errors.
