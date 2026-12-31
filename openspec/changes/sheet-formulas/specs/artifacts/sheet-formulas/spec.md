## ADDED Requirements

### Requirement: A cell that starts with = is a formula
In a sheet, a cell whose text starts with `=` SHALL be a formula, written with English function names, commas between values and decimal points, in the CSV that sheets are stored as. A cell that starts with `'=` SHALL be a text. A sheet without formulas SHALL behave as before.

#### Scenario: Totals and a warning
- **WHEN** a sheet has amounts, `=SUM(B2:B3)`, `=SUMIF(A2:A3,"Kitchen",B2:B3)` and `=IF(B4>1000,"Over","Within")`
- **THEN** the cells show the total, the kitchen's total and the word that applies

#### Scenario: Another sheet
- **WHEN** a sheet named "Summary" has `='Week 1'!B4` and the sheet "Week 1" exists
- **THEN** the cell shows that sheet's B4

#### Scenario: A formula cut by its CSV
- **WHEN** a CSV without quotes holds `=SUM(A1,B1)`, so that the cell has only `=SUM(A1`
- **THEN** the cell shows an error that says a parenthesis is not closed, and no sum

#### Scenario: A decimal comma
- **WHEN** a column holds `12,50` and `7,50` and a cell has their `SUM`
- **THEN** the cell shows 20

### Requirement: The grid shows values and edits formulas
The grid SHALL show each formula's calculated value, SHALL show the formula in the cell being edited, and SHALL recalculate the rest when a cell changes. The panel, the outputs list and the gallery's miniature SHALL show calculated values too.

#### Scenario: A change recalculates
- **WHEN** the person changes an amount and leaves the cell
- **THEN** the totals that depend on it show the new value

#### Scenario: Editing
- **WHEN** the person moves to a cell that shows 1550
- **THEN** the cell shows `=SUM(B2:B3)`, and 1550 again when they leave it unchanged

#### Scenario: Escape
- **WHEN** the person types in a cell and presses Escape
- **THEN** the cell has what it had before

### Requirement: Formula cells can be used without sight or a pointer
Every cell SHALL be reachable and editable by keyboard. A formula cell SHALL have an accessible name with its position, its value and that it is a formula. Errors and a sheet that is not calculated SHALL be announced.

#### Scenario: A screen reader on a total
- **WHEN** a screen reader reaches B4, a formula that gives 1550
- **THEN** its name says B4, 1550 and that it is a formula

### Requirement: Calculating has limits
Calculating SHALL happen away from the window's thread, in a process that is ended after 5 seconds. A sheet over 200 000 cells or 20 000 formulas SHALL NOT be calculated. In each case the sheet SHALL stay open with its formulas shown and one sentence that says why.

#### Scenario: Too large
- **WHEN** a sheet has 20 001 formulas
- **THEN** it shows its formulas and says that it is too large to calculate, with the limits

#### Scenario: A formula that ends the engine
- **WHEN** a cell holds `=YEAR(-1E+308)`
- **THEN** Cortex keeps running and the sheet says that it could not be calculated

### Requirement: Only listed functions are calculated
Only functions on a list, and references to the sheet's own workbook, SHALL be calculated or exported as formulas. No formula SHALL reach the network, run a program or read a file, in Cortex or in an exported workbook. A refused formula SHALL give an error with its reason, and SHALL be a text in the exported workbook.

#### Scenario: Reaching the network
- **WHEN** a sheet holds `=WEBSERVICE("http://example.com")` or `=HYPERLINK("http://example.com","a")`
- **THEN** the cell shows `#NAME?`, and the exported workbook has no such formula

#### Scenario: Another file and DDE
- **WHEN** a sheet holds `='[other.xlsx]S'!A1` or `=cmd|'/c calc'!A1`
- **THEN** the cell shows an error, and the exported workbook has no external link

### Requirement: Excel gets formulas with their results
The Excel export SHALL write each formula as a formula together with its calculated result. If the sheet cannot be calculated, nothing SHALL be written and the person SHALL be told why.

#### Scenario: A program that does not recalculate
- **WHEN** an exported workbook is read by a program that only reads saved results
- **THEN** it gets the values that the grid shows

#### Scenario: Formulas over ranges
- **WHEN** a sheet with `=SUM(A2:A4*B2:B4)` is exported and recalculated by another program
- **THEN** that program gets the value that the grid shows

### Requirement: CSV gets values
The CSV export and "Copy as CSV" SHALL write calculated values. A text that a spreadsheet would read as a formula SHALL be written with a `'` in front.

#### Scenario: A total
- **WHEN** a sheet with `=SUM(B2:B3)` is exported to CSV
- **THEN** the file has the total and no `=`

### Requirement: The assistant hears about errors
When a call of the assistant saves a sheet, its result SHALL name the cells that give an error, with the error, in at most ten entries, and SHALL add nothing when there is none.

#### Scenario: A wrong name
- **WHEN** the assistant saves a sheet where C5 is `=SOMA(C2:C4)`
- **THEN** the result names C5, `#NAME?` and that `SOMA` is not available

#### Scenario: No error
- **WHEN** every formula gives a value
- **THEN** the result is the one of a sheet without formulas
