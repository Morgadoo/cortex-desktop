//! Which corrections of an answer are made: only those whose evidence was really seen.
//!
//! A model that rewrites its whole answer after a check puts right what was wrong and spoils what
//! was right: measured, 3.7 % became 3.8 % beside the corrected sentence. So it may only name
//! exact words and what they become, with the words that show it. The app looks both up: words
//! nobody printed or sent change nothing, and neither does a number that comes from nowhere.

use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

/// Corrections taken from one reply.
const MOST: usize = 24;
/// A run of the evidence this long must be in what was seen: models join two pieces with dots or
/// put a word of their own before a quote.
const QUOTE: usize = 16;
/// Of a correction, more than what it replaces: room for a part that was missing.
const ADDED: usize = 1_500;

/// One correction the model asks for.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(super) struct Change {
    pub(super) find: String,
    pub(super) with: String,
    evidence: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Reply {
    changes: Option<Vec<Change>>,
}

/// The corrections in the model's reply; `None` when it is not the JSON it was asked for.
pub(super) fn read(reply: &str) -> Option<Vec<Change>> {
    let json = reply.get(reply.find('{')?..=reply.rfind('}')?)?;
    let mut changes = serde_json::from_str::<Reply>(json).ok()?.changes?;
    changes.retain(|change| change.find != change.with);
    changes.truncate(MOST);
    Some(changes)
}

/// What the corrections are held against. A program that prints what the model wrote into it shows
/// nothing: measured, the right year of a study was put wrong that way. So what a program printed
/// counts only where it was not already written in one.
pub(super) struct Seen {
    /// The request and what the tools gave, made plain for looking up, and their numbers.
    text: String,
    numbers: Vec<f64>,
    printed: String,
    worked_out: Vec<f64>,
    programs: String,
    in_programs: Vec<f64>,
    /// What the answer says elsewhere can put one place of it right.
    in_answer: Vec<f64>,
}

impl Seen {
    pub(super) fn new(text: &str, printed: &str, programs: &str, answer: &str) -> Self {
        let in_programs = values(programs);
        let mut worked_out = values(printed);
        worked_out.retain(|value| !in_programs.contains(value));
        Self {
            text: plain(text),
            numbers: values(text),
            printed: plain(printed),
            worked_out,
            programs: plain(programs),
            in_programs,
            in_answer: values(answer),
        }
    }

    /// Whether `evidence`, or a run of it long enough to be no accident, was seen.
    fn quoted(&self, evidence: &str) -> bool {
        let evidence = Vec::from_iter(plain(evidence).chars());
        if evidence.is_empty() {
            return false;
        }
        let mut runs = evidence.windows(QUOTE.min(evidence.len()));
        runs.any(|run| {
            let run = String::from_iter(run);
            self.text.contains(&run) || self.printed.contains(&run) && !self.programs.contains(&run)
        })
    }

    /// Whether every number `with` brings in was seen, to the digits it is given with.
    fn has_numbers(&self, find: &str, with: &str, code: bool) -> bool {
        let old = values(find);
        let seen = |(value, places): (f64, i32)| {
            let near = |seen: &f64| (seen - value).abs() <= 0.5 * 10f64.powi(-places) + 1e-9;
            // A year is not worked out: it comes from the request or from a source.
            let year = places == 0 && (1900.0..=2100.0).contains(&value);
            let mut known = self.numbers.iter().chain(&self.worked_out);
            // A share is often printed as 0.066 and written as 6.6 %.
            old.contains(&value)
                || known.any(|n| near(n) || near(&(n * 100.0)))
                || !year && self.in_answer.contains(&value)
                || code && self.in_programs.contains(&value)
        };
        NUMBER.find_iter(with).all(|number| {
            let number = number.as_str();
            let apart = || {
                let mut parts = number.split(SPACES);
                parts.all(|part| readings(part).into_iter().any(seen))
            };
            readings(number).into_iter().any(seen) || apart()
        })
    }
}

/// `answer` with the corrections that hold, those made and those refused, each with the reason.
pub(super) fn made(
    answer: &str,
    changes: &[Change],
    seen: &Seen,
) -> (String, Vec<Change>, Vec<(Change, &'static str)>) {
    let mut text = answer.to_string();
    let (mut kept, mut refused) = (Vec::new(), Vec::new());
    for change in changes {
        let Change {
            find,
            with,
            evidence,
        } = change;
        let times = answer.matches(find.as_str()).count();
        let why = if find.trim().is_empty() || times != 1 {
            Some("its `find` is not in the answer exactly once")
        } else if with.chars().count() > find.chars().count() + ADDED {
            Some("it adds too much at once")
        } else if !seen.quoted(evidence) {
            Some("its evidence was not printed, sent or seen in those words")
        } else if !seen.has_numbers(find, with, in_code(answer, find)) {
            Some("a new number in it was not printed or seen")
        } else {
            None
        };
        if let Some(why) = why {
            refused.push((change.clone(), why));
        } else if text.matches(find.as_str()).count() == 1 {
            text = text.replacen(find.as_str(), with, 1);
            kept.push(change.clone());
        }
        // Otherwise a correction before it already changed those words.
    }
    // A check corrects an answer: one that takes most of it away is something else.
    let (before, after) = (answer.chars().count(), text.chars().count());
    if after * 3 < before * 2 {
        let why = "together they take away too much of the answer";
        return (
            answer.into(),
            Vec::new(),
            changes.iter().cloned().map(|c| (c, why)).collect(),
        );
    }
    (text, kept, refused)
}

/// Whether `part` of `text` stands in a code block.
fn in_code(text: &str, part: &str) -> bool {
    let before = text.find(part).and_then(|at| text.get(..at));
    before.is_some_and(|before| before.matches("```").count() % 2 == 1)
}

/// How much of `answer` a program can prove: its numbers, those in code left out, and the lines
/// of its longest block of code a program can run.
pub(super) fn provable(answer: &str) -> (usize, usize) {
    let (mut numbers, mut lines) = (0, 0);
    for (at, part) in answer.split("```").enumerate() {
        if at % 2 == 0 {
            numbers += part.lines().map(figures).sum::<usize>();
            continue;
        }
        let (language, code) = part.split_once('\n').unwrap_or_default();
        let language = language.trim().to_ascii_lowercase();
        if RUNS.contains(&language.as_str()) {
            lines = lines.max(code.trim().lines().count());
        }
    }
    (numbers, lines)
}

/// The numbers a line says: not the one of a list, nor one inside a name such as `h1`.
fn figures(line: &str) -> usize {
    let line = line.trim_start();
    let item = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let line = match item.strip_prefix(['.', ')']) {
        Some(rest) if rest.starts_with(' ') => rest,
        _ => line,
    };
    let named = |at: usize| {
        line[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphabetic)
    };
    let numbers = NUMBER.find_iter(line);
    numbers.filter(|number| !named(number.start())).count()
}

/// Languages of a code block that `run_code` runs.
const RUNS: [&str; 8] = [
    "python",
    "py",
    "python3",
    "javascript",
    "js",
    "bash",
    "sh",
    "shell",
];

/// The spaces between the thousands of a number, as languages write them.
const SPACES: [char; 3] = [' ', '\u{a0}', '\u{202f}'];
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\d{1,3}(?:[ \x{a0}\x{202f}]\d{3})+\b(?:[.,]\d+)?|\d+(?:[.,]\d+)*")
        .expect("a fixed pattern")
});

/// Every number in `text`, in each way it can be read.
fn values(text: &str) -> Vec<f64> {
    let mut all = Vec::new();
    for number in NUMBER.find_iter(text) {
        let number = number.as_str();
        all.extend(readings(number).into_iter().map(|(value, _)| value));
        if number.contains(SPACES) {
            // Perhaps two numbers beside each other.
            let parts = number.split(SPACES).flat_map(readings);
            all.extend(parts.map(|(value, _)| value));
        }
    }
    all
}

/// What a number as written can mean, with the digits after its decimal mark: "13.025" is
/// thirteen thousand in one language and thirteen in another.
fn readings(number: &str) -> Vec<(f64, i32)> {
    let number = number.replace(SPACES, "");
    let whole = number.replace(['.', ','], "");
    let mut all = Vec::new();
    let marks = number.matches(['.', ',']).count();
    if let Some((before, after)) = number.rsplit_once(['.', ',']) {
        let decimal = format!("{}.{after}", before.replace(['.', ','], ""));
        // Two equal marks part thousands; two that differ end with the decimal one.
        let same = number.contains('.') != number.contains(',');
        if marks == 1 || !same {
            all.extend(decimal.parse().ok().map(|v| (v, after.len() as i32)));
        }
        if after.len() == 3 && same {
            all.extend(whole.parse().ok().map(|v| (v, 0)));
        }
    } else {
        all.extend(whole.parse().ok().map(|v| (v, 0)));
    }
    all
}

/// `text` for looking words up in it: one space between words, small letters, and what a report
/// writes as `\n` and `\"` as they were.
fn plain(text: &str) -> String {
    let text = text.replace("\\n", " ").replace("\\\"", "\"");
    let words = Vec::from_iter(text.split_whitespace());
    words.join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str =
        "Rent is 1 950 € in all, 4.8 % more.\n```python\nend += 12 * 60\n```\nIt fell in May.";

    fn change(find: &str, with: &str, evidence: &str) -> Change {
        Change {
            find: find.into(),
            with: with.into(),
            evidence: evidence.into(),
        }
    }

    fn seen() -> Seen {
        let printed =
            "total of B = 1953.12 -> FAILS\ngrowth 0.0496\nlowest month: April\\nas written 0:30";
        Seen::new("A loan.", printed, "end += 24 * 60", ANSWER)
    }

    #[test]
    fn a_correction_is_made_only_with_evidence_that_was_seen() {
        let right = [
            change("1 950 €", "1 953 €", "total of B = 1953.12 -> FAILS"),
            change("4.8 %", "5.0 %", "... growth 0.0496 lowest month"),
            change("fell in May", "fell in April", "lowest  month: april"),
            change("12 * 60", "24 * 60", "As written 0:30 "),
        ];
        let (text, kept, refused) = made(ANSWER, &right, &seen());
        assert_eq!((kept.len(), refused.len()), (4, 0), "{refused:?}");
        for part in ["1 953 €", "5.0 %", "24 * 60", "fell in April"] {
            assert!(text.contains(part), "{text}");
        }
        let wrong = [
            change("1 950 €", "1 953 €", "a careful sum gives 1953"),
            change("1 950 €", "1 960 €", "total of B = 1953.12 -> FAILS"),
            change("4.8 %", "24 %", "total of B = 1953.12 -> FAILS"),
            change("n", "m", "total of B = 1953.12 -> FAILS"),
            change("not there", "x", "total of B = 1953.12 -> FAILS"),
            change("4.8 %", "", ""),
        ];
        let (text, kept, refused) = made(ANSWER, &wrong, &seen());
        assert_eq!((text.as_str(), kept.len(), refused.len()), (ANSWER, 0, 6));
    }

    #[test]
    fn a_program_that_prints_what_was_written_into_it_shows_nothing() {
        let answer =
            "Sleep improved (Smith, 2015). Jones (2016) agrees. Net 1190.40, later 1090.40.";
        let program =
            "ref = 'Smith, study of sleep 2016'; print(ref); print(561 + 455 + 74.4, 1090.40)";
        let printed = "Smith, study of sleep 2016\nnet total is 1090.4 and not as said";
        let seen = Seen::new("When should school start?", printed, program, answer);
        let year = |proof: &str| change("(Smith, 2015)", "(Smith, 2016)", proof);
        for proof in ["Smith, study of sleep 2016", "net total is 1090.4 and not"] {
            assert!(made(answer, &[year(proof)], &seen).1.is_empty(), "{proof}");
        }
        let sum = change("Net 1190.40", "Net 1090.40", "net total is 1090.4 and not");
        assert_eq!(made(answer, &[sum], &seen).1.len(), 1);
        let read = Seen::new("Smith, study of sleep, 2016", "", program, answer);
        assert_eq!(
            made(answer, &[year("study of sleep, 2016")], &read).1.len(),
            1
        );
    }

    #[test]
    fn a_check_never_takes_most_of_the_answer_away() {
        let all = change(ANSWER, "Rent.", "total of B = 1953.12 -> FAILS");
        let (text, kept, refused) = made(ANSWER, &[all], &seen());
        assert_eq!((text.as_str(), kept.len(), refused.len()), (ANSWER, 0, 1));
    }

    #[test]
    fn words_changed_twice_are_changed_once() {
        let proof = "total of B = 1953.12 -> FAILS";
        let both = [
            change("is 1 950 € in all", "is 1 953 € in all", proof),
            change("1 950 €", "1 953 €", proof),
        ];
        let (text, kept, refused) = made(ANSWER, &both, &seen());
        assert!(text.contains("is 1 953 € in all"));
        assert_eq!((kept.len(), refused.len()), (1, 0));
    }

    #[test]
    fn numbers_are_read_as_each_language_writes_them() {
        let has = |text: &str, value: f64| values(text).contains(&value);
        for text in ["13 025", "13\u{202f}025", "13.025", "13,025", "13025"] {
            assert!(has(text, 13_025.0), "{text}");
        }
        assert!(
            has("1.234,56", 1234.56) && has("1,234.56", 1234.56) && has("1.234.567", 1_234_567.0)
        );
        assert!(has("3,7497", 3.7497) && has("250 120", 250.0));
        let seen = Seen::new("", "3.7497", "", "");
        assert!(seen.has_numbers("", "3,7", false) && !seen.has_numbers("", "3,8", false));
    }

    #[test]
    fn the_reply_is_read_with_words_around_it() {
        let reply = "Done:\n{\"changes\":[{\"find\":\"a\",\"with\":\"b\",\"evidence\":\"c\"},{\"find\":\"a\",\"with\":\"a\"}]}";
        assert_eq!(read(reply), Some(vec![change("a", "b", "c")]));
        assert_eq!(read("{\"changes\":[]}"), Some(Vec::new()));
        for reply in ["", "all holds", "{}", "}{"] {
            assert_eq!(read(reply), None, "{reply}");
        }
    }

    #[test]
    fn what_a_program_can_prove_is_counted() {
        assert_eq!(provable("Canberra, since 1913."), (1, 0));
        let answer = "1. h1 1 2,5 3\n```python\na = 1\nb = 2\n```\n4\n```html\n<b>5</b>\n```";
        assert_eq!(provable(answer), (4, 2));
    }
}
