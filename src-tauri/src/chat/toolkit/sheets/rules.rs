//! Which formulas are calculated and exported (design D2 of `sheet-formulas`). A formula is
//! parsed, and every part of it must be on a list: a sheet may come from a model or a stranger's
//! file, and a list of what is forbidden would miss the next function that reaches the network.

use ironcalc_base::expressions::parser::{Node, Parser};
use ironcalc_base::expressions::token::Error;
use ironcalc_base::expressions::types::CellReferenceRC;
use ironcalc_base::language::get_default_language;
use serde::{Deserialize, Serialize};

/// Excel's own limits for one formula.
const MAX_CHARS: usize = 8_192;
const MAX_DEPTH: usize = 64;

/// Why a formula is not calculated. The window has a sentence for each.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "name")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum FormulaIssue {
    /// A function that is not on the list.
    Function(String),
    /// A function with too few or too many values.
    Arguments(String),
    /// A word that is no cell: most often a text without its quotes.
    Name(String),
    /// A sheet that is not in the workbook, or another file.
    Sheet(String),
    /// A parenthesis that is not closed: often a cell with commas that a CSV has without quotes.
    Unclosed,
    /// `;` between values.
    Separator,
    /// It gives several values, and a cell holds one.
    Several,
    TooLong,
    Unreadable,
}

/// A formula that may be calculated.
pub(super) struct Admitted {
    pub(super) node: Node,
    /// Whether it works on whole ranges where one value is expected (`SUM(A1:A9*B1:B9)`).
    pub(super) array: bool,
}

/// What a function takes: names, the fewest and the most values, and a letter for each value.
/// `v` is one value, `r` a range or a value, `R` only a reference, as Excel demands. What comes
/// after `+` repeats. Excel calls a workbook damaged when a function in it breaks these.
type Rule = (&'static str, usize, usize, &'static str);

const FUNCTIONS: &[Rule] = &[
    ("SUM PRODUCT MIN MAX AVERAGE AVERAGEA COUNT COUNTA MEDIAN MODE MODE.SNGL STDEV STDEV.S STDEV.P STDEVP VAR VAR.S VAR.P VARP SUMSQ GEOMEAN HARMEAN DEVSQ AVEDEV GCD LCM AND OR XOR SUMPRODUCT CONCAT", 1, 255, "+r"),
    ("LARGE SMALL PERCENTILE PERCENTILE.INC PERCENTILE.EXC QUARTILE QUARTILE.INC TRIMMEAN", 2, 2, "rv"),
    ("RANK RANK.EQ RANK.AVG", 2, 3, "vRv"),
    ("CORREL SLOPE INTERCEPT RSQ", 2, 2, "rr"),
    ("FORECAST FORECAST.LINEAR", 3, 3, "vrr"),
    ("COUNTBLANK", 1, 1, "R"),
    ("COUNTIF", 2, 2, "Rv"),
    ("SUMIF AVERAGEIF", 2, 3, "RvR"),
    ("COUNTIFS", 2, 254, "+Rv"),
    ("SUMIFS AVERAGEIFS MAXIFS MINIFS", 3, 255, "R+Rv"),
    ("SUBTOTAL", 2, 255, "v+R"),
    ("NPV", 2, 255, "v+r"),
    ("IRR", 1, 2, "rv"),
    ("XNPV", 3, 3, "vrr"),
    ("XIRR", 2, 3, "rrv"),
    ("MATCH", 2, 3, "vrv"),
    ("XMATCH", 2, 4, "vrvv"),
    ("INDEX", 2, 3, "rvv"),
    ("VLOOKUP HLOOKUP", 3, 4, "vrvv"),
    ("LOOKUP", 2, 3, "vrr"),
    ("XLOOKUP", 3, 6, "vrrvvv"),
    ("ROWS COLUMNS", 1, 1, "r"),
    ("ROW COLUMN", 0, 1, "R"),
    ("NETWORKDAYS WORKDAY", 2, 3, "vvr"),
    ("TEXTJOIN", 3, 254, "vv+r"),
    ("CONCATENATE", 1, 255, "+v"),
    ("IF", 2, 3, "vvv"),
    ("IFS", 2, 254, "+vv"),
    ("SWITCH", 3, 254, "+v"),
    ("CHOOSE", 2, 255, "+v"),
    ("PI TODAY NOW RAND TRUE FALSE NA", 0, 0, ""),
    ("NOT ABS INT SIGN SQRT EXP LN LOG10 SIN COS TAN ASIN ACOS ATAN DEGREES RADIANS FACT EVEN ODD N T ISBLANK ISNUMBER ISTEXT ISNONTEXT ISLOGICAL ISERROR ISERR ISNA ISODD ISEVEN LEN LOWER UPPER PROPER TRIM CLEAN VALUE CHAR UNICHAR CODE UNICODE YEAR MONTH DAY HOUR MINUTE SECOND ISOWEEKNUM DATEVALUE TIMEVALUE", 1, 1, "v"),
    ("IFERROR IFNA ROUND ROUNDUP ROUNDDOWN MOD QUOTIENT MROUND CEILING FLOOR POWER ATAN2 COMBIN PERMUT RANDBETWEEN EXACT REPT TEXT EDATE EOMONTH DAYS EFFECT NOMINAL", 2, 2, "vv"),
    ("TRUNC LOG LEFT RIGHT WEEKDAY WEEKNUM DOLLAR", 1, 2, "vv"),
    ("CEILING.MATH FLOOR.MATH FIXED NUMBERVALUE", 1, 3, "vvv"),
    ("FIND SEARCH DAYS360 YEARFRAC", 2, 3, "vvv"),
    ("MID DATE TIME DATEDIF SLN", 3, 3, "vvv"),
    ("SUBSTITUTE", 3, 4, "vvvv"),
    ("REPLACE SYD", 4, 4, "vvvv"),
    ("PMT PV FV NPER", 3, 5, "vvvvv"),
    ("IPMT PPMT", 4, 6, "vvvvvv"),
    ("RATE", 3, 6, "vvvvvv"),
    ("DB DDB", 4, 5, "vvvvv"),
];

/// The kinds of `count` values, or `None` when the function does not take that many.
fn kinds((_, min, max, pattern): &Rule, count: usize) -> Option<Vec<char>> {
    let (fixed, repeated) = pattern.split_once('+').unwrap_or((pattern, ""));
    let group = repeated.len();
    let rest = count.saturating_sub(fixed.len());
    let fits = (*min..=*max).contains(&count) && (group == 0 || rest.is_multiple_of(group));
    fits.then(|| {
        let all = fixed.chars().chain(repeated.chars().cycle());
        all.take(count).collect()
    })
}

/// Whether a part of a formula gives one value or several.
#[derive(Clone, Copy, PartialEq)]
enum Gives {
    One,
    Many,
}

/// Checks `formula` (without its `=`), written in the cell `at`. The sheets it names are called
/// `names` from then on.
pub(super) fn admit(
    parser: &mut Parser,
    formula: &str,
    at: &CellReferenceRC,
    names: &[String],
) -> Result<Admitted, FormulaIssue> {
    let look = scan(formula);
    if formula.chars().count() > MAX_CHARS || look.depth > MAX_DEPTH {
        return Err(FormulaIssue::TooLong);
    }
    let mut node = parser.parse(formula, at);
    if matches!(node, Node::ParseErrorKind(_)) {
        // Not closed for the person, as other spreadsheets do: `=SUM(A1,B2)` in a CSV without
        // quotes is cut at its comma, and would become a wrong sum without a word.
        return Err(if look.open {
            FormulaIssue::Unclosed
        } else if look.semicolon {
            FormulaIssue::Separator
        } else {
            FormulaIssue::Unreadable
        });
    }
    let mut check = Check {
        names,
        array: false,
    };
    match check.part(&mut node)? {
        Gives::One => Ok(Admitted {
            node,
            array: check.array,
        }),
        Gives::Many => Err(FormulaIssue::Several),
    }
}

/// What can be told of a formula before it is parsed.
struct Scan {
    depth: usize,
    /// A parenthesis is not closed.
    open: bool,
    semicolon: bool,
}

/// Looks at `formula` outside its texts and quoted sheet names. Deep nesting would exhaust the
/// parser's stack.
fn scan(formula: &str) -> Scan {
    let (mut quote, mut level, mut depth, mut semicolon) = (None, 0_usize, 0, false);
    for c in formula.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '{' | '[') => {
                level += 1;
                depth = depth.max(level);
            }
            (None, ')' | '}' | ']') => level = level.saturating_sub(1),
            (None, ';') => semicolon = true,
            _ => {}
        }
    }
    Scan {
        depth,
        open: level > 0,
        semicolon,
    }
}

/// A name from a formula, short enough for a message.
fn short(name: &str) -> String {
    let mut out: String = name.chars().take(40).collect();
    if out.len() < name.len() {
        out.push('…');
    }
    out
}

struct Check<'a> {
    names: &'a [String],
    array: bool,
}

impl Check<'_> {
    fn part(&mut self, node: &mut Node) -> Result<Gives, FormulaIssue> {
        match node {
            Node::BooleanKind(_)
            | Node::NumberKind(_)
            | Node::StringKind(_)
            | Node::EmptyArgKind => Ok(Gives::One),
            Node::ErrorKind(Error::ERROR | Error::NIMPL | Error::CIRC) => {
                Err(FormulaIssue::Unreadable)
            }
            Node::ErrorKind(_) => Ok(Gives::One),
            Node::ReferenceKind {
                sheet_name,
                sheet_index,
                ..
            } => self.sheet(sheet_name, *sheet_index, Gives::One),
            Node::RangeKind {
                sheet_name,
                sheet_index,
                ..
            } => self.sheet(sheet_name, *sheet_index, Gives::Many),
            Node::WrongReferenceKind { sheet_name, .. }
            | Node::WrongRangeKind { sheet_name, .. } => Err(match sheet_name {
                Some(name) => FormulaIssue::Sheet(short(name)),
                None => FormulaIssue::Unreadable,
            }),
            Node::ArrayKind(_) => Ok(Gives::Many),
            Node::OpRangeKind { left, right } => {
                for side in [left, right] {
                    if !reference(side) {
                        return Err(FormulaIssue::Unreadable);
                    }
                    self.part(side)?;
                }
                Ok(Gives::Many)
            }
            Node::OpConcatenateKind { left, right }
            | Node::OpSumKind { left, right, .. }
            | Node::OpProductKind { left, right, .. }
            | Node::OpPowerKind { left, right }
            | Node::CompareKind { left, right, .. } => {
                let sides = [self.part(left)?, self.part(right)?];
                Ok(self.each(sides.contains(&Gives::Many)))
            }
            Node::UnaryKind { right, .. } => {
                let many = self.part(right)? == Gives::Many;
                Ok(self.each(many))
            }
            Node::FunctionKind { kind, args } => {
                let name = kind.to_localized_name(get_default_language());
                self.function(&name, args)
            }
            Node::NamedFunctionKind { name, .. } => Err(FormulaIssue::Function(short(name))),
            Node::NamedVariableKind { name, .. }
            | Node::DefinedNameKind { name, .. }
            | Node::TableNameKind(name) => Err(FormulaIssue::Name(short(name))),
            Node::LambdaDefKind { .. } | Node::LambdaCallKind { .. } => {
                Err(FormulaIssue::Function("LAMBDA".into()))
            }
            Node::OpIntersectKind { .. }
            | Node::OpUnionKind(_)
            | Node::ImplicitIntersection { .. }
            | Node::SpillRangeOperator { .. }
            | Node::ParseErrorKind(_) => Err(FormulaIssue::Unreadable),
        }
    }

    /// What works on one value at a time, given `many`, works on each and gives as many.
    fn each(&mut self, many: bool) -> Gives {
        self.array |= many;
        if many {
            Gives::Many
        } else {
            Gives::One
        }
    }

    fn sheet(
        &self,
        name: &mut Option<String>,
        index: u32,
        gives: Gives,
    ) -> Result<Gives, FormulaIssue> {
        if let Some(name) = name {
            match self.names.get(index as usize) {
                Some(real) => name.clone_from(real),
                None => return Err(FormulaIssue::Sheet(short(name))),
            }
        }
        Ok(gives)
    }

    fn function(&mut self, name: &str, args: &mut [Node]) -> Result<Gives, FormulaIssue> {
        let rule = FUNCTIONS
            .iter()
            .find(|(names, ..)| names.split(' ').any(|n| n == name))
            .ok_or_else(|| FormulaIssue::Function(short(name)))?;
        let kinds = kinds(rule, args.len()).ok_or_else(|| FormulaIssue::Arguments(short(name)))?;
        let mut each = false;
        for (arg, kind) in args.iter_mut().zip(kinds) {
            if kind == 'R' && !reference(arg) {
                return Err(FormulaIssue::Arguments(short(name)));
            }
            each |= self.part(arg)? == Gives::Many && kind == 'v';
        }
        // `INDEX(A1:C5,0,1)` is a whole column.
        let line = |a: &Node| matches!(a, Node::EmptyArgKind) || *a == Node::NumberKind(0.0);
        if name == "INDEX" && args.iter().skip(1).any(line) {
            self.array = true;
            return Ok(Gives::Many);
        }
        if matches!(name, "ROW" | "COLUMN") {
            each |= args
                .iter()
                .any(|a| !matches!(a, Node::ReferenceKind { .. }));
        }
        Ok(self.each(each))
    }
}

/// Whether `node` names cells, and not only a value.
fn reference(node: &Node) -> bool {
    match node {
        Node::ReferenceKind { .. }
        | Node::RangeKind { .. }
        | Node::OpRangeKind { .. }
        | Node::WrongReferenceKind { .. }
        | Node::WrongRangeKind { .. } => true,
        Node::FunctionKind { kind, .. } => {
            kind.to_localized_name(get_default_language()) == "INDEX"
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ironcalc_base::expressions::parser::{new_parser_english, stringify::to_excel_string};
    use std::collections::HashMap;

    fn check(formula: &str) -> Result<(String, bool), FormulaIssue> {
        let sheets = vec!["Sheet1".to_string(), "Costs: May".to_string()];
        let names = vec!["Sheet1".to_string(), "Costs May".to_string()];
        let mut parser = new_parser_english(sheets, vec![], HashMap::new());
        let at = CellReferenceRC {
            sheet: "Sheet1".into(),
            row: 9,
            column: 5,
        };
        admit(&mut parser, formula, &at, &names).map(|a| (to_excel_string(&a.node, &at), a.array))
    }

    fn name(text: &str) -> String {
        text.to_string()
    }

    #[test]
    fn everyday_formulas_are_admitted_as_written() {
        for formula in [
            "SUM(B2:B8)",
            "D2-C2",
            "SUMIF($A$2:$A$8,\"Kitchen\",B2:B8)",
            "IF(D6>C6,\"Over\",\"Within\")",
            "IFERROR(A1/B1,0)",
            "VLOOKUP(A1,A2:C8,3,FALSE)",
            "INDEX(B2:B8,MATCH(A1,A2:A8,0))",
            "SUMIFS(C2:C8,A2:A8,A1,B2:B8,\">0\")",
            "TODAY()-A1",
            "ROUND(AVERAGE(B2:B8)*1.23,2)",
            "SUM(A:A)",
            "SUMPRODUCT(A2:A8,B2:B8)",
            "\"a\"&A1",
        ] {
            assert_eq!(check(formula), Ok((name(formula), false)), "{formula}");
        }
        assert_eq!(check("sum(b2:b8)"), Ok((name("SUM(B2:B8)"), false)));
    }

    #[test]
    fn a_sheet_is_called_by_its_name_in_the_workbook() {
        assert_eq!(
            check("SUM('costs: may'!B2:B3)+'Costs: May'!A1"),
            Ok((name("SUM('Costs May'!B2:B3)+'Costs May'!A1"), false))
        );
        assert_eq!(check("Other!A1"), Err(FormulaIssue::Sheet(name("Other"))));
    }

    #[test]
    fn nothing_that_reaches_outside_the_sheet_is_admitted() {
        for formula in [
            "WEBSERVICE(\"http://example.com\")",
            "_xlfn.WEBSERVICE(\"http://example.com\")",
            "HYPERLINK(\"http://example.com\",\"a\")",
            "IMAGE(\"http://example.com/a.png\")",
            "RTD(\"a\",,\"b\")",
            "CALL(\"kernel32\",\"WinExec\",\"JCJ\",\"calc\",0)",
            "REGISTER.ID(\"a\",\"b\")",
            "FILTERXML(\"<a/>\",\"//a\")",
            "ENCODEURL(\"a\")",
            "SQL.REQUEST(\"a\")",
            "INDIRECT(\"'[other.xlsx]S'!A1\")",
            "OFFSET(A1,1,1)",
            "CELL(\"filename\")",
            "INFO(\"directory\")",
            "FORMULATEXT(A1)",
            "IF(TRUE,1,HYPERLINK(\"http://example.com\"))",
            "SUM(1,IFERROR(WEBSERVICE(A1),0))",
        ] {
            assert!(
                matches!(check(formula), Err(FormulaIssue::Function(_))),
                "{formula}: {:?}",
                check(formula)
            );
        }
        for formula in [
            "cmd|'/c calc'!A1",
            "DDE(\"cmd\",\"/c calc\",\"1\")",
            "'[other.xlsx]S'!A1",
            "[1]S!A1",
            "'C:\\temp\\[other.xlsx]S'!A1",
            "'\\\\server\\share\\[b.xlsx]S'!A1",
            "'http://example.com/[b.xlsx]S'!A1",
            "SUM('file:///etc/passwd'#$Sheet1.A1)",
            "Evil!A1:B2",
            "SomeName",
            "Table[Column]",
        ] {
            assert!(check(formula).is_err(), "{formula}");
        }
    }

    #[test]
    fn the_reason_names_what_is_wrong() {
        assert_eq!(
            check("SOMA(A1:A2)"),
            Err(FormulaIssue::Function(name("SOMA")))
        );
        assert_eq!(
            check("IF(A1=Kitchen,1,2)"),
            Err(FormulaIssue::Name(name("Kitchen")))
        );
        assert_eq!(check("SUM(A1;A2)"), Err(FormulaIssue::Separator));
        // What is left of `=SUM(A1,B2)` in a CSV without quotes.
        assert_eq!(check("SUM(A1"), Err(FormulaIssue::Unclosed));
        assert_eq!(check("SUM(A1+)"), Err(FormulaIssue::Unreadable));
        assert_eq!(check("\"a;b\"+"), Err(FormulaIssue::Unreadable));
        for formula in [
            "SUM()",
            "IF()",
            "ROUND(1)",
            "TODAY(1)",
            "SUMIFS(A1:A2,B1:B2)",
            "COUNTIF(5,1)",
        ] {
            assert!(
                matches!(check(formula), Err(FormulaIssue::Arguments(_))),
                "{formula}"
            );
        }
        let long = "A".repeat(200);
        assert!(matches!(check(&format!("{long}(1)")),
            Err(FormulaIssue::Function(n)) if n.chars().count() <= 41));
    }

    #[test]
    fn formulas_over_ranges_are_told_apart() {
        for formula in [
            "SUM(A2:A4*B2:B4)",
            "MAX(IF(A2:A4>1,B2:B4))",
            "SUM(ROUND(A2:A4,0))",
        ] {
            assert_eq!(check(formula), Ok((name(formula), true)), "{formula}");
        }
        for formula in [
            "A2:A4",
            "A2:A4*2",
            "{1,2,3}",
            "ROUND(A2:A4,0)",
            "INDEX(A2:C4,0,1)",
            "IF(A1>1,B2:B4,0)",
        ] {
            assert!(
                matches!(check(formula), Err(FormulaIssue::Several)),
                "{formula}"
            );
        }
        for formula in ["SORT(A2:A4)", "FILTER(A2:A4,B2:B4>1)", "LET(x,1,x)", "A1#"] {
            assert!(check(formula).is_err(), "{formula}");
        }
    }

    #[test]
    fn a_formula_that_would_exhaust_the_parser_is_not_parsed() {
        for formula in [
            format!("{}1{}", "(".repeat(5_000), ")".repeat(5_000)),
            format!("{}1{}", "(".repeat(100), ")".repeat(100)),
            "{".repeat(100),
            "1+".repeat(5_000),
        ] {
            assert!(matches!(check(&formula), Err(FormulaIssue::TooLong)));
        }
        // Parentheses in a text are not levels.
        assert!(check(&format!("LEN(\"{}\")", "(".repeat(100))).is_ok());
    }

    #[test]
    fn every_function_on_the_list_is_one_the_engine_has() {
        for rule in FUNCTIONS {
            let kinds = kinds(rule, rule.1).unwrap();
            let given = kinds.iter().map(|k| if *k == 'R' { "A1" } else { "1" });
            let given = given.collect::<Vec<_>>().join(",");
            for function in rule.0.split(' ') {
                let formula = format!("{function}({given})");
                assert!(check(&formula).is_ok(), "{formula}: {:?}", check(&formula));
            }
        }
    }
}
