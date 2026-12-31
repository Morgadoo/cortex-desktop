//! What the text of a sheet's cell means, and how a calculated value reads (design D3 of
//! `sheet-formulas`). Formulas are written in English with decimal points on every computer, so
//! nothing here depends on the interface's language.

use serde::{Deserialize, Serialize};

/// How a number reads: it follows the cells a formula takes its numbers from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::chat) enum Kind {
    #[default]
    Plain,
    /// A currency sign, and whether it comes before the amount.
    Money(char, bool),
    Percent,
    Date,
    DateTime,
    Time,
}

/// A cell that is not a formula, as a formula reads it.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::chat) enum Typed<'a> {
    Empty,
    Number(f64, Kind),
    Bool(bool),
    Text(&'a str),
}

/// The formula a cell holds, without its `=`.
pub(in crate::chat) fn formula_of(cell: &str) -> Option<&str> {
    cell.trim()
        .strip_prefix('=')
        .map(str::trim)
        .filter(|f| !f.is_empty())
}

/// The currency signs read before or after an amount.
const SIGNS: [char; 6] = ['€', '$', '£', '¥', '₹', '₩'];
/// The last day that spreadsheets know, 9999-12-31.
const LAST_DAY: f64 = 2_958_465.0;
/// 1900-03-01. Before it, spreadsheets do not agree on the number of a day.
const FIRST_DAY: i64 = 61;

/// What `cell` means when it is not a formula. A text that starts with `=` or that would be a
/// number is written with a `'` in front, as in other spreadsheets; any other `'` is the text's.
pub(in crate::chat) fn typed(cell: &str) -> Typed<'_> {
    let text = cell.trim();
    if text.is_empty() {
        return Typed::Empty;
    }
    if let Some(rest) = text.strip_prefix('\'') {
        let quoted = rest.trim_start().starts_with(['=', '+', '-', '@'])
            || !matches!(typed(rest), Typed::Text(_) | Typed::Empty);
        return Typed::Text(if quoted { rest } else { cell });
    }
    if text.eq_ignore_ascii_case("true") || text.eq_ignore_ascii_case("false") {
        return Typed::Bool(text.eq_ignore_ascii_case("true"));
    }
    match day(text).map(|n| (n, Kind::Date)).or_else(|| amount(text)) {
        Some((n, kind)) => Typed::Number(n, kind),
        None => Typed::Text(cell),
    }
}

/// The number of the day `2026-12-31`, the only way a date is read: `5/3/2026` is two dates.
fn day(text: &str) -> Option<f64> {
    if text.len() != 10 || !text.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let date = chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?;
    let serial = (date - first()).num_days();
    (serial >= FIRST_DAY).then_some(serial as f64)
}

/// Day 0 of a spreadsheet's calendar.
fn first() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(1899, 12, 30).unwrap_or_default()
}

/// A number with its sign, and a currency sign or a percent sign.
fn amount(text: &str) -> Option<(f64, Kind)> {
    let (negative, body) = sign(text);
    if let Some(body) = body.strip_suffix('%') {
        let n = plain(body.trim_end())?;
        return Some((if negative { -n } else { n } / 100.0, Kind::Percent));
    }
    let (body, kind, negative) = if let Some(rest) = body.strip_prefix(SIGNS) {
        // `€-20` as well as `-€20`, and never both signs.
        let (inner, rest) = sign(rest.trim_start());
        if inner && negative {
            return None;
        }
        let mark = body.chars().next()?;
        (rest, Kind::Money(mark, true), negative || inner)
    } else if let Some(rest) = body.strip_suffix(SIGNS) {
        let mark = body.chars().next_back()?;
        (rest.trim_end(), Kind::Money(mark, false), negative)
    } else {
        (body, Kind::Plain, negative)
    };
    let n = plain(body)?;
    Some((if negative { -n } else { n }, kind))
}

/// Whether `text` is negative, and the rest of it.
fn sign(text: &str) -> (bool, &str) {
    match text.strip_prefix(['-', '\u{2212}']) {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    }
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// `1.234.567` without its marks: one to three digits, then groups of exactly three.
fn grouped(text: &str, mark: impl Fn(char) -> bool) -> Option<String> {
    let mut parts = text.split(mark);
    let head = parts.next()?;
    let whole = digits(head) && head.len() <= 3 && !head.starts_with('0');
    let mut out = head.to_string();
    for part in parts {
        if part.len() != 3 || !digits(part) {
            return None;
        }
        out.push_str(part);
    }
    whole.then_some(out)
}

/// A number without sign, as people write it. A comma is the decimal mark only when it cannot
/// separate thousands: `12,50` is twelve and a half, `1,234` over a thousand.
fn plain(text: &str) -> Option<f64> {
    let space = |c: char| matches!(c, ' ' | '\u{a0}' | '\u{202f}');
    if let Some((base, power)) = text.split_once(['e', 'E']) {
        let power_digits = power.strip_prefix(['+', '-']).unwrap_or(power);
        let (whole, part) = base.split_once('.').unwrap_or((base, "0"));
        let fits = digits(whole) && digits(part) && digits(power_digits);
        return text.parse().ok().filter(|n: &f64| fits && n.is_finite());
    }
    let (commas, dots) = (text.matches(',').count(), text.matches('.').count());
    let decimal = match (commas, dots) {
        (0, 1) => text.rfind('.'),
        (1, 0) if text.contains(space) || grouped(text, |c| c == ',').is_none() => text.rfind(','),
        (1.., 1) if text.rfind('.') > text.rfind(',') => text.rfind('.'),
        (1, 1..) if text.rfind(',') > text.rfind('.') => text.rfind(','),
        _ => None,
    };
    let (whole, part) = match decimal {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    if part.is_some_and(|p| !digits(p)) {
        return None;
    }
    let mark = whole.chars().find(|c| !c.is_ascii_digit());
    let whole = match mark {
        Some(c) if space(c) => grouped(whole, space)?,
        Some(c @ (',' | '.')) => grouped(whole, |x| x == c)?,
        Some(_) => return None,
        None if whole.is_empty() && part.is_some() => "0".to_string(),
        // `007` is a code, not seven.
        None if !digits(whole) || (whole.len() > 1 && whole.starts_with('0')) => return None,
        None => whole.to_string(),
    };
    format!("{whole}.{}", part.unwrap_or("0")).parse().ok()
}

/// Whether `n` shows without decimals at two places.
fn whole(n: f64) -> bool {
    (n - n.round()).abs() < 0.005
}

/// `n` with at most `places` decimals and no zeros at the end.
fn trimmed(n: f64, places: usize) -> String {
    let text = format!("{n:.places$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    if text == "-0" { "0" } else { text }.to_string()
}

/// A calculated number as the grid and a CSV show it.
pub(in crate::chat) fn shown(n: f64, kind: Kind) -> String {
    let calendar = (0.0..LAST_DAY + 1.0).contains(&n);
    match kind {
        Kind::Money(mark, before) => {
            let amount = format!("{:.*}", if whole(n) { 0 } else { 2 }, n.abs());
            let minus = if n < 0.0 && amount != "0" { "-" } else { "" };
            if before {
                format!("{minus}{mark}{amount}")
            } else {
                format!("{minus}{amount} {mark}")
            }
        }
        Kind::Percent => format!("{}%", trimmed(n * 100.0, 2)),
        Kind::Date if calendar => at(n.floor(), "%Y-%m-%d"),
        Kind::DateTime if calendar => at(n, "%Y-%m-%d %H:%M"),
        Kind::Time if calendar => at(n, "%H:%M"),
        _ => general(n),
    }
}

fn at(serial: f64, format: &str) -> String {
    let minutes = (serial * 1440.0).round() as i64;
    first()
        .and_time(chrono::NaiveTime::MIN)
        .checked_add_signed(chrono::Duration::minutes(minutes))
        .map_or_else(|| general(serial), |t| t.format(format).to_string())
}

/// A plain number: at most nine decimals, and a power of ten when it is very large or small.
fn general(n: f64) -> String {
    let size = n.abs();
    if size == 0.0 {
        return "0".into();
    }
    if !(1e-4..1e15).contains(&size) {
        let text = format!("{n:.5E}");
        let (base, power) = text.split_once('E').unwrap_or((&text, "0"));
        let base = base.trim_end_matches('0').trim_end_matches('.');
        let plus = if power.starts_with('-') { "" } else { "+" };
        return format!("{base}E{plus}{power}");
    }
    let before = size.log10().floor().max(0.0) as usize + 1;
    trimmed(n, 9.min(15_usize.saturating_sub(before)))
}

/// The number format of an exported cell; `None` for a plain number.
pub(in crate::chat) fn excel_format(n: f64, kind: Kind) -> Option<String> {
    let cents = if whole(n) { "#,##0" } else { "#,##0.00" };
    Some(match kind {
        Kind::Plain => return None,
        Kind::Money(mark, true) => format!("\"{mark}\"{cents}"),
        Kind::Money(mark, false) => format!("{cents} \"{mark}\""),
        Kind::Percent if whole(n * 100.0) => "0%".into(),
        Kind::Percent => "0.0#%".into(),
        Kind::Date => "yyyy-mm-dd".into(),
        Kind::DateTime => "yyyy-mm-dd hh:mm".into(),
        Kind::Time => "hh:mm".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(text: &str) -> Option<f64> {
        match typed(text) {
            Typed::Number(n, _) => Some(n),
            _ => None,
        }
    }

    #[test]
    fn numbers_are_read_as_people_write_them() {
        for (text, n) in [
            ("1200", 1200.0),
            ("1 200", 1200.0),
            ("1\u{a0}200,50", 1200.5),
            ("1,234", 1234.0),
            ("1,234.50", 1234.5),
            ("12,50", 12.5),
            ("0,125", 0.125),
            ("1.234,56", 1234.56),
            ("1.234.567", 1_234_567.0),
            ("1.234", 1.234),
            ("-3.5", -3.5),
            ("+4", 4.0),
            ("1e5", 1e5),
            (".5", 0.5),
        ] {
            assert_eq!(number(text), Some(n), "{text}");
            assert_eq!(typed(text), Typed::Number(n, Kind::Plain), "{text}");
        }
    }

    #[test]
    fn what_is_not_a_number_stays_a_text() {
        for text in [
            "12 34",
            "1,23,456",
            "1.2.3",
            "007",
            "5/3/2026",
            "10:30",
            "inf",
            "NaN",
            "1e999",
            "-",
            "€",
            "%",
            "3 rooms",
            "2026-13-01",
            "2026-02-30",
            "1,2,3",
            "--5",
            "12%%",
        ] {
            assert_eq!(typed(text), Typed::Text(text), "{text}");
        }
    }

    #[test]
    fn money_percent_and_dates_keep_their_kind() {
        assert_eq!(typed("€300"), Typed::Number(300.0, Kind::Money('€', true)));
        assert_eq!(
            typed("1.200,50 €"),
            Typed::Number(1200.5, Kind::Money('€', false))
        );
        assert_eq!(typed("-$20"), Typed::Number(-20.0, Kind::Money('$', true)));
        assert_eq!(typed("12%"), Typed::Number(0.12, Kind::Percent));
        assert_eq!(typed("2026-12-31"), Typed::Number(46387.0, Kind::Date));
    }

    #[test]
    fn texts_and_empty_cells() {
        assert_eq!(typed("  "), Typed::Empty);
        assert_eq!(typed("true"), Typed::Bool(true));
        // A leading ' says that what follows is a text.
        assert_eq!(typed("'=SUM(A1)"), Typed::Text("=SUM(A1)"));
        assert_eq!(typed("'12"), Typed::Text("12"));
        assert_eq!(typed("'tis"), Typed::Text("'tis"));
        assert_eq!(formula_of(" =SUM(A1) "), Some("SUM(A1)"));
        assert_eq!(formula_of("'=SUM(A1)"), None);
        assert_eq!(formula_of("="), None);
    }

    #[test]
    fn results_read_like_the_cells_they_come_from() {
        assert_eq!(shown(1550.0, Kind::Plain), "1550");
        assert_eq!(shown(0.1 + 0.2, Kind::Plain), "0.3");
        assert_eq!(shown(1.0 / 3.0, Kind::Plain), "0.333333333");
        assert_eq!(shown(-0.0, Kind::Plain), "0");
        assert_eq!(shown(3e20, Kind::Plain), "3E+20");
        assert_eq!(shown(1.5e-7, Kind::Plain), "1.5E-7");
        assert_eq!(shown(600.0, Kind::Money('€', true)), "€600");
        assert_eq!(shown(-312.5, Kind::Money('€', true)), "-€312.50");
        assert_eq!(shown(312.499_999, Kind::Money('€', false)), "312.50 €");
        assert_eq!(shown(1.12, Kind::Percent), "112%");
        assert_eq!(shown(0.125, Kind::Percent), "12.5%");
        assert_eq!(shown(46388.0, Kind::Date), "2027-01-01");
        assert_eq!(shown(46387.5, Kind::DateTime), "2026-12-31 12:00");
        assert_eq!(shown(0.4375, Kind::Time), "10:30");
        // Not a day of the calendar: the number, not a made-up date.
        assert_eq!(shown(-5.0, Kind::Date), "-5");
    }

    #[test]
    fn a_shown_result_reads_back_as_itself() {
        for (n, kind) in [
            (1550.0, Kind::Plain),
            (-312.5, Kind::Money('€', true)),
            (0.12, Kind::Percent),
            (46387.0, Kind::Date),
        ] {
            assert_eq!(typed(&shown(n, kind)), Typed::Number(n, kind));
        }
    }

    #[test]
    fn excel_gets_a_format_for_what_is_not_a_plain_number() {
        assert_eq!(excel_format(3.0, Kind::Plain), None);
        assert_eq!(
            excel_format(300.0, Kind::Money('€', true)).as_deref(),
            Some("\"€\"#,##0")
        );
        assert_eq!(
            excel_format(300.5, Kind::Money('€', false)).as_deref(),
            Some("#,##0.00 \"€\"")
        );
        assert_eq!(excel_format(0.5, Kind::Percent).as_deref(), Some("0%"));
        assert_eq!(
            excel_format(46387.0, Kind::Date).as_deref(),
            Some("yyyy-mm-dd")
        );
    }
}
