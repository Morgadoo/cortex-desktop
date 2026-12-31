# Design

All new code is in the `toolkit` layer (`src-tauri/src/chat/toolkit/sheets/`), with one command in `commands`.

## D1. Calculated in a process of its own

The engine is `ironcalc_base` 0.10.0. It has no code that opens a file, a connection or a program. It can, however, end the process it runs in:

- `=YEAR(-1E+308)` and 16 other functions panic on extreme values, and release builds abort on a panic.
- A few thousand nested parentheses overflow the stack, which no Rust code can catch.
- A thread that calculates for too long cannot be stopped.

So Cortex starts its own executable with one argument, sends the sheet on standard input and reads the result from standard output. The mode is checked before anything else at start: it opens no data folder, no keychain and no window. A sheet that ends the process costs a sentence on the screen and nothing else.

Limits, all checked in Rust:

| What | Limit | Beyond it |
|---|---|---|
| Cells in all sheets | 200 000 | The sheet is not calculated, and says so |
| Formulas | 20 000 | The same |
| Time | 5 s, then the process is ended | The same |
| Memory (Linux) | 1 GiB | The same |
| One formula | 8 192 characters, 64 levels (Excel's own limits) | That cell gives an error |

macOS and Windows have the time limit and not the memory limit: a formula that doubles a text over and over could take several GiB for up to 5 s there. No approval is asked, because nothing leaves the sheet. A sheet with no formula starts no process.

## D2. An allow-list, on the parsed formula

The formula is parsed and every part must be on a list: numbers, texts, references to this workbook's sheets, ranges, operators, and named functions with the number of values each takes. A list of forbidden names would miss the next function Excel adds. Left out on purpose: `WEBSERVICE`, `HYPERLINK`, `RTD`, `INDIRECT` (it can name another file through a text), `CELL`, `INFO`, and everything that fills several cells. DDE and references to other files do not parse, or name a sheet that is not there.

The number of values is checked because Excel calls a file damaged when a function has too few.

A refused formula gives an error in its cell with the reason. In the exported workbook it is a text, marked so that editing the cell does not turn it into a formula.

## D3. What a cell means

Formulas are written in English, with commas and decimal points, whatever the interface's language, so a sheet means the same on every computer.

- Numbers: `1200`, `1 200`, `1,234.50`, `€300`, `300 €`, `12%`. A decimal comma is read when it can mean nothing else (`12,50`, `1.234,56`): otherwise `SUM` would skip it without a word.
- Dates: only `2026-12-31`. `5/3/2026` stays a text, because it is two dates.
- `'=text` is a text that starts with `=`.
- Date results show as `2026-12-31`, and the difference of two dates as a number of days.
- An amount that is not whole shows its cents even when the cells it comes from have none.

A cell that is not a formula always shows what was typed.

## D4. Excel

`rust_xlsxwriter` writes each formula with its result. A formula that works on whole ranges (`SUM(A1:A9*B1:B9)`) is written as an array formula of one cell; as an ordinary one, Excel and LibreOffice would take a single cell of each range. Sheet names that Excel does not accept are changed in the formulas too.

If the sheet cannot be calculated, the export stops and says why. A file with zeros for results would be worse.

A sheet with no formula is written as before.

## D5. CSV holds values

Formulas in a CSV depend on the reader's language: a Portuguese spreadsheet expects `;` and `SOMA`. That is what gave the 12 errors in 19 formulas. Many programs that read CSV do not calculate at all, and a CSV with formulas is the usual way to carry a harmful one. "Copy as CSV" and "Open in Google Sheets" give values for the same reasons, and the second says that Excel keeps the formulas.

A text that a spreadsheet would take for a formula (it starts with `=`, `+`, `-` or `@` and is not a number) gets a `'` in front, as in the activity log's export, which does not change.

"Copy to repository" still writes the stored CSV: there it is the source.

## D6. The assistant

After a call that saves a sheet, the result has `errors` when there are any: at most ten cells, each with its code and, when there is one, the reason. Cells that are wrong only because of another are counted, not listed. The tool's text says that a sheet calculates, and how formulas are written.

## D7. Import

A formula is kept when it passes D2 and Cortex gets the result that the file holds. `TODAY`, `NOW`, `RAND` and `RANDBETWEEN` have no result to compare and are kept. If a sheet was cut by the import's limits, all formulas come as values, because a total over missing rows would be wrong. When formulas are kept, cells stay in the rows and columns they had.

## D8. The grid

The cells stay editable by keyboard as they are: Tab, Enter and typing. Escape puts back what the cell had. Each formula cell has a name for screen readers with its position, its value and the word "formula", also while its text shows the formula. A line under the grid says which cells give an error, or why nothing was calculated, and is announced.

## D9. Size

To be measured on the release binary before and after, in this file.
