//! An Excel workbook (`.xlsx`) as a Folha (design D6 of `office-import-templates`): the sheet
//! artifact the app already has, CSV with one `## Sheet: Name` block per worksheet, which the
//! grid shows as tabs and the Excel export writes back.
//!
//! calamine reads the cells; the package was already read under the import's limits, so it only
//! sees sizes that passed them. Values are imported as the workbook last saved them: formulas
//! are not evaluated (decision 6 of report 09 §15 leaves a formula engine for later) and are
//! counted for the import report, as are charts, pivot tables, comments and what lies past the
//! grid's limits.

use calamine::{Data, Reader, SheetType, Xlsx};

use super::package::Package;
use super::{Converted, ImportRefusal, Left, LeftKind};
use crate::chat::toolkit::sheets::to_csv;

/// What the grid shows comfortably; the rest is reported.
const MAX_SHEETS: usize = 50;
const MAX_ROWS: usize = 5_000;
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

/// A cell as the workbook shows its value: whole numbers without `.0`, dates as ISO text.
fn cell(value: &Data) -> String {
    match value {
        Data::Empty => String::new(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
        Data::DateTime(d) if d.is_datetime() => date(d.as_f64()),
        other => other.to_string(),
    }
}

/// A sheet's rows within the limits, without trailing empty rows and columns; the second value
/// says whether anything was cut.
fn rows(range: &calamine::Range<Data>) -> (Vec<Vec<String>>, bool) {
    let mut cut = range.height() > MAX_ROWS || range.width() > MAX_COLUMNS;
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
    cut &= !out.is_empty();
    (out, cut)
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
pub(super) fn convert(package: &Package, bytes: &[u8]) -> Result<Converted, ImportRefusal> {
    let mut workbook =
        Xlsx::new(std::io::Cursor::new(bytes)).map_err(|_| ImportRefusal::Damaged)?;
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
    let mut sheets = Vec::new();
    for name in worksheets.into_iter().take(MAX_SHEETS) {
        let Ok(range) = workbook.worksheet_range(&name) else {
            continue;
        };
        let (rows, cut) = rows(&range);
        if rows.is_empty() {
            continue;
        }
        if cut {
            left.add(LeftKind::Truncated, 1);
        }
        if let Ok(formulas) = workbook.worksheet_formula(&name) {
            let n = formulas
                .used_cells()
                .filter(|(_, _, f)| !f.is_empty())
                .count();
            left.add(LeftKind::Formulas, n as u32);
        }
        // A sheet name on one line, as the `## Sheet:` marker needs.
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        sheets.push((name, to_csv(&rows)));
    }
    count_left(package, &mut left)?;
    let content = match sheets.as_slice() {
        [] => String::new(),
        [(_, csv)] => csv.clone(),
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
    use crate::chat::toolkit::office_import::package::LIMITS;
    use rust_xlsxwriter::{Formula, Workbook};

    fn workbook() -> Vec<u8> {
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
            .write_formula(3, 1, Formula::new("=SUM(B2:B3)").set_result("1550"))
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
        let bytes = workbook();
        let package = Package::open(&bytes, &LIMITS).unwrap();
        let c = convert(&package, &bytes).unwrap();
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
    fn rows_past_the_limit_are_reported() {
        let mut wb = Workbook::new();
        let s = wb.add_worksheet();
        for r in 0..(MAX_ROWS as u32 + 10) {
            s.write_number(r, 0, f64::from(r)).unwrap();
        }
        let bytes = wb.save_to_buffer().unwrap();
        let package = Package::open(&bytes, &LIMITS).unwrap();
        let c = convert(&package, &bytes).unwrap();
        assert_eq!(c.content.lines().count(), MAX_ROWS);
        assert_eq!(c.left.list()[0].what, LeftKind::Truncated);
    }

    #[test]
    fn dates_read_as_iso_text() {
        assert_eq!(date(45_000.0), "2023-03-15");
        assert_eq!(date(45_000.5), "2023-03-15 12:00");
    }
}
