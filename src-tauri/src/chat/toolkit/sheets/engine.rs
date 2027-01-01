//! Calculates a workbook with IronCalc. Only the process of `process.rs` runs this: an extreme
//! value or a deep formula may end the process that calculates it (design D1).

use std::collections::{HashMap, HashSet};

use ironcalc_base::cell::CellValue;
use ironcalc_base::expressions::parser::stringify::{to_english_string, to_excel_string};
use ironcalc_base::expressions::parser::{new_parser_english, Node};
use ironcalc_base::expressions::types::CellReferenceRC;
use ironcalc_base::types::{ArrayKind, Cell as EngineCell, CellType};
use ironcalc_base::Model;
use serde::{Deserialize, Serialize};

use super::cells::{formula_of, typed, Kind, Typed};
use super::kinds::{Changing, Kinds};
use super::rules::{admit, Admitted, FormulaIssue};

/// A sheet's name and its cells as they are stored.
pub(in crate::chat) type Rows = (String, Vec<Vec<String>>);

/// What a formula gives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::chat) enum Value {
    Number(f64, Kind),
    Text(String),
    Bool(bool),
    Error(String),
}

/// A formula of the workbook with its result; places count from 0.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::chat) struct Formula {
    pub(in crate::chat) sheet: usize,
    pub(in crate::chat) row: usize,
    pub(in crate::chat) column: usize,
    pub(in crate::chat) value: Value,
    /// The formula as a workbook holds it; `None` when it was refused.
    pub(in crate::chat) excel: Option<String>,
    /// Whether it works on whole ranges, so a workbook must hold it as an array formula.
    pub(in crate::chat) array: bool,
    pub(in crate::chat) issue: Option<FormulaIssue>,
    /// It is wrong only because a cell it reads is.
    pub(in crate::chat) follows: bool,
    /// Its result changes by itself: it reads the clock or takes a chance, or a cell that does.
    pub(in crate::chat) changes: bool,
}

/// The engine refused a sheet's name or a cell. Its words go nowhere: the process that calculates
/// ends without an answer, and the window has a sentence for that.
#[derive(Debug)]
pub(super) struct EngineError;

impl From<String> for EngineError {
    fn from(_: String) -> Self {
        Self
    }
}

/// The error a refused formula shows.
fn code(issue: &FormulaIssue) -> &'static str {
    match issue {
        FormulaIssue::Function(_) | FormulaIssue::Name(_) => "#NAME?",
        FormulaIssue::Sheet(_) => "#REF!",
        _ => "#ERROR!",
    }
}

/// Every formula of `sheets` with its result, in order. `names` are the sheets' names in a
/// workbook, one for each.
pub(super) fn calculate(sheets: &[Rows], names: &[String]) -> Result<Vec<Formula>, EngineError> {
    let zone = time_zone();
    let mut model = Model::new_empty("sheet", "en", &zone, "en")
        .or_else(|_| Model::new_empty("sheet", "en", "UTC", "en"))?;
    for (i, name) in names.iter().enumerate() {
        match i {
            0 => model.rename_sheet_by_index(0, name)?,
            _ => model.add_sheet(name)?,
        }
    }
    let written = sheets.iter().map(|(name, _)| name.clone()).collect();
    let mut parser = new_parser_english(written, vec![], HashMap::new());
    let mut formulas = Vec::new();
    let mut nodes = HashMap::new();
    for (sheet, (name, rows)) in sheets.iter().enumerate() {
        for (row, cells) in rows.iter().enumerate() {
            for (column, text) in cells.iter().enumerate() {
                let (s, r, c) = (sheet as u32, row as i32 + 1, column as i32 + 1);
                let Some(formula) = formula_of(text) else {
                    match typed(text) {
                        Typed::Empty => {}
                        Typed::Number(n, _) => model.update_cell_with_number(s, r, c, n)?,
                        Typed::Bool(b) => model.update_cell_with_bool(s, r, c, b)?,
                        Typed::Text(t) => model.update_cell_with_text(s, r, c, t)?,
                    }
                    continue;
                };
                let at = CellReferenceRC {
                    sheet: name.clone(),
                    row: r,
                    column: c,
                };
                let mut entry = Formula {
                    sheet,
                    row,
                    column,
                    value: Value::Bool(false),
                    excel: None,
                    array: false,
                    issue: None,
                    follows: false,
                    changes: false,
                };
                match admit(&mut parser, formula, &at, names) {
                    Ok(Admitted { node, array }) => {
                        let text = format!("={}", to_english_string(&node, &at));
                        put(&mut model, (s, r, c), text, array)?;
                        entry.excel = Some(to_excel_string(&node, &at));
                        entry.array = array;
                        nodes.insert((sheet, r, c), node);
                    }
                    Err(issue) => {
                        model.set_user_input(s, r, c, code(&issue).into())?;
                        entry.issue = Some(issue);
                    }
                }
                formulas.push(entry);
            }
        }
    }
    model.evaluate();
    let mut kinds = Kinds::new(sheets, &nodes);
    let mut changing = Changing::new(&nodes);
    for f in &mut formulas {
        let at = (f.sheet, f.row as i32 + 1, f.column as i32 + 1);
        f.value = value(&model, at, &mut kinds)?;
        f.changes = changing.of(at);
    }
    mark_followers(&mut formulas, &nodes);
    Ok(formulas)
}

fn time_zone() -> String {
    iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into())
}

/// Puts a formula in its cell alone: a result of several values would write over other cells.
fn put(
    model: &mut Model,
    (sheet, row, column): (u32, i32, i32),
    text: String,
    array: bool,
) -> Result<(), EngineError> {
    if !array {
        model.set_user_input(sheet, row, column, text.clone())?;
        let cell = model.workbook.worksheet(sheet)?.cell(row, column);
        let spills = matches!(
            cell.as_deref(),
            Some(EngineCell::ArrayFormula {
                kind: ArrayKind::Dynamic,
                ..
            })
        );
        if !spills {
            return Ok(());
        }
    }
    Ok(model.set_user_array_formula(sheet, row, column, 1, 1, &text)?)
}

fn value(
    model: &Model,
    at @ (sheet, row, column): (usize, i32, i32),
    kinds: &mut Kinds,
) -> Result<Value, EngineError> {
    let error = model.get_cell_type(sheet as u32, row, column)? == CellType::ErrorValue;
    let value = model.get_cell_value_by_index(sheet as u32, row, column)?;
    Ok(match value {
        CellValue::String(text) if error => Value::Error(text),
        CellValue::String(text) => Value::Text(text),
        CellValue::Boolean(b) => Value::Bool(b),
        CellValue::Number(n) if n.is_finite() => Value::Number(n, kinds.of(at)),
        CellValue::Number(_) => Value::Error("#NUM!".into()),
        CellValue::None => Value::Number(0.0, Kind::Plain),
    })
}

/// Tells the cells that are wrong by themselves from those that only read one that is.
fn mark_followers(formulas: &mut [Formula], nodes: &HashMap<(usize, i32, i32), Node>) {
    let wrong: HashSet<(usize, i32, i32)> = formulas
        .iter()
        .filter(|f| matches!(f.value, Value::Error(_)))
        .map(|f| (f.sheet, f.row as i32 + 1, f.column as i32 + 1))
        .collect();
    for f in formulas {
        // Cells in a circle all read one another: each is named.
        let Value::Error(code) = &f.value else {
            continue;
        };
        let at = (f.sheet, f.row as i32 + 1, f.column as i32 + 1);
        f.follows = code != "#CIRC!"
            && nodes.get(&at).is_some_and(|node| {
                super::kinds::areas(node, at).iter().any(|area| {
                    area.single().map_or_else(
                        || wrong.iter().any(|w| area.holds(*w)),
                        |cell| wrong.contains(&cell),
                    )
                })
            });
    }
}
