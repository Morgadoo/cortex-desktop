//! How the result of a formula reads: a sum of amounts in euros is one, the difference of two
//! dates is a number of days.

use std::collections::HashMap;

use ironcalc_base::expressions::parser::Node;
use ironcalc_base::expressions::token::{OpProduct, OpSum, OpUnary};
use ironcalc_base::language::get_default_language;

use super::cells::{typed, Kind, Typed};
use super::engine::Rows;

/// A cell: its sheet from 0, its row and column from 1.
type At = (usize, i32, i32);

/// Cells of a range looked at to learn its kind: its first ones stand for the rest.
const LOOK: usize = 64;

/// Cells that a formula reads.
#[derive(Clone, Copy)]
pub(super) struct Area {
    sheet: usize,
    rows: (i32, i32),
    columns: (i32, i32),
}

impl Area {
    pub(super) fn single(&self) -> Option<At> {
        let one = self.rows.0 == self.rows.1 && self.columns.0 == self.columns.1;
        one.then_some((self.sheet, self.rows.0, self.columns.0))
    }

    pub(super) fn holds(&self, (sheet, row, column): At) -> bool {
        sheet == self.sheet
            && (self.rows.0..=self.rows.1).contains(&row)
            && (self.columns.0..=self.columns.1).contains(&column)
    }
}

/// The cells `node`, a reference or a range in the cell `at`, names.
fn area(node: &Node, (_, row, column): At) -> Option<Area> {
    let place = |absolute: bool, n: i32, from: i32| if absolute { n } else { n + from };
    match node {
        Node::ReferenceKind {
            sheet_index,
            absolute_row,
            absolute_column,
            row: r,
            column: c,
            ..
        } => {
            let (r, c) = (
                place(*absolute_row, *r, row),
                place(*absolute_column, *c, column),
            );
            Some(Area {
                sheet: *sheet_index as usize,
                rows: (r, r),
                columns: (c, c),
            })
        }
        Node::RangeKind {
            sheet_index,
            absolute_row1,
            absolute_column1,
            row1,
            column1,
            absolute_row2,
            absolute_column2,
            row2,
            column2,
            ..
        } => {
            let (r1, r2) = (
                place(*absolute_row1, *row1, row),
                place(*absolute_row2, *row2, row),
            );
            let (c1, c2) = (
                place(*absolute_column1, *column1, column),
                place(*absolute_column2, *column2, column),
            );
            Some(Area {
                sheet: *sheet_index as usize,
                rows: (r1.min(r2), r1.max(r2)),
                columns: (c1.min(c2), c1.max(c2)),
            })
        }
        _ => None,
    }
}

/// The parts of `node` that are nodes themselves.
fn parts(node: &Node) -> Vec<&Node> {
    match node {
        Node::OpRangeKind { left, right }
        | Node::OpConcatenateKind { left, right }
        | Node::OpSumKind { left, right, .. }
        | Node::OpProductKind { left, right, .. }
        | Node::OpPowerKind { left, right }
        | Node::CompareKind { left, right, .. } => vec![left, right],
        Node::UnaryKind { right, .. } => vec![right],
        Node::FunctionKind { args, .. } => args.iter().collect(),
        _ => Vec::new(),
    }
}

/// Every area that the formula `node` of the cell `at` reads.
pub(super) fn areas(node: &Node, at: At) -> Vec<Area> {
    let (mut out, mut todo) = (Vec::new(), vec![node]);
    while let Some(node) = todo.pop() {
        match area(node, at) {
            Some(area) => out.push(area),
            None => todo.extend(parts(node)),
        }
    }
    out
}

/// Whether `node` itself reads the clock or takes a chance.
fn volatile(node: &Node) -> bool {
    let mut todo = vec![node];
    while let Some(node) = todo.pop() {
        if let Node::FunctionKind { kind, .. } = node {
            let name = kind.to_localized_name(get_default_language());
            if matches!(name.as_str(), "TODAY" | "NOW" | "RAND" | "RANDBETWEEN") {
                return true;
            }
        }
        todo.extend(parts(node));
    }
    false
}

/// Which formulas give another result by themselves.
pub(super) struct Changing<'a> {
    nodes: &'a HashMap<At, Node>,
    known: HashMap<At, bool>,
    /// Whether any formula does: in most sheets none, and nothing is followed.
    any: bool,
}

impl<'a> Changing<'a> {
    pub(super) fn new(nodes: &'a HashMap<At, Node>) -> Self {
        Self {
            nodes,
            known: HashMap::new(),
            any: nodes.values().any(volatile),
        }
    }

    pub(super) fn of(&mut self, at: At) -> bool {
        if let Some(known) = self.known.get(&at) {
            return *known;
        }
        let Some(node) = self.nodes.get(&at).filter(|_| self.any) else {
            return false;
        };
        self.known.insert(at, false);
        let changes = volatile(node)
            || areas(node, at).into_iter().any(|area| match area.single() {
                Some(cell) => self.of(cell),
                None => {
                    let read = self.nodes.keys().filter(|cell| area.holds(**cell));
                    let read: Vec<At> = read.copied().collect();
                    read.into_iter().any(|cell| self.of(cell))
                }
            });
        self.known.insert(at, changes);
        changes
    }
}

pub(super) struct Kinds<'a> {
    sheets: &'a [Rows],
    nodes: &'a HashMap<At, Node>,
    known: HashMap<At, Kind>,
}

impl<'a> Kinds<'a> {
    pub(super) fn new(sheets: &'a [Rows], nodes: &'a HashMap<At, Node>) -> Self {
        Self {
            sheets,
            nodes,
            known: HashMap::new(),
        }
    }

    /// The kind of a cell. It goes as deep as the longest chain of formulas, which the stack of
    /// the thread that calculates holds.
    pub(super) fn of(&mut self, at: At) -> Kind {
        if let Some(kind) = self.known.get(&at) {
            return *kind;
        }
        let Some(node) = self.nodes.get(&at) else {
            return match self.text(at).map(typed) {
                Some(Typed::Number(_, kind)) => kind,
                _ => Kind::Plain,
            };
        };
        // What a circle finds when it comes back here.
        self.known.insert(at, Kind::Plain);
        let kind = self.node(node, at);
        self.known.insert(at, kind);
        kind
    }

    fn text(&self, (sheet, row, column): At) -> Option<&'a str> {
        let rows = &self.sheets.get(sheet)?.1;
        let cells = rows.get(usize::try_from(row).ok()?.checked_sub(1)?)?;
        let cell = cells.get(usize::try_from(column).ok()?.checked_sub(1)?)?;
        Some(cell.as_str()).filter(|c| !c.trim().is_empty())
    }

    /// The first kind in `area` that is not plain.
    fn first(&mut self, area: Area) -> Kind {
        let rows = area.rows.0..=area.rows.1;
        let cells = rows.flat_map(|r| (area.columns.0..=area.columns.1).map(move |c| (r, c)));
        for (row, column) in cells.take(LOOK) {
            let kind = self.of((area.sheet, row, column));
            if kind != Kind::Plain {
                return kind;
            }
        }
        Kind::Plain
    }

    fn any(&mut self, nodes: &[Node], at: At) -> Kind {
        nodes
            .iter()
            .map(|n| self.node(n, at))
            .find(|k| *k != Kind::Plain)
            .unwrap_or_default()
    }

    fn node(&mut self, node: &Node, at: At) -> Kind {
        if let Some(area) = area(node, at) {
            return self.first(area);
        }
        match node {
            Node::OpSumKind { kind, left, right } => {
                let sides = (self.node(left, at), self.node(right, at));
                match (kind, sides) {
                    (OpSum::Minus, (Kind::Date | Kind::DateTime, Kind::Date | Kind::DateTime)) => {
                        Kind::Plain
                    }
                    (_, (Kind::Date, Kind::Time)) => Kind::DateTime,
                    (_, (Kind::Plain | Kind::Percent, other @ Kind::Money(..))) => other,
                    (_, (Kind::Plain, other)) => other,
                    (_, (first, _)) => first,
                }
            }
            Node::OpProductKind { kind, left, right } => {
                match (kind, self.node(left, at), self.node(right, at)) {
                    (OpProduct::Divide, Kind::Money(..), Kind::Money(..)) => Kind::Plain,
                    (_, money @ Kind::Money(..), _)
                    | (OpProduct::Times, _, money @ Kind::Money(..)) => money,
                    _ => Kind::Plain,
                }
            }
            Node::UnaryKind { kind, right } => match kind {
                OpUnary::Percentage => Kind::Percent,
                _ => self.node(right, at),
            },
            Node::FunctionKind { kind, args } => {
                let name = kind.to_localized_name(get_default_language());
                self.function(&name, args, at)
            }
            _ => Kind::Plain,
        }
    }

    fn function(&mut self, name: &str, args: &[Node], at: At) -> Kind {
        let from = |start: usize| args.get(start..).unwrap_or_default();
        match name {
            "TODAY" | "DATE" | "EDATE" | "EOMONTH" | "WORKDAY" | "DATEVALUE" => Kind::Date,
            "NOW" => Kind::DateTime,
            "TIME" | "TIMEVALUE" => Kind::Time,
            "SUM" | "MIN" | "MAX" | "AVERAGE" | "AVERAGEA" | "MEDIAN" | "MODE" | "MODE.SNGL"
            | "STDEV" | "STDEV.S" | "STDEV.P" | "STDEVP" | "IFERROR" | "IFNA" => self.any(args, at),
            "LARGE" | "SMALL" | "PERCENTILE" | "PERCENTILE.INC" | "PERCENTILE.EXC" | "QUARTILE"
            | "QUARTILE.INC" | "TRIMMEAN" | "ABS" | "ROUND" | "ROUNDUP" | "ROUNDDOWN" | "INT"
            | "TRUNC" | "MROUND" | "CEILING" | "FLOOR" | "CEILING.MATH" | "FLOOR.MATH"
            | "SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS" | "INDEX" => {
                self.any(&args[..args.len().min(1)], at)
            }
            "IF" | "SUBTOTAL" | "CHOOSE" => self.any(from(1), at),
            "IFS" => args
                .iter()
                .skip(1)
                .step_by(2)
                .map(|a| self.node(a, at))
                .find(|k| *k != Kind::Plain)
                .unwrap_or_default(),
            "SWITCH" => self.any(from(2), at),
            "SUMIF" | "AVERAGEIF" => {
                let read = if args.len() > 2 { 2 } else { 0 };
                self.any(&from(read)[..1], at)
            }
            "LOOKUP" | "XLOOKUP" => {
                let read = args.len().min(3) - 1;
                self.any(&from(read)[..1], at)
            }
            "VLOOKUP" => match (area(&args[1], at), &args[2]) {
                (Some(table), Node::NumberKind(n)) => {
                    let column = table.columns.0.saturating_add(*n as i32 - 1);
                    self.first(Area {
                        columns: (column, column),
                        ..table
                    })
                }
                _ => Kind::Plain,
            },
            "SUMPRODUCT" | "PMT" | "IPMT" | "PPMT" | "PV" | "FV" | "NPV" | "XNPV" | "SLN"
            | "SYD" | "DB" | "DDB" => {
                let kinds: Vec<Kind> = args.iter().map(|a| self.node(a, at)).collect();
                let money = kinds.into_iter().find(|k| matches!(k, Kind::Money(..)));
                money.unwrap_or_default()
            }
            _ => Kind::Plain,
        }
    }
}
