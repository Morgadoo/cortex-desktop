//! A sheet as the files people take away: an Excel workbook with real formulas and their
//! results, or a CSV with values only (designs D4 and D5 of `sheet-formulas`).

use std::collections::HashMap;
use std::path::Path;

use rust_xlsxwriter::{Format, Formula as ExcelFormula, Workbook, Worksheet, XlsxError};

use super::cells::{excel_format, formula_of, shown, typed, Typed};
use super::engine::{Formula, Rows, Value};
use super::process::{calculate_as, NotCalculated};
use super::{rows_of, split_sheets, to_csv, workbook_names};
use crate::chat::error::ChatError;

/// The errors that a workbook may hold as a result.
const EXCEL_ERRORS: [&str; 7] = [
    "#DIV/0!", "#N/A", "#NAME?", "#NULL!", "#NUM!", "#REF!", "#VALUE!",
];

impl Value {
    /// The value as the grid and a CSV show it.
    pub(in crate::chat) fn text(&self) -> String {
        match self {
            Self::Number(n, kind) => shown(*n, *kind),
            Self::Text(text) | Self::Error(text) => text.clone(),
            Self::Bool(true) => "TRUE".into(),
            Self::Bool(false) => "FALSE".into(),
        }
    }

    /// The value as a workbook keeps it beside its formula.
    fn saved(&self) -> String {
        match self {
            Self::Number(n, _) => format!("{n:?}"),
            Self::Error(code) if !EXCEL_ERRORS.contains(&code.as_str()) => "#VALUE!".into(),
            other => other.text(),
        }
    }
}

/// Saves the sheet canvas `content` at `path`: its first sheet's values when that is a `.csv`,
/// every sheet as a workbook otherwise. A sheet that cannot be calculated is not saved.
pub(in crate::chat) fn export(content: &str, title: &str, path: &Path) -> Result<(), ChatError> {
    let sheets = rows_of(content);
    // One sheet without a name takes the title's.
    let titles = split_sheets(content, title);
    let names = workbook_names(titles.iter().map(|(name, _)| name.as_str()));
    let csv = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
    if csv {
        let text = first_values(&sheets, &names)?;
        return crate::chat::at_rest::write(path, text).map_err(ChatError::internal);
    }
    write(&path.with_extension("xlsx"), &sheets, &names)
}

fn formulas_of(sheets: &[Rows], names: &[String]) -> Result<Vec<Formula>, ChatError> {
    let refused = |why: NotCalculated| ChatError::Invalid(why.sentence().into());
    calculate_as(sheets, names).map_err(refused)
}

/// The first sheet as CSV with the value of each formula: programs read formulas in the language
/// of their computer, or not at all.
fn first_values(sheets: &[Rows], names: &[String]) -> Result<String, ChatError> {
    let formulas = formulas_of(sheets, names)?;
    let mut rows = sheets.first().map(|(_, r)| r.clone()).unwrap_or_default();
    for f in formulas.iter().filter(|f| f.sheet == 0) {
        rows[f.row][f.column] = f.value.text();
    }
    for cell in rows.iter_mut().flatten() {
        if runs(cell) {
            cell.insert(0, '\'');
        }
    }
    Ok(to_csv(&rows))
}

/// Whether a spreadsheet that opens `cell` in a CSV would take it for a formula.
fn runs(cell: &str) -> bool {
    let text = cell.trim_start();
    text.starts_with(['=', '+', '-', '@'])
        && text.trim_end().chars().count() > 1
        && matches!(typed(text), Typed::Text(_))
}

/// [`write`] with the sheets' own names.
#[cfg(test)]
pub(in crate::chat) fn write_workbook(path: &Path, sheets: &[Rows]) -> Result<(), ChatError> {
    let names = workbook_names(sheets.iter().map(|(name, _)| name.as_str()));
    write(path, sheets, &names)
}

/// Writes sheets into one workbook, in order: numbers stay numbers, formulas stay formulas with
/// their results, each first row is a bold header.
fn write(path: &Path, sheets: &[Rows], names: &[String]) -> Result<(), ChatError> {
    let mut formulas: HashMap<(usize, usize, usize), Formula> = formulas_of(sheets, names)?
        .into_iter()
        .map(|f| ((f.sheet, f.row, f.column), f))
        .collect();
    // Without formulas a workbook is as it always was: what is not a plain number is a text.
    let calculated = !formulas.is_empty();
    let mut workbook = Workbook::new();
    for (i, ((_, rows), name)) in sheets.iter().zip(names).enumerate() {
        let sheet = workbook.add_worksheet();
        sheet.set_name(name).map_err(ChatError::internal)?;
        // An empty text is a result, not a missing one, which would be saved as 0.
        sheet.set_formula_result_default("");
        let mut widths: Vec<usize> = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            for (c, text) in row.iter().enumerate() {
                let formula = formulas.remove(&(i, r, c));
                let long = match &formula {
                    Some(f) => f.value.text().chars().count(),
                    None => text.chars().count(),
                };
                if widths.len() <= c {
                    widths.resize(c + 1, 0);
                }
                widths[c] = widths[c].max(long);
                let at = (r as u32, c as u16);
                match formula {
                    Some(f) => write_formula(sheet, at, text, &f),
                    None if calculated => write_typed(sheet, at, text),
                    None => write_plain(sheet, at, text),
                }
                .map_err(ChatError::internal)?;
            }
        }
        let header = rows.first().map_or(0, Vec::len);
        for (c, longest) in widths.into_iter().take(header).enumerate() {
            sheet
                .set_column_width(c as u16, (longest.clamp(6, 50) + 2) as f64)
                .map_err(ChatError::internal)?;
        }
    }
    workbook.save(path).map_err(ChatError::internal)
}

/// The first row's format, with `number` as its number format.
fn format(row: u32, number: Option<String>) -> Format {
    let format = if row == 0 {
        Format::new().set_bold()
    } else {
        Format::new()
    };
    match number {
        Some(number) => format.set_num_format(number),
        None => format,
    }
}

fn write_plain(sheet: &mut Worksheet, (r, c): (u32, u16), text: &str) -> Result<(), XlsxError> {
    let number = text.trim().replace(' ', "").parse::<f64>().ok();
    match (r, number.filter(|n| n.is_finite())) {
        (0, _) => sheet.write_string_with_format(r, c, text, &format(r, None)),
        (_, Some(n)) => sheet.write_number(r, c, n),
        _ => sheet.write_string(r, c, text),
    }
    .map(|_| ())
}

/// A cell as the formulas of its workbook read it.
fn write_typed(sheet: &mut Worksheet, (r, c): (u32, u16), text: &str) -> Result<(), XlsxError> {
    match typed(text) {
        Typed::Empty => return Ok(()),
        Typed::Number(n, kind) => {
            sheet.write_number_with_format(r, c, n, &format(r, excel_format(n, kind)))
        }
        Typed::Bool(b) => sheet.write_boolean_with_format(r, c, b, &format(r, None)),
        Typed::Text(t) => {
            // Marked as a text, so that editing the cell does not make it a formula.
            let marked = t.len() < text.len();
            let format = format(r, None);
            let format = if marked {
                format.set_quote_prefix()
            } else {
                format
            };
            sheet.write_string_with_format(r, c, t, &format)
        }
    }
    .map(|_| ())
}

fn write_formula(
    sheet: &mut Worksheet,
    (r, c): (u32, u16),
    text: &str,
    formula: &Formula,
) -> Result<(), XlsxError> {
    let Some(excel) = &formula.excel else {
        // Refused: a text that says what was written, never a formula.
        let text = format!("={}", formula_of(text).unwrap_or_default());
        let format = format(r, None).set_quote_prefix();
        return sheet
            .write_string_with_format(r, c, text, &format)
            .map(|_| ());
    };
    let number = match formula.value {
        Value::Number(n, kind) => excel_format(n, kind),
        _ => None,
    };
    let format = format(r, number);
    let excel = ExcelFormula::new(excel).set_result(formula.value.saved());
    if formula.array {
        sheet.write_array_formula_with_format(r, c, r, c, excel, &format)
    } else {
        sheet.write_formula_with_format(r, c, excel, &format)
    }
    .map(|_| ())
}

#[cfg(test)]
mod tests;
