//! Targeted edits to a canvas: replace, insert or delete text found by an anchor, or set a range
//! of a sheet's cells, so the model changes one sentence or one cell without writing the whole
//! canvas again.
//!
//! Every anchor must occur exactly once in the text as it stands when its edit applies; zero or
//! several matches fail the whole list, so an edit either lands where the model meant or not at
//! all. Fuzzy matching was rejected because it turns some failures into edits in the wrong place.

use serde::Deserialize;

use crate::chat::toolkit::sheets::{parse_csv, sheet_csv, split_sheets, to_csv};
use crate::tools::connectors::filesystem::text_edits::closest;

/// One edit, as the model sends it in the `canvas` tool's `edits`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    /// Replaces `find` with `with`.
    Replace { find: String, with: String },
    /// Puts `text` right before or right after an anchor (exactly one of the two).
    Insert {
        text: String,
        #[serde(default)]
        before: Option<String>,
        #[serde(default)]
        after: Option<String>,
    },
    /// Removes `find`.
    Delete { find: String },
    /// Writes a grid of values into a sheet, starting at the range's top-left cell.
    SetCells {
        #[serde(default)]
        sheet: Option<String>,
        range: String,
        #[serde(deserialize_with = "cells")]
        values: Vec<Vec<String>>,
    },
}

/// A grid of cells, where models often send numbers or booleans unquoted: each becomes its text.
fn cells<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Vec<String>>, D::Error> {
    let grid = Vec::<Vec<serde_json::Value>>::deserialize(d)?;
    Ok(grid
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|v| match v {
                    serde_json::Value::String(s) => s,
                    serde_json::Value::Null => String::new(),
                    other => other.to_string(),
                })
                .collect()
        })
        .collect())
}

impl Edit {
    fn name(&self) -> &'static str {
        match self {
            Edit::Replace { .. } => "replace",
            Edit::Insert { .. } => "insert",
            Edit::Delete { .. } => "delete",
            Edit::SetCells { .. } => "set_cells",
        }
    }
}

/// Why an edit list could not be applied: the edit (counted from 0) and what was wrong with it.
#[derive(Debug, Clone, PartialEq)]
pub struct EditError {
    pub index: usize,
    pub reason: String,
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Edit {} could not be applied: {}. Nothing was saved.",
            self.index + 1,
            self.reason
        )
    }
}

fn fail(index: usize, reason: impl Into<String>) -> EditError {
    EditError {
        index,
        reason: reason.into(),
    }
}

/// Line endings as `\n`, so a canvas written on Windows matches the same anchors.
fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// The byte offset of `anchor`'s only occurrence in `text`, or how many there were. Overlapping
/// matches count, so `aa` in `aaa` is ambiguous.
fn unique(text: &str, anchor: &str, field: &str, index: usize) -> Result<usize, EditError> {
    if anchor.is_empty() {
        return Err(fail(index, format!("`{field}` is empty")));
    }
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(anchor) {
        found.push(from + at);
        // Step one character, not the anchor's length, to count overlapping matches too.
        from += at + text[from + at..].chars().next().map_or(1, char::len_utf8);
    }
    match found.as_slice() {
        [at] => Ok(*at),
        [] => Err(fail(
            index,
            match closest(text, anchor) {
                Some(lines) => format!(
                    "`{field}` was found 0 times in the canvas. The closest lines are below (the number and tab before each are not part of it); copy the text from them exactly:\n{lines}\n"
                ),
                None => format!(
                    "`{field}` was found 0 times in the canvas; copy the text exactly as the canvas shows it (to see a part that is not shown, ask for it with `read` first)"
                ),
            },
        )),
        many => Err(fail(
            index,
            format!(
                "`{field}` was found {} times in the canvas; add surrounding text so it occurs once",
                many.len()
            ),
        )),
    }
}

/// Applies text edits in order to a working copy of a document's or an app file's text.
pub(in crate::chat) fn apply_text(text: &str, edits: &[Edit]) -> Result<String, EditError> {
    let mut out = lf(text);
    for (i, edit) in edits.iter().enumerate() {
        match edit {
            Edit::Replace { find, with } => {
                let find = lf(find);
                let at = unique(&out, &find, "find", i)?;
                out.replace_range(at..at + find.len(), &lf(with));
            }
            Edit::Delete { find } => {
                let find = lf(find);
                let at = unique(&out, &find, "find", i)?;
                out.replace_range(at..at + find.len(), "");
            }
            Edit::Insert {
                text,
                before,
                after,
            } => {
                let at = match (before, after) {
                    (Some(anchor), None) => unique(&out, &lf(anchor), "before", i)?,
                    (None, Some(anchor)) => {
                        let anchor = lf(anchor);
                        unique(&out, &anchor, "after", i)? + anchor.len()
                    }
                    _ => {
                        return Err(fail(
                            i,
                            "an insert needs exactly one of `before` or `after`",
                        ))
                    }
                };
                out.insert_str(at, &lf(text));
            }
            Edit::SetCells { .. } => {
                return Err(fail(
                    i,
                    "set_cells works only on a sheet; use replace, insert or delete here",
                ))
            }
        }
    }
    Ok(out)
}

/// A cell as (row, column), both from 0.
type Cell = (usize, usize);

/// A cell from A1 notation (`B3`).
fn cell(a1: &str) -> Option<Cell> {
    let a1 = a1.trim();
    let split = a1.find(|c: char| !c.is_ascii_alphabetic())?;
    let (letters, digits) = a1.split_at(split);
    if letters.is_empty() || letters.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let col = letters.bytes().fold(0usize, |n, b| {
        n * 26 + (b.to_ascii_uppercase() - b'A' + 1) as usize
    });
    let row: usize = digits.parse().ok().filter(|r| *r >= 1 && *r <= 1_000_000)?;
    Some((row - 1, col - 1))
}

/// A range's top-left cell and, for `B2:D5`, its size in rows and columns.
fn range(text: &str) -> Option<(Cell, Option<(usize, usize)>)> {
    match text.split_once(':') {
        None => Some((cell(text)?, None)),
        Some((a, b)) => {
            let ((r1, c1), (r2, c2)) = (cell(a)?, cell(b)?);
            let top = (r1.min(r2), c1.min(c2));
            Some((top, Some((r1.abs_diff(r2) + 1, c1.abs_diff(c2) + 1))))
        }
    }
}

/// Whether the content names its sheets with `## Sheet:` lines (else it is one unnamed sheet).
fn named_sheets(content: &str) -> bool {
    sheet_csv(content)
        .lines()
        .any(|l| l.trim_start().starts_with("## Sheet:"))
}

/// Applies `set_cells` edits in order to a sheet canvas's CSV, keeping its other sheets.
pub(in crate::chat) fn apply_sheet(content: &str, edits: &[Edit]) -> Result<String, EditError> {
    let named = named_sheets(content);
    let mut sheets: Vec<(String, Vec<Vec<String>>)> = split_sheets(content, "Sheet1")
        .into_iter()
        .map(|(name, csv)| (name, parse_csv(&csv)))
        .collect();
    for (i, edit) in edits.iter().enumerate() {
        let Edit::SetCells {
            sheet,
            range: at,
            values,
        } = edit
        else {
            return Err(fail(
                i,
                format!(
                    "{} works on documents and apps; on a sheet use set_cells",
                    edit.name()
                ),
            ));
        };
        let names = || {
            sheets
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let target = match sheet.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            // Content without sheet headers is one sheet, whatever the model calls it.
            _ if !named => 0,
            Some(name) => sheets
                .iter()
                .position(|(n, _)| n.eq_ignore_ascii_case(name))
                .ok_or_else(|| {
                    fail(
                        i,
                        format!("there is no sheet `{name}`; the sheets are {}", names()),
                    )
                })?,
            None if sheets.len() == 1 => 0,
            None => {
                return Err(fail(
                    i,
                    format!(
                        "this canvas has several sheets; give `sheet` with one of: {}",
                        names()
                    ),
                ))
            }
        };
        let Some(((top, left), size)) = range(at) else {
            return Err(fail(
                i,
                format!("`{at}` is not a cell or range in A1 notation, like B3 or B2:D5"),
            ));
        };
        if values.is_empty() || values.iter().any(Vec::is_empty) {
            return Err(fail(i, "`values` needs at least one row with one value"));
        }
        let width = values.iter().map(Vec::len).max().unwrap_or(0);
        if let Some((rows, cols)) = size {
            if values.len() != rows || values.iter().any(|r| r.len() != cols) {
                return Err(fail(
                    i,
                    format!(
                        "`{at}` is {rows} rows by {cols} columns, but `values` is {} rows by {width} columns",
                        values.len()
                    ),
                ));
            }
        }
        let rows = &mut sheets[target].1;
        let table_width = rows.iter().map(Vec::len).max().unwrap_or(0);
        // New rows get the table's width, so the grid stays rectangular.
        while rows.len() < top + values.len() {
            rows.push(vec![String::new(); table_width]);
        }
        for (r, line) in values.iter().enumerate() {
            let row = &mut rows[top + r];
            if row.len() < left + line.len() {
                row.resize(left + line.len(), String::new());
            }
            for (c, value) in line.iter().enumerate() {
                row[left + c] = value.clone();
            }
        }
    }
    Ok(if named {
        sheets
            .iter()
            .map(|(name, rows)| format!("## Sheet: {name}\n{}", to_csv(rows)))
            .collect::<Vec<_>>()
            .join("\n\n")
    } else {
        to_csv(&sheets[0].1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replace(find: &str, with: &str) -> Edit {
        Edit::Replace {
            find: find.into(),
            with: with.into(),
        }
    }

    fn set(sheet: Option<&str>, range: &str, values: &[&[&str]]) -> Edit {
        Edit::SetCells {
            sheet: sheet.map(str::to_string),
            range: range.into(),
            values: values
                .iter()
                .map(|r| r.iter().map(|v| v.to_string()).collect())
                .collect(),
        }
    }

    #[test]
    fn replace_changes_only_the_unique_match() {
        let text = "# Plan\n\nWe leave on Monday. We return on Friday.\n";
        let out = apply_text(text, &[replace("Monday", "Tuesday")]).unwrap();
        assert_eq!(out, "# Plan\n\nWe leave on Tuesday. We return on Friday.\n");
    }

    #[test]
    fn an_anchor_found_twice_fails_with_the_count() {
        let err = apply_text("a cat, a cat, a cat", &[replace("a cat", "a dog")]).unwrap_err();
        assert_eq!(err.index, 0);
        assert!(err.reason.contains("found 3 times"), "{}", err.reason);
        // Overlapping matches count too.
        let err = apply_text("aaa", &[replace("aa", "b")]).unwrap_err();
        assert!(err.reason.contains("found 2 times"), "{}", err.reason);
    }

    #[test]
    fn an_anchor_not_found_fails_and_nothing_changes() {
        let text = "one two three";
        let err = apply_text(
            text,
            &[
                replace("one", "1"),
                replace("two", "2"),
                replace("four", "4"),
            ],
        )
        .unwrap_err();
        assert_eq!(err.index, 2);
        assert!(err.reason.contains("found 0 times"), "{}", err.reason);
        assert!(err.to_string().starts_with("Edit 3 "));
        assert!(apply_text(text, &[replace("", "x")]).is_err());
    }

    #[test]
    fn an_anchor_with_one_wrong_word_is_shown_the_closest_lines() {
        let text = format!(
            "let a = 1;\nlet gold = start + bonus;\n{}\n",
            "x".repeat(2_000)
        );
        let err = apply_text(&text, &[replace("let gold = start + prize;", "")]).unwrap_err();
        assert!(err.reason.contains("found 0 times"), "{}", err.reason);
        assert!(
            err.reason.contains("2\tlet gold = start + bonus;"),
            "{}",
            err.reason
        );
        assert!(err.reason.len() < 900, "a long line is cut");
        let err = apply_text(&text, &[replace("nothing like it 123", "")]).unwrap_err();
        assert!(
            err.reason.contains("ask for it with `read`"),
            "{}",
            err.reason
        );
    }

    #[test]
    fn edits_apply_in_order_on_the_working_copy() {
        // The second edit anchors on text the first one wrote.
        let out = apply_text(
            "Hello world",
            &[replace("world", "there, friend"), replace("friend", "Ana")],
        )
        .unwrap();
        assert_eq!(out, "Hello there, Ana");
        // A text the first edit made unique becomes a valid anchor.
        let out = apply_text("x x", &[replace("x x", "x y"), replace("y", "z")]).unwrap();
        assert_eq!(out, "x z");
    }

    #[test]
    fn insert_before_and_after() {
        let text = "# Title\n\n## Notes\nend";
        let out = apply_text(
            text,
            &[
                Edit::Insert {
                    text: "\nIntro.\n".into(),
                    before: None,
                    after: Some("# Title\n".into()),
                },
                Edit::Insert {
                    text: "Start. ".into(),
                    before: Some("end".into()),
                    after: None,
                },
            ],
        )
        .unwrap();
        assert_eq!(out, "# Title\n\nIntro.\n\n## Notes\nStart. end");
        let both = Edit::Insert {
            text: "x".into(),
            before: Some("end".into()),
            after: Some("end".into()),
        };
        assert!(apply_text(text, &[both]).is_err());
    }

    #[test]
    fn delete_removes_the_text() {
        let out = apply_text(
            "Keep this. Drop this. Keep that.",
            &[Edit::Delete {
                find: " Drop this.".into(),
            }],
        )
        .unwrap();
        assert_eq!(out, "Keep this. Keep that.");
    }

    #[test]
    fn crlf_text_matches_lf_anchors() {
        let out = apply_text(
            "line one\r\nline two\r\n",
            &[replace("one\nline", "1\nline")],
        )
        .unwrap();
        assert_eq!(out, "line 1\nline two\n");
        // Cell edits are refused on text, and text edits on sheets.
        assert!(apply_text("x", &[set(None, "A1", &[&["1"]])]).is_err());
        assert!(apply_sheet("a,b", &[replace("a", "b")]).is_err());
    }

    #[test]
    fn set_cells_writes_a_range() {
        let csv = "Item,Price,Qty\nTea,2,1\nCake,3,4";
        let out = apply_sheet(csv, &[set(None, "B3", &[&["3.5"]])]).unwrap();
        assert_eq!(out, "Item,Price,Qty\nTea,2,1\nCake,3.5,4");
        let out = apply_sheet(csv, &[set(None, "b2:c3", &[&["9", "8"], &["7", "6"]])]).unwrap();
        assert_eq!(out, "Item,Price,Qty\nTea,9,8\nCake,7,6");
        // The grid must fit the range given.
        let err = apply_sheet(csv, &[set(None, "B2:C3", &[&["1"]])]).unwrap_err();
        assert!(err.reason.contains("2 rows by 2 columns"), "{}", err.reason);
        assert!(apply_sheet(csv, &[set(None, "2B", &[&["1"]])]).is_err());
        assert!(apply_sheet(csv, &[set(None, "B", &[&["1"]])]).is_err());
    }

    #[test]
    fn set_cells_grows_the_table() {
        let out = apply_sheet("A,B\n1,2", &[set(None, "C4", &[&["x", "y"]])]).unwrap();
        assert_eq!(out, "A,B\n1,2\n,\n,,x,y");
        assert_eq!(parse_csv(&out)[0], vec!["A", "B"]);
        assert_eq!(parse_csv(&out)[1], vec!["1", "2"]);
    }

    #[test]
    fn set_cells_on_a_named_sheet_keeps_the_others() {
        let content = "## Sheet: Sales\nMonth,Total\nJan,10\n\n## Sheet: Costs\nMonth,Total\nJan,4";
        let out = apply_sheet(content, &[set(Some("costs"), "B2", &[&["5"]])]).unwrap();
        assert_eq!(
            out,
            "## Sheet: Sales\nMonth,Total\nJan,10\n\n## Sheet: Costs\nMonth,Total\nJan,5"
        );
        let err = apply_sheet(content, &[set(Some("Other"), "B2", &[&["5"]])]).unwrap_err();
        assert!(err.reason.contains("Sales, Costs"), "{}", err.reason);
    }

    #[test]
    fn set_cells_without_a_sheet_name_on_several_sheets_fails() {
        let content = "## Sheet: Sales\nMonth,Total\n\n## Sheet: Costs\nMonth,Total";
        let err = apply_sheet(content, &[set(None, "A1", &[&["x"]])]).unwrap_err();
        assert!(err.reason.contains("give `sheet`"), "{}", err.reason);
        // One unnamed sheet takes any name.
        assert!(apply_sheet("a,b", &[set(Some("Sheet1"), "A1", &[&["x"]])]).is_ok());
    }

    #[test]
    fn quotes_and_commas_survive_set_cells() {
        let csv = "Name,Note\n\"Smith, Ana\",\"She said \"\"hi\"\"\"";
        let out = apply_sheet(csv, &[set(None, "B1", &[&["Note, long"]])]).unwrap();
        let rows = parse_csv(&out);
        assert_eq!(rows[0], vec!["Name", "Note, long"]);
        assert_eq!(rows[1], vec!["Smith, Ana", "She said \"hi\""]);
        let out = apply_sheet(&out, &[set(None, "A2", &[&["O\"Neil"]])]).unwrap();
        assert_eq!(parse_csv(&out)[1][0], "O\"Neil");
    }

    #[test]
    fn edits_parse_from_the_model_s_json() {
        let edits: Vec<Edit> = serde_json::from_value(serde_json::json!([
            { "op": "replace", "find": "a", "with": "b" },
            { "op": "insert", "text": "x", "after": "b" },
            { "op": "delete", "find": "c" },
            { "op": "set_cells", "range": "A1", "values": [["1", 2.5, true, null]] }
        ]))
        .unwrap();
        assert_eq!(edits.len(), 4);
        assert_eq!(edits[3], set(None, "A1", &[&["1", "2.5", "true", ""]]));
        assert_eq!(edits[3].name(), "set_cells");
    }
}
