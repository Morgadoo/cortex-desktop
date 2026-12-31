//! Which formulas of an imported workbook a sheet keeps (design D7 of `sheet-formulas`): those
//! that Cortex calculates and that give the result the file holds. The others come as values.

use std::collections::BTreeMap;

use calamine::Data;

use super::xlsx::cell;
use crate::chat::toolkit::sheets::{calculate, Rows, Value};

/// A worksheet as the file holds it; places count from 0, from its first row and column.
pub(super) struct Worksheet {
    pub(super) name: String,
    pub(super) values: calamine::Range<Data>,
    pub(super) formulas: calamine::Range<String>,
}

/// A formula's place: its sheet, row and column.
type At = (usize, usize, usize);

/// Rounds of calculating: the refused formulas become values, then those with another result,
/// then what is left is checked.
const ROUNDS: usize = 4;

pub(super) fn count(sheet: &Worksheet) -> usize {
    let cells = sheet.formulas.used_cells();
    cells.filter(|(_, _, f)| !f.is_empty()).count()
}

/// The rows of every worksheet with the formulas that can be kept, each cell in the place it has
/// in the file, and how many formulas came as values. `None` when none can be kept, or when a
/// worksheet does not fit in `rows` by `columns`.
pub(super) fn keep(
    worksheets: &[Worksheet],
    rows: usize,
    columns: usize,
) -> Option<(Vec<Rows>, usize)> {
    let mut saved = BTreeMap::new();
    let mut sheets = Vec::new();
    for (i, sheet) in worksheets.iter().enumerate() {
        let mut grid = Vec::new();
        for (place, value) in absolute(&sheet.values) {
            put(&mut grid, place, cell(value), (rows, columns))?;
        }
        for ((r, c), formula) in absolute(&sheet.formulas) {
            if formula.is_empty() {
                continue;
            }
            put(&mut grid, (r, c), written(formula), (rows, columns))?;
            let value = sheet.values.get_value((r as u32, c as u32));
            saved.insert((i, r, c), value.cloned().unwrap_or(Data::Empty));
        }
        // A sheet alone is stored without its name.
        let name = match worksheets.len() {
            1 => "Sheet1".to_string(),
            _ => sheet.name.clone(),
        };
        sheets.push((name, grid));
    }
    let all = saved.len();
    for _ in 0..ROUNDS {
        if saved.is_empty() {
            return None;
        }
        let results = calculate(&sheets).ok()?;
        let refused = results.iter().any(|f| f.issue.is_some());
        let wrong: Vec<At> = results
            .iter()
            .map(|f| ((f.sheet, f.row, f.column), f))
            .filter(|(at, f)| match saved.get(at) {
                Some(_) if refused => f.issue.is_some(),
                Some(value) => !same(value, &f.value, f.changes),
                None => false,
            })
            .map(|(at, _)| at)
            .collect();
        if wrong.is_empty() {
            return Some((sheets, all - saved.len()));
        }
        for (sheet, row, column) in wrong {
            if let Some(value) = saved.remove(&(sheet, row, column)) {
                sheets[sheet].1[row][column] = cell(&value);
            }
        }
    }
    None
}

/// The cells of `range` with their places in the worksheet.
fn absolute<T: calamine::CellType>(
    range: &calamine::Range<T>,
) -> impl Iterator<Item = ((usize, usize), &T)> {
    let (r0, c0) = range.start().unwrap_or_default();
    range
        .used_cells()
        .map(move |(r, c, value)| ((r + r0 as usize, c + c0 as usize), value))
}

/// Writes `text` at its place, making the grid as large as it needs; `None` past the limits.
fn put(
    grid: &mut Vec<Vec<String>>,
    (row, column): (usize, usize),
    text: String,
    (rows, columns): (usize, usize),
) -> Option<()> {
    if text.is_empty() {
        return Some(());
    }
    if row >= rows || column >= columns {
        return None;
    }
    if grid.len() <= row {
        grid.resize(row + 1, Vec::new());
    }
    if grid[row].len() <= column {
        grid[row].resize(column + 1, String::new());
    }
    grid[row][column] = text;
    Some(())
}

/// `formula` as a person writes it: without the marks that a file puts before newer functions.
fn written(formula: &str) -> String {
    let outside = |(i, part): (usize, &str)| match i % 2 {
        0 => part.replace("_xlfn._xlws.", "").replace("_xlfn.", ""),
        _ => part.to_string(),
    };
    let parts: Vec<String> = formula.split('"').enumerate().map(outside).collect();
    format!("={}", parts.join("\""))
}

/// Whether Cortex's `result` is the one that the file holds. A file that some programs write has
/// none, and what changes by itself has another each day: then any value will do.
fn same(saved: &Data, result: &Value, changes: bool) -> bool {
    if changes || matches!(saved, Data::Empty) {
        return !matches!(result, Value::Error(_));
    }
    let number = match saved {
        Data::Float(n) => Some(*n),
        Data::Int(n) => Some(*n as f64),
        Data::DateTime(date) => Some(date.as_f64()),
        _ => None,
    };
    match (saved, result) {
        (_, Value::Number(n, _)) => {
            number.is_some_and(|s| (s - n).abs() <= 1e-9 * s.abs().max(1.0))
        }
        (Data::String(s), Value::Text(t)) => s == t,
        (Data::Bool(s), Value::Bool(b)) => s == b,
        (Data::Error(s), Value::Error(code)) => s.to_string() == *code,
        _ => false,
    }
}
