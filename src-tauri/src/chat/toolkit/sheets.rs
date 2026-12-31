//! Spreadsheets, as in Vibe Work: the model creates and edits tables as `sheet` canvases (CSV),
//! the user edits them as a grid, and they download as Excel workbooks. Uploaded `.xlsx`,
//! `.xls` and `.ods` files are read into CSV so the model can analyse them (with `run_code` for
//! anything heavy).

use calamine::{open_workbook_auto_from_rs, Cell, CellType, Data, Reader, Sheets};
use calamine::{Xls, XlsOptions};

use crate::chat::error::ChatError;
use crate::support::archive::{Archive, Limits, Refusal, LIMITS, OLE};

mod cells;
mod engine;
mod files;
mod kinds;
pub(in crate::chat::toolkit) mod process;
mod report;
mod rules;

pub(in crate::chat) use engine::{Rows, Value};
pub(in crate::chat) use files::export;
#[cfg(test)]
pub(in crate::chat) use files::write_workbook;
pub(in crate::chat) use process::calculate;
pub(crate) use process::maybe_run;
pub use process::Readers;
pub(in crate::chat) use report::{errors, values, with_values, SheetValues};

/// Rows read from an uploaded workbook, per sheet.
pub(in crate::chat::toolkit) const MAX_ROWS: usize = 5_000;
/// Cells up to which every line of a sheet has all its columns. Past them a line ends at its last
/// value, or one note far to the right would be millions of commas.
const PADDED: usize = 2_000_000;
/// Cells that calamine may build for an old `.xls`: a full sheet has 17 million.
const XLS_CELLS: usize = 40_000_000;

/// What a workbook may unpack to. One sheet may take all of it: a part is not kept in memory, and
/// a sheet of a million rows is an ordinary file.
const WORKBOOK: Limits = Limits {
    part: LIMITS.total,
    ..LIMITS
};

/// Parses CSV (quoted fields, embedded commas, quotes and newlines) into rows.
pub(in crate::chat) fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

pub(in crate::chat::toolkit) fn to_csv(rows: &[Vec<String>]) -> String {
    let mut lines: Vec<String> = rows
        .iter()
        .map(|r| r.iter().map(|v| csv_field(v)).collect::<Vec<_>>().join(","))
        .collect();
    // An empty first line would be trimmed when the sheet is read, and every row would move up
    // under the formulas that name them.
    if let Some(first) = lines.first_mut().filter(|l| l.trim().is_empty()) {
        *first = "\"\"".into();
    }
    lines.join("\n")
}

/// A sheet canvas's content: the CSV, unwrapped from a ```csv fence if the model added one.
pub(in crate::chat::toolkit) fn sheet_csv(content: &str) -> String {
    let trimmed = content.trim();
    trimmed
        .strip_prefix("```csv")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|rest| rest.trim_end().strip_suffix("```"))
        .map_or(trimmed, str::trim)
        .to_string()
}

/// The sheets of a sheet canvas: `## Sheet: Name` starts each; content without one is one sheet.
pub(in crate::chat) fn split_sheets(content: &str, fallback_name: &str) -> Vec<(String, String)> {
    let text = sheet_csv(content);
    if !text
        .lines()
        .any(|l| l.trim_start().starts_with("## Sheet:"))
    {
        return vec![(fallback_name.to_string(), text)];
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.trim_start().strip_prefix("## Sheet:") {
            out.push((name.trim().to_string(), String::new()));
        } else if let Some((_, csv)) = out.last_mut() {
            csv.push_str(line);
            csv.push('\n');
        }
    }
    out.into_iter()
        .map(|(n, c)| (n, c.trim().to_string()))
        .collect()
}

/// The sheets of a sheet canvas with their cells. One without a name is `Sheet1` to formulas,
/// in the grid as in an export.
pub(in crate::chat) fn rows_of(content: &str) -> Vec<engine::Rows> {
    split_sheets(content, "Sheet1")
        .into_iter()
        .map(|(name, csv)| (name, parse_csv(&csv)))
        .collect()
}

/// What the sheets called `names` are called in a workbook: at most 31 characters, without those
/// that Excel refuses, and no two alike.
fn workbook_names<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut used: Vec<String> = Vec::new();
    for (i, name) in names.enumerate() {
        let clean: String = name
            .chars()
            .filter(|c| !"[]:*?/\\".contains(*c) && !c.is_control())
            .collect();
        let clean: String = clean.trim().trim_matches('\'').chars().take(31).collect();
        let clean = clean.trim().trim_end_matches('\'').to_string();
        let taken = |n: &String| used.iter().any(|u| u.to_lowercase() == n.to_lowercase());
        let numbered = (i + 1..).map(|n| format!("Sheet{n}"));
        let name = std::iter::once(clean)
            .filter(|n| !n.is_empty())
            .chain(numbered)
            .find(|n| !taken(n));
        used.push(name.unwrap_or_default());
    }
    used
}

/// What a sheet holds, without the empty cells between: those of its first [`MAX_ROWS`] rows, the
/// first and last place used in all of it, and how many are used.
pub(in crate::chat::toolkit) struct Held<T: CellType> {
    pub(in crate::chat::toolkit) cells: Vec<Cell<T>>,
    pub(in crate::chat::toolkit) from: (u32, u32),
    pub(in crate::chat::toolkit) to: (u32, u32),
    pub(in crate::chat::toolkit) used: usize,
}

/// Takes the cells one by one; `None` when none is used.
pub(in crate::chat::toolkit) fn held<T: CellType + Into<U>, U: CellType, E>(
    mut next: impl FnMut() -> Result<Option<Cell<T>>, E>,
) -> Result<Option<Held<U>>, E> {
    let mut held = Held {
        cells: Vec::new(),
        from: (u32::MAX, u32::MAX),
        to: (0, 0),
        used: 0,
    };
    while let Some(cell) = next()? {
        let (at, value) = (cell.get_position(), cell.get_value());
        if *value == T::default() {
            continue;
        }
        held.used += 1;
        held.from = (at.0.min(held.from.0), at.1.min(held.from.1));
        held.to = (at.0.max(held.to.0), at.1.max(held.to.1));
        if at.0 - held.from.0 < MAX_ROWS as u32 {
            held.cells.push(Cell::new(at, value.clone().into()));
        }
    }
    let within = |c: &Cell<U>| c.get_position().0 - held.from.0 < MAX_ROWS as u32;
    held.cells.retain(within);
    Ok((held.used > 0).then_some(held))
}

/// The cells as rows of text.
fn grid(held: &Held<Data>) -> Vec<Vec<String>> {
    let height = ((held.to.0 - held.from.0) as usize + 1).min(MAX_ROWS);
    let width = (held.to.1 - held.from.1) as usize + 1;
    let least = if height * width <= PADDED { width } else { 0 };
    let mut rows = vec![vec![String::new(); least]; height];
    for cell in &held.cells {
        let (row, column) = cell.get_position();
        let row = &mut rows[(row - held.from.0) as usize];
        let column = (column - held.from.1) as usize;
        row.resize(row.len().max(column + 1), String::new());
        row[column] = match cell.get_value() {
            Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
            other => other.to_string(),
        };
    }
    rows
}

/// Reads a workbook (`.xlsx`, `.xlsb`, `.xls`, `.ods`) into CSV text per sheet, for the model, in
/// a process of its own; the third text says what is missing. Call it from a blocking task.
pub(in crate::chat) fn read_workbook(
    readers: &Readers,
    bytes: &[u8],
) -> Result<Vec<(String, String, Option<String>)>, ChatError> {
    let sheets: Vec<_> = process::workbook(readers, process::READ, bytes)?;
    if sheets.is_empty() {
        return Err(ChatError::Invalid("The spreadsheet is empty.".into()));
    }
    Ok(sheets)
}

/// What that process answers.
fn answer(bytes: &[u8]) -> Option<Vec<u8>> {
    serde_json::to_vec(&read(bytes)).ok()
}

fn read(bytes: &[u8]) -> Result<Vec<(String, String, Option<String>)>, Refusal> {
    let data = std::io::Cursor::new(bytes);
    let opened = if bytes.starts_with(&OLE) {
        // An old `.xls` is not compressed, so the size of the file is what is limited. No other
        // reader may try it: a ZIP can follow such a beginning and would go unchecked.
        if bytes.len() > WORKBOOK.file {
            return Err(Refusal::TooLarge);
        }
        let mut options = XlsOptions::default();
        options.max_cells = XLS_CELLS;
        Xls::new_with_options(data, options).ok().map(Sheets::Xls)
    } else {
        Archive::open(bytes, WORKBOOK)?.check()?;
        open_workbook_auto_from_rs(data).ok()
    };
    let mut workbook = opened.ok_or(Refusal::Unreadable)?;
    let mut out = Vec::new();
    for calamine::Sheet { name, typ, .. } in workbook.sheets_metadata().to_vec() {
        let sheet = match &mut workbook {
            Sheets::Xlsx(book) => {
                let cells = book.worksheet_cells_reader(&name);
                cells.and_then(|mut c| held(|| c.next_cell())).ok()
            }
            Sheets::Xlsb(book) => {
                let cells = book.worksheet_cells_reader(&name);
                cells.and_then(|mut c| held(|| c.next_cell())).ok()
            }
            // These built all their cells when they were opened.
            book => {
                let range = book.worksheet_range(&name).unwrap_or_default();
                let mut cells = range.used_cells();
                let mut next = || {
                    let (row, column, value) = cells.next()?;
                    Some(Cell::new((row as u32, column as u32), value.clone()))
                };
                held(|| Ok::<_, Refusal>(next())).ok()
            }
        };
        if let Some(Some(sheet)) = sheet {
            let rows = (sheet.to.0 - sheet.from.0) as usize + 1;
            let cut = (rows > MAX_ROWS).then(|| format!("first {MAX_ROWS} of {rows} rows"));
            out.push((name, to_csv(&grid(&sheet)), cut));
        } else if sheet.is_none() && typ == calamine::SheetType::WorkSheet {
            out.push((name, String::new(), Some("could not be read".into())));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_round_trips_quotes_commas_and_newlines() {
        let text = "Name,Note,Amount\nAna,\"Says \"\"hi\"\", ok\",12.5\nRui,\"two\nlines\",3\n";
        let rows = parse_csv(text);
        assert_eq!(
            rows,
            vec![
                vec!["Name".to_string(), "Note".into(), "Amount".into()],
                vec!["Ana".into(), "Says \"hi\", ok".into(), "12.5".into()],
                vec!["Rui".into(), "two\nlines".into(), "3".into()],
            ]
        );
        assert_eq!(parse_csv(&to_csv(&rows)), rows);
        assert_eq!(sheet_csv("```csv\na,b\n1,2\n```"), "a,b\n1,2");
    }

    #[test]
    fn an_empty_first_row_keeps_its_place() {
        let rows = vec![vec![String::new()], vec!["=A1".to_string()]];
        let back = rows_of(&to_csv(&rows));
        assert_eq!(back[0].1, rows);
    }

    #[test]
    fn several_sheets_split_and_save_together() {
        let content = "```csv\n## Sheet: Budget\nItem,Cost\nRent,1200\n\n## Sheet: Notes\nNote\nPay by the 5th\n```";
        let sheets = split_sheets(content, "Plan");
        assert_eq!(
            sheets,
            vec![
                ("Budget".to_string(), "Item,Cost\nRent,1200".to_string()),
                ("Notes".to_string(), "Note\nPay by the 5th".to_string())
            ]
        );
        assert_eq!(
            split_sheets("a,b\n1,2", "Plan"),
            vec![("Plan".to_string(), "a,b\n1,2".to_string())]
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plan.xlsx");
        let rows: Vec<(String, Vec<Vec<String>>)> = sheets
            .iter()
            .map(|(n, c)| (n.clone(), parse_csv(c)))
            .collect();
        write_workbook(&path, &rows).unwrap();
        let back = read_workbook(
            &Readers::default(),
            &crate::chat::at_rest::read(&path).unwrap(),
        )
        .unwrap();
        assert_eq!(
            back.iter().map(|(n, ..)| n.as_str()).collect::<Vec<_>>(),
            ["Budget", "Notes"]
        );
        assert_eq!(back[1].1, "Note\nPay by the 5th");
    }

    #[test]
    fn writes_and_reads_back_a_workbook() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("budget.xlsx");
        let rows = parse_csv("Item,Cost\nRent,1200\nFood,350.5\n");
        write_workbook(&path, &[("Budget: May".to_string(), rows)]).unwrap();
        let sheets = read_workbook(
            &Readers::default(),
            &crate::chat::at_rest::read(&path).unwrap(),
        )
        .unwrap();
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].0, "Budget May");
        assert_eq!(sheets[0].1, "Item,Cost\nRent,1200\nFood,350.5");
        assert!(read_workbook(&Readers::default(), b"not a workbook").is_err());
    }

    /// From C3 on: a date, a formula, merged cells, an empty row, quotes and a number with cents.
    fn ordinary() -> rust_xlsxwriter::Workbook {
        use rust_xlsxwriter::{Format, Formula};
        let mut book = rust_xlsxwriter::Workbook::new();
        let sheet = book.add_worksheet();
        let day = Format::new().set_num_format("yyyy-mm-dd");
        sheet
            .merge_range(2, 2, 2, 4, "Works, \"May\"", &Format::new())
            .unwrap();
        sheet.write_with_format(4, 2, 46_000, &day).unwrap();
        sheet.write_number(4, 3, 12.5).unwrap();
        let sum = Formula::new("=D5*2").set_result("25");
        sheet.write_formula(5, 4, sum).unwrap();
        sheet.write_boolean(6, 2, true).unwrap();
        book
    }

    #[test]
    fn an_ordinary_workbook_reads_as_it_always_has() {
        let bytes = ordinary().save_to_buffer().unwrap();
        // What `worksheet_range`, which builds every cell, gives.
        let mut whole = open_workbook_auto_from_rs(std::io::Cursor::new(&bytes[..])).unwrap();
        let range = whole.worksheet_range("Sheet1").unwrap();
        assert_eq!(range.start(), Some((2, 2)));
        assert_eq!((range.height(), range.width()), (5, 3));
        let day = range.get_value((4, 2)).unwrap().to_string();
        let sheets = read_workbook(&Readers::default(), &bytes).unwrap();
        assert_eq!(
            sheets[0].1,
            format!("\"Works, \"\"May\"\"\",,\n,,\n{day},12.5,\n,,25\ntrue,,")
        );
    }

    #[test]
    fn a_note_far_from_the_table_does_not_stop_a_sheet_from_opening() {
        let mut book = rust_xlsxwriter::Workbook::new();
        let sheet = book.add_worksheet();
        for row in 0..6_000 {
            sheet.write_number(row, 0, row).unwrap();
        }
        // All the cells between would take 3 GB, and the process gets 2.
        sheet.write_string(1, 16_383, "a note").unwrap();
        let bytes = book.save_to_buffer().unwrap();
        let sheets = read_workbook(&Readers::default(), &bytes).unwrap();
        let lines: Vec<&str> = sheets[0].1.lines().collect();
        assert_eq!(lines.len(), MAX_ROWS);
        // Past two million cells a line ends at its last value.
        assert_eq!((lines[0], lines[4_999]), ("0", "4999"));
        assert_eq!(lines[1], format!("1{}a note", ",".repeat(16_383)));
    }

    #[test]
    fn a_sheet_says_how_much_of_it_was_read_and_one_that_was_not_is_named() {
        use crate::support::archive::zip_of;
        let mut book = rust_xlsxwriter::Workbook::new();
        for rows in [MAX_ROWS as u32, 12_000, 1] {
            let sheet = book.add_worksheet();
            for row in 0..rows {
                sheet.write_number(row + 3, 0, row).unwrap();
            }
        }
        // A sheet of charts has no cells, and nothing of it is missing.
        let mut chart = rust_xlsxwriter::Chart::new(rust_xlsxwriter::ChartType::Bar);
        chart.add_series().set_values("Sheet3!$A$4:$A$4");
        let charts = book.add_chartsheet();
        charts.insert_chart(0, 0, &chart).unwrap();
        let bytes = book.save_to_buffer().unwrap();
        let read = |bytes: &[u8]| read_workbook(&Readers::default(), bytes).unwrap();
        let said = |sheets: &[(String, String, Option<String>)]| {
            let said = |s: &(String, String, Option<String>)| s.2.clone().unwrap_or_default();
            sheets.iter().map(said).collect::<Vec<_>>()
        };
        let sheets = read(&bytes);
        assert_eq!(said(&sheets), ["", "first 5000 of 12000 rows", ""]);
        assert_eq!(sheets[1].1.lines().count(), MAX_ROWS);

        // The third ends in the middle of a cell.
        let mut archive = Archive::open(&bytes, WORKBOOK).unwrap();
        let mut left = WORKBOOK.total;
        let mut parts: Vec<_> = archive
            .names()
            .into_iter()
            .map(|n| (n.clone(), archive.read(&n, &mut left).unwrap()))
            .collect();
        let third = parts
            .iter_mut()
            .find(|(n, _)| n.ends_with("sheet3.xml"))
            .unwrap();
        let cell = third.1.windows(3).position(|w| w == b"<v>").unwrap();
        third.1.truncate(cell + 3);
        let parts: Vec<(&str, &[u8])> = parts.iter().map(|(n, d)| (n.as_str(), &d[..])).collect();
        let sheets = read(&zip_of(&parts));
        assert_eq!(
            said(&sheets),
            ["", "first 5000 of 12000 rows", "could not be read"]
        );
        assert_eq!((&sheets[2].0[..], &sheets[2].1[..]), ("Sheet3", ""));
    }

    #[test]
    fn a_workbook_that_somebody_made_to_fill_the_memory_is_refused() {
        let said =
            |bytes: &[u8]| String::from(read_workbook(&Readers::default(), bytes).unwrap_err());
        let letters = vec![b'a'; 2 * 1024 * 1024];
        let bomb = crate::support::archive::zip_of(&[("xl/sharedStrings.xml", &letters)]);
        assert_eq!(said(&bomb), "The file is too large to read.");
        assert_eq!(said(b"not a workbook"), "The file is damaged.");
        // An old `.xls`: its size is limited, and what follows its beginning is not read as a ZIP.
        let mut workbook = rust_xlsxwriter::Workbook::new();
        workbook.add_worksheet().write_number(0, 0, 1).unwrap();
        let workbook = workbook.save_to_buffer().unwrap();
        assert!(read_workbook(&Readers::default(), &workbook).is_ok());
        let mut old = [&OLE[..], &workbook].concat();
        assert_eq!(said(&old), "The file is too large or damaged.");
        old.resize(WORKBOOK.file + 1, 0);
        assert_eq!(said(&old), "The file is too large to read.");
    }
}
