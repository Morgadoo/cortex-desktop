//! An Excel workbook (`.xlsx`) as a Folha (design D6 of `office-import-templates`): the sheet
//! artifact the app already has, CSV with one `## Sheet: Name` block per worksheet, which the
//! grid shows as tabs and the Excel export writes back.
//!
//! calamine reads the cells in a process of its own (`sheets/process.rs`); the package was
//! already read under the import's limits, so it only
//! sees sizes that passed them. A formula is kept when Cortex calculates it and gets the result
//! the file holds (`formulas.rs`); the others are imported as their last values and counted for
//! the import report, as are charts, pivot tables, comments and what lies past the grid's limits.

use calamine::{Cell, CellType, Data, Range, Reader, SheetType, Xlsx};

use super::formulas::{self, Worksheet};
use super::package::Package;
use super::{Converted, ImportRefusal, Left, LeftKind};
use crate::chat::toolkit::sheets::{held, process, to_csv, Held, Readers, MAX_ROWS};
use crate::support::archive::{Archive, Refusal, LIMITS};

/// What the grid shows comfortably; the rest is reported.
const MAX_SHEETS: usize = 50;
const MAX_COLUMNS: usize = 200;

/// An Excel date serial (the 1900 system) as ISO text: the date, and the time when there is one.
fn date(serial: f64) -> String {
    let base = chrono::NaiveDate::from_ymd_opt(1899, 12, 30).expect("a valid date");
    let seconds = (serial * 86_400.0).round() as i64;
    let Some(at) = base
        .and_hms_opt(0, 0, 0)
        .and_then(|d| d.checked_add_signed(chrono::Duration::seconds(seconds)))
    else {
        return serial.to_string();
    };
    if seconds % 86_400 == 0 {
        at.format("%Y-%m-%d").to_string()
    } else if seconds % 60 == 0 {
        at.format("%Y-%m-%d %H:%M").to_string()
    } else {
        at.format("%Y-%m-%d %H:%M:%S").to_string()
    }
}

/// A cell as the workbook shows its value: whole numbers without `.0`, dates as ISO text, and a
/// text that starts with `=` marked as one, so that it does not become a formula.
pub(super) fn cell(value: &Data) -> String {
    match value {
        Data::Empty => String::new(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
        Data::DateTime(d) if d.is_datetime() => date(d.as_f64()),
        Data::String(text) if text.trim_start().starts_with('=') => format!("'{text}"),
        other => other.to_string(),
    }
}

/// The cells within the limits, from the first place used; the second value says whether anything
/// was cut.
fn range<T: CellType>(held: Option<Held<T>>) -> (Range<T>, bool) {
    let Some(mut held) = held else {
        return Default::default();
    };
    let ((top, left), to) = (held.from, held.to);
    let within = |c: &Cell<T>| c.get_position().1 - left < MAX_COLUMNS as u32;
    held.cells.retain(within);
    // Before the others, so that a value there stays.
    held.cells.insert(0, Cell::new((top, left), T::default()));
    let cut = to.0 - top >= MAX_ROWS as u32 || to.1 - left >= MAX_COLUMNS as u32;
    (Range::from_sparse(held.cells).unwrap_or_default(), cut)
}

/// A sheet's rows, without trailing empty rows and columns.
fn rows(range: &Range<Data>) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = range
        .rows()
        .take(MAX_ROWS)
        .map(|r| r.iter().take(MAX_COLUMNS).map(cell).collect())
        .collect();
    while out.last().is_some_and(|r| r.iter().all(String::is_empty)) {
        out.pop();
    }
    let width = out
        .iter()
        .map(|r| r.iter().rposition(|c| !c.is_empty()).map_or(0, |i| i + 1))
        .max()
        .unwrap_or(0);
    for r in &mut out {
        r.truncate(width);
    }
    out
}

/// What the workbook holds that a sheet of values leaves out.
fn count_left(package: &Package, left: &mut Left) -> Result<(), ImportRefusal> {
    let names: Vec<String> = package.names().map(String::from).collect();
    let objects = names
        .iter()
        .filter(|n| {
            n.starts_with("xl/charts/chart")
                || n.starts_with("xl/pivotTables/")
                || n.starts_with("xl/embeddings/")
                || n.starts_with("xl/externalLinks/externalLink")
        })
        .count();
    left.add(LeftKind::Objects, objects as u32);
    for name in names
        .iter()
        .filter(|n| n.starts_with("xl/comments") || n.starts_with("xl/threadedComments/"))
    {
        if let Some(root) = package.xml(name)? {
            left.add(LeftKind::Comments, root.all("comment").count() as u32);
        }
    }
    Ok(())
}

/// The workbook in `bytes` (already read as `package`) as sheet content, with what it left out.
pub(super) fn convert(
    readers: &Readers,
    package: &Package,
    bytes: &[u8],
) -> Result<Converted, ImportRefusal> {
    // The package leaves out an entry marked as a link; calamine reads it.
    Archive::open(bytes, LIMITS)?.check()?;
    let mut converted: Converted = process::workbook(readers, process::IMPORT, bytes)?;
    count_left(package, &mut converted.left)?;
    Ok(converted)
}

/// What that process answers.
pub(in crate::chat::toolkit) fn answer(bytes: &[u8]) -> Option<Vec<u8>> {
    serde_json::to_vec(&read(bytes)).ok()
}

fn read(bytes: &[u8]) -> Result<Converted, Refusal> {
    let mut workbook = Xlsx::new(std::io::Cursor::new(bytes)).map_err(|_| Refusal::Unreadable)?;
    let mut left = Left::default();
    let worksheets: Vec<String> = workbook
        .sheets_metadata()
        .iter()
        .filter(|s| s.typ == SheetType::WorkSheet)
        .map(|s| s.name.clone())
        .collect();
    if worksheets.len() > MAX_SHEETS {
        left.add(LeftKind::Truncated, (worksheets.len() - MAX_SHEETS) as u32);
    }
    let (mut sheets, mut read, mut whole) = (Vec::new(), Vec::new(), true);
    let mut formulas = 0;
    for name in worksheets.into_iter().take(MAX_SHEETS) {
        let cells = workbook.worksheet_cells_reader(&name);
        let Ok(values) = cells.and_then(|mut c| held(|| c.next_cell())) else {
            let unread = name.replace(['\r', '\n'], " ") + " (could not be read)";
            sheets.push((unread, String::new()));
            left.add(LeftKind::Sheets, 1);
            whole = false;
            continue;
        };
        let all = values.as_ref().map_or(0, |v| v.to.0 - v.from.0 + 1);
        let (values, cut) = range(values);
        let rows = rows(&values);
        if rows.is_empty() {
            continue;
        }
        if cut {
            left.add(LeftKind::Truncated, 1);
            whole = false;
        }
        let cells = workbook.worksheet_cells_reader(&name);
        let found = cells
            .and_then(|mut c| held(|| c.next_formula()))
            .ok()
            .flatten();
        formulas += found.as_ref().map_or(0, |found| found.used);
        let (written, cut) = range(found);
        whole &= !cut;
        // The model gets the content alone, so the name says what was cut.
        let cut = (all > MAX_ROWS as u32).then(|| format!(" (first {MAX_ROWS} of {all} rows)"));
        // A sheet name on one line, as the `## Sheet:` marker needs.
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ") + &cut.unwrap_or_default();
        sheets.push((name.clone(), to_csv(&rows)));
        read.push(Worksheet {
            name,
            values,
            formulas: written,
        });
    }
    // A total over rows that were cut would be wrong.
    let kept = (whole && formulas > 0)
        .then(|| formulas::keep(&read, MAX_ROWS, MAX_COLUMNS))
        .flatten();
    let as_values = match kept {
        Some((rows, as_values)) => {
            for (sheet, (_, rows)) in sheets.iter_mut().zip(rows) {
                sheet.1 = to_csv(&rows);
            }
            as_values
        }
        None => formulas,
    };
    left.add(LeftKind::Formulas, as_values as u32);
    let content = match sheets.as_slice() {
        [] => String::new(),
        [(_, csv)] if whole => csv.clone(),
        many => many
            .iter()
            .map(|(name, csv)| format!("## Sheet: {name}\n{csv}"))
            .collect::<Vec<_>>()
            .join("\n\n"),
    };
    Ok(Converted {
        content,
        title: None,
        left,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_xlsxwriter::{Formula, Workbook};

    /// A budget whose total is `total`, saved as 1550, an empty sheet and notes.
    fn workbook(total: &str) -> Vec<u8> {
        let mut wb = Workbook::new();
        let budget = wb.add_worksheet();
        budget.set_name("Budget").unwrap();
        budget.write_string(0, 0, "Item").unwrap();
        budget.write_string(0, 1, "Cost").unwrap();
        budget.write_string(1, 0, "Rent, May").unwrap();
        budget.write_number(1, 1, 1200).unwrap();
        budget.write_string(2, 0, "Food").unwrap();
        budget.write_number(2, 1, 350).unwrap();
        budget.write_string(3, 0, "Total").unwrap();
        budget
            .write_formula(3, 1, Formula::new(total).set_result("1550"))
            .unwrap();
        wb.add_worksheet().set_name("Empty").unwrap();
        let notes = wb.add_worksheet();
        notes.set_name("Notes").unwrap();
        notes.write_string(0, 0, "Pay by the 5th").unwrap();
        notes.write_number(1, 0, 0.25).unwrap();
        wb.save_to_buffer().unwrap()
    }

    #[test]
    fn worksheets_become_sheet_blocks_with_values() {
        // A formula that Cortex does not calculate comes as its value and is counted.
        let bytes = workbook("=INDIRECT(\"B2\")+B3");
        let package = Package::open(&bytes, &LIMITS).unwrap();
        let c = convert(&Readers::default(), &package, &bytes).unwrap();
        assert_eq!(
            c.content,
            "## Sheet: Budget\nItem,Cost\n\"Rent, May\",1200\nFood,350\nTotal,1550\n\n## Sheet: Notes\nPay by the 5th\n0.25"
        );
        assert_eq!(
            c.left.list(),
            vec![super::super::LeftOut {
                what: LeftKind::Formulas,
                count: 1
            }]
        );
        // The grid and the Excel export read it back as two sheets.
        let sheets = crate::chat::sheets::split_sheets(&c.content, "x");
        assert_eq!(sheets.len(), 2);
    }

    #[test]
    fn worksheets_become_sheet_blocks_with_their_formulas() {
        let bytes = workbook("=SUM(B2:B3)");
        let package = Package::open(&bytes, &LIMITS).unwrap();
        let c = convert(&Readers::default(), &package, &bytes).unwrap();
        assert_eq!(
            c.content,
            "## Sheet: Budget\nItem,Cost\n\"Rent, May\",1200\nFood,350\nTotal,=SUM(B2:B3)\n\n## Sheet: Notes\nPay by the 5th\n0.25"
        );
        assert!(c.left.list().is_empty());
    }

    /// A sheet from D3 on, with formulas that Cortex can and cannot calculate.
    fn formulas() -> Vec<u8> {
        let mut wb = Workbook::new();
        let s = wb.add_worksheet();
        s.set_name("Costs").unwrap();
        s.write_string(2, 3, "Tiles").unwrap();
        s.write_number(2, 4, 12.5).unwrap();
        s.write_string(3, 3, "Paint").unwrap();
        s.write_number(3, 4, 7.5).unwrap();
        let mut put = |row: u32, formula: &str, result: &str| {
            let formula = Formula::new(formula).set_result(result);
            s.write_formula(row, 4, formula).unwrap();
        };
        put(4, "=SUM(E3:E4)", "20");
        put(5, "=_xlfn.IFS(E5>10,\"Over\",TRUE,\"Within\")", "Over");
        put(6, "=TODAY()", "45000");
        // Another result than Cortex's: the file was saved without calculating.
        put(7, "=E3*2", "99");
        put(8, "=WEBSERVICE(\"http://example.com\")", "7");
        put(9, "=INDIRECT(\"E3\")", "12.5");
        put(10, "=E9+1", "8");
        wb.save_to_buffer().unwrap()
    }

    #[test]
    fn a_formula_that_gives_the_file_s_result_is_kept_in_its_place() {
        let bytes = formulas();
        let package = Package::open(&bytes, &LIMITS).unwrap();
        let c = convert(&Readers::default(), &package, &bytes).unwrap();
        let sheets = crate::chat::sheets::rows_of(&c.content);
        let cell = |r: usize, c: usize| sheets[0].1[r][c].as_str();
        assert_eq!(cell(2, 3), "Tiles");
        assert_eq!(cell(2, 4), "12.5");
        assert_eq!(cell(4, 4), "=SUM(E3:E4)");
        assert_eq!(cell(5, 4), "=IFS(E5>10,\"Over\",TRUE,\"Within\")");
        assert_eq!(cell(6, 4), "=TODAY()");
        assert_eq!(cell(7, 4), "99");
        assert_eq!(cell(8, 4), "7");
        assert_eq!(cell(9, 4), "12.5");
        // It reads a cell that came as its value, and still gives the same.
        assert_eq!(cell(10, 4), "=E9+1");
        let left = super::super::LeftOut {
            what: LeftKind::Formulas,
            count: 3,
        };
        assert_eq!(c.left.list(), vec![left]);
    }

    #[test]
    fn a_text_that_starts_with_an_equals_sign_stays_a_text() {
        let mut wb = Workbook::new();
        let s = wb.add_worksheet();
        s.write_string(0, 0, "=1+1").unwrap();
        s.write_string(1, 0, "00123").unwrap();
        s.write_string(2, 0, "123").unwrap();
        let bytes = wb.save_to_buffer().unwrap();
        let package = Package::open(&bytes, &LIMITS).unwrap();
        let c = convert(&Readers::default(), &package, &bytes).unwrap();
        assert_eq!(c.content, "'=1+1\n00123\n123");
    }

    #[test]
    fn a_sheet_that_was_cut_keeps_no_formula() {
        let mut wb = Workbook::new();
        let s = wb.add_worksheet();
        let sum = Formula::new("=SUM(B1:B2)").set_result("3");
        s.write_formula(0, 0, sum).unwrap();
        for r in 0..(MAX_ROWS as u32 + 1) {
            s.write_number(r, 1, f64::from(r + 1)).unwrap();
        }
        let bytes = wb.save_to_buffer().unwrap();
        let package = Package::open(&bytes, &LIMITS).unwrap();
        let c = convert(&Readers::default(), &package, &bytes).unwrap();
        let begins = "## Sheet: Sheet1 (first 5000 of 5001 rows)\n3,1\n";
        assert!(c.content.starts_with(begins), "{}", &c.content[..80]);
        assert!(c.left.list().iter().any(|l| l.what == LeftKind::Formulas));
    }

    #[test]
    fn a_note_far_from_the_table_is_reported_and_the_table_imported() {
        let mut wb = Workbook::new();
        let s = wb.add_worksheet();
        s.write_string(0, 1, "Total").unwrap();
        // Left of the rest and past the rows that are read: the table keeps its place.
        s.write_string(6_000, 0, "below").unwrap();
        s.write_string(6_000, 16_383, "a note").unwrap();
        let bytes = wb.save_to_buffer().unwrap();
        let package = Package::open(&bytes, &LIMITS).unwrap();
        let c = convert(&Readers::default(), &package, &bytes).unwrap();
        assert_eq!(
            c.content,
            "## Sheet: Sheet1 (first 5000 of 6001 rows)\n,Total"
        );
        assert_eq!(c.left.list()[0].what, LeftKind::Truncated);
    }

    #[test]
    fn rows_past_the_limit_are_reported() {
        let mut wb = Workbook::new();
        let s = wb.add_worksheet();
        for r in 0..(MAX_ROWS as u32 + 10) {
            s.write_number(r, 0, f64::from(r)).unwrap();
        }
        let bytes = wb.save_to_buffer().unwrap();
        let package = Package::open(&bytes, &LIMITS).unwrap();
        let c = convert(&Readers::default(), &package, &bytes).unwrap();
        assert_eq!(c.content.lines().count(), 1 + MAX_ROWS);
        // It leaves as a workbook whose sheet has a name that Excel takes.
        let path = tempfile::tempdir().unwrap().keep().join("a.xlsx");
        crate::chat::toolkit::sheets::export(&c.content, "Plan", &path).unwrap();
        let back = std::fs::read(&path).unwrap();
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        let book = Xlsx::new(std::io::Cursor::new(back)).unwrap();
        assert_eq!(book.sheet_names(), ["Sheet1 (first 5000 of 5010 rows"]);
        assert_eq!(c.left.list()[0].what, LeftKind::Truncated);
    }

    #[test]
    fn a_sheet_that_could_not_be_read_is_reported_and_keeps_its_name() {
        // `bytes` with the sheet `last` ending in the middle of a cell.
        let import = |bytes: &[u8], last: &str| {
            let mut archive = Archive::open(bytes, LIMITS).unwrap();
            let mut left = LIMITS.total;
            let mut parts = Vec::new();
            for name in archive.names() {
                let mut data = archive.read(&name, &mut left).unwrap();
                if name.ends_with(last) {
                    let cell = data.windows(3).position(|w| w == b"<v>").unwrap();
                    data.truncate(cell + 3);
                }
                parts.push((name, data));
            }
            let parts: Vec<(&str, &[u8])> =
                parts.iter().map(|(n, d)| (n.as_str(), &d[..])).collect();
            let bytes = crate::support::archive::zip_of(&parts);
            let package = Package::open(&bytes, &LIMITS).unwrap();
            let c = convert(&Readers::default(), &package, &bytes).unwrap();
            let left = c.left.list();
            assert!(left
                .iter()
                .any(|l| (l.what, l.count) == (LeftKind::Sheets, 1)));
            c.content
        };
        assert_eq!(
            import(&workbook("=SUM(B2:B3)"), "sheet3.xml"),
            "## Sheet: Budget\nItem,Cost\n\"Rent, May\",1200\nFood,350\nTotal,1550\n\n## Sheet: Notes (could not be read)\n"
        );
        let mut alone = Workbook::new();
        let sheet = alone.add_worksheet().set_name("Sales").unwrap();
        sheet.write_number(0, 0, 1).unwrap();
        assert_eq!(
            import(&alone.save_to_buffer().unwrap(), "sheet1.xml"),
            "## Sheet: Sales (could not be read)\n"
        );
    }

    #[test]
    fn dates_read_as_iso_text() {
        assert_eq!(date(45_000.0), "2023-03-15");
        assert_eq!(date(45_000.5), "2023-03-15 12:00");
    }
}
