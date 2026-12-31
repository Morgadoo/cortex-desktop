## MODIFIED Requirements

### Requirement: An Excel file is imported as a sheet
Cortex SHALL import a `.xlsx` file as a new Folha (type `sheet`, CSV source), one `## Sheet:` block per worksheet that has values, in the workbook's order. A formula SHALL be kept when Cortex can calculate it and gets the result saved in the file; any other SHALL be imported as its last saved value. If the import's limits cut a sheet, every formula SHALL be imported as its value.

#### Scenario: Two worksheets
- **WHEN** a workbook with the sheets "Budget" and "Notes" is imported
- **THEN** a sheet artifact is created whose content has a `## Sheet: Budget` block and a `## Sheet: Notes` block with their cells as CSV

#### Scenario: A formula
- **WHEN** a cell holds `=SUM(B2:B3)` whose saved value is 1550, and the cells add up to 1550
- **THEN** the cell holds `=SUM(B2:B3)` and the import report does not count it

#### Scenario: A formula that Cortex does not calculate
- **WHEN** a cell holds a formula with a function that is not on Cortex's list and whose saved value is 7
- **THEN** the cell reads 7 and the import report counts one formula imported as its value

#### Scenario: A different result
- **WHEN** a formula's saved value is not the one that Cortex calculates
- **THEN** the cell has the saved value and the import report counts it

### Requirement: The import says what it did not bring
After an import the window SHALL say that the file was imported and, when anything was left out (comments, footnotes, headers and footers, tracked changes, linked or unusable images, charts and embedded objects, macros, formulas that came as values, parts past the limits), list each in a whole sentence, and SHALL say that the original file is kept with the artifact.

#### Scenario: A Word file with comments
- **WHEN** a Word file with two comments and a header is imported
- **THEN** the window says "2 comments were not imported." and "Headers and footers were not imported."

#### Scenario: Formulas and macros
- **WHEN** a workbook with three formulas that Cortex does not calculate and a macro is imported
- **THEN** the window says "3 formulas were imported as their values." and that the macros were not imported and never run
