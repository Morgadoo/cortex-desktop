//! What the window and the assistant are told of a calculated sheet: the window gets the value of
//! each formula, the assistant only the cells that give an error (design D6 and D8).

use serde::Serialize;

use super::engine::{Rows, Value};
use super::process::{calculate, NotCalculated};
use super::rules::FormulaIssue;
use super::{rows_of, to_csv};

/// Cells named to the assistant at most; the rest are counted.
const NAMED: usize = 10;

/// A formula's value in the grid; places count from 0.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct SheetCell {
    pub sheet: usize,
    pub row: usize,
    pub column: usize,
    pub text: String,
    pub number: bool,
    pub error: bool,
    /// It is wrong only because a cell it reads is.
    pub follows: bool,
    pub issue: Option<FormulaIssue>,
}

/// The formulas of a sheet with their values, or why there are none.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct SheetValues {
    pub cells: Vec<SheetCell>,
    pub problem: Option<NotCalculated>,
}

/// The value of every formula of `sheets`, for the window. It waits, as [`calculate`] does.
pub(in crate::chat) fn values(sheets: &[Rows]) -> SheetValues {
    match calculate(sheets) {
        Ok(formulas) => SheetValues {
            cells: formulas
                .into_iter()
                .map(|f| SheetCell {
                    sheet: f.sheet,
                    row: f.row,
                    column: f.column,
                    text: f.value.text(),
                    number: matches!(f.value, Value::Number(..)),
                    error: matches!(f.value, Value::Error(_)),
                    follows: f.follows,
                    issue: f.issue,
                })
                .collect(),
            problem: None,
        },
        Err(problem) => SheetValues {
            cells: Vec::new(),
            problem: Some(problem),
        },
    }
}

/// The first sheet of the canvas `content` as CSV with the value of each formula, to be shown;
/// `None` when it has none or cannot be calculated.
pub(in crate::chat) fn with_values(content: &str) -> Option<String> {
    let mut sheets = rows_of(content);
    let formulas = calculate(&sheets).ok().filter(|f| !f.is_empty())?;
    let rows = &mut sheets.first_mut()?.1;
    for f in formulas.iter().filter(|f| f.sheet == 0) {
        rows[f.row][f.column] = f.value.text();
    }
    Some(to_csv(rows))
}

/// `B4`, from places that count from 0.
fn a1(row: usize, column: usize) -> String {
    let (mut letters, mut n) = (String::new(), column + 1);
    while n > 0 {
        n -= 1;
        letters.insert(0, char::from(b'A' + (n % 26) as u8));
        n /= 26;
    }
    format!("{letters}{}", row + 1)
}

/// What the assistant reads of `issue`, in few words.
fn why(issue: &FormulaIssue) -> String {
    match issue {
        FormulaIssue::Function(name) => format!("{name} is not available"),
        FormulaIssue::Arguments(name) => format!("wrong arguments for {name}"),
        FormulaIssue::Name(name) => format!("unknown name {name}; quote texts"),
        FormulaIssue::Sheet(name) => format!("no sheet {name}"),
        FormulaIssue::Unclosed => {
            "open parenthesis; in CSV, quote a formula that has commas".into()
        }
        FormulaIssue::Separator => "use commas, not ;".into(),
        FormulaIssue::Several => "gives several values; a cell holds one".into(),
        FormulaIssue::TooLong => "too long".into(),
        FormulaIssue::Unreadable => "not a valid formula".into(),
    }
}

/// The cells of the sheet canvas `content` that give an error, for the assistant that wrote it;
/// empty when there is none.
pub(in crate::chat) fn errors(content: &str) -> Vec<String> {
    let sheets = rows_of(content);
    let formulas = match calculate(&sheets) {
        Ok(formulas) => formulas,
        Err(why) => return vec![why.sentence().into()],
    };
    let (mut named, mut more, mut caused) = (Vec::new(), 0, 0);
    for f in &formulas {
        let Value::Error(code) = &f.value else {
            continue;
        };
        if f.follows {
            caused += 1;
        } else if named.len() == NAMED {
            more += 1;
        } else {
            let sheet = match sheets.len() {
                1 => String::new(),
                _ => format!("{}!", sheets[f.sheet].0),
            };
            let reason = f.issue.as_ref().map(why);
            let reason = reason.map_or(String::new(), |r| format!(" ({r})"));
            named.push(format!("{sheet}{} {code}{reason}", a1(f.row, f.column)));
        }
    }
    if more > 0 {
        named.push(format!("and {more} more"));
    }
    if caused > 0 {
        named.push(format!("{caused} more only because of these"));
    }
    named
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_assistant_hears_which_cells_are_wrong_and_why() {
        let csv = "a,b\n=SOMA(A5:A6),=A2+1\n=1/0,\"=SUM(A1;A2)\"\n=IF(A1=x,=SUM(A1,B2)";
        assert_eq!(
            errors(csv),
            [
                "A2 #NAME? (SOMA is not available)",
                "A3 #DIV/0!",
                "B3 #ERROR! (use commas, not ;)",
                "A4 #ERROR! (open parenthesis; in CSV, quote a formula that has commas)",
                "B4 #ERROR! (open parenthesis; in CSV, quote a formula that has commas)",
                "1 more only because of these",
            ]
        );
        let two = "## Sheet: Costs\nx,1\n\n## Sheet: Sum\n=Cost!B1";
        assert_eq!(errors(two), ["Sum!A1 #REF! (no sheet Cost)"]);
    }

    #[test]
    fn a_long_list_is_cut_and_a_right_sheet_says_nothing() {
        let wrong = "=1/0\n".repeat(25);
        let said = errors(&wrong);
        assert_eq!(said.len(), 11);
        assert_eq!(said[10], "and 15 more");
        assert!(errors("a,b\n1,=A2+1").is_empty());
        assert!(errors("a,b\n1,2").is_empty());
        assert_eq!(errors("=YEAR(-1E+308)").len(), 1);
    }

    #[test]
    fn the_window_gets_each_formula_s_value() {
        let rows = vec![vec!["€5".into(), "=A1*2".into(), "=NOPE(1)".into()]];
        let got = values(&[("Sheet1".into(), rows)]);
        assert_eq!(got.problem, None);
        assert_eq!(
            (got.cells[0].text.as_str(), got.cells[0].number),
            ("€10", true)
        );
        assert!(got.cells[1].error);
        assert_eq!(
            serde_json::to_value(&got.cells[1].issue).unwrap(),
            serde_json::json!({ "kind": "function", "name": "NOPE" })
        );
        let ended = values(&[("S".into(), vec![vec!["=YEAR(-1E+308)".into()]])]);
        assert_eq!(ended.problem, Some(NotCalculated::Failed));
    }

    #[test]
    fn columns_have_the_names_of_a_spreadsheet() {
        for (column, name) in [
            (0, "A1"),
            (25, "Z1"),
            (26, "AA1"),
            (701, "ZZ1"),
            (702, "AAA1"),
        ] {
            assert_eq!(a1(0, column), name);
        }
    }
}
