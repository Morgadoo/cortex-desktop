//! Reading a part of a canvas (change `one-prompt-loop`).
//!
//! The prompt carries only the start of a long canvas. Without a way to the rest, the model edits
//! text it cannot see: its edits miss, and it writes the whole canvas again or gives up. A `read`
//! returns a range of lines, or the places where some text is, exactly as edits must quote it.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};

use super::{app_files, file_in, load_to, AppFile, Depth, PROMPT_CHARS};
use crate::chat::error::ChatError;

/// Characters one read returns at most.
const MAX_CHARS: usize = 16_000;
/// Lines a read returns when it does not say how many.
const LINES: usize = 250;
/// Lines shown before and after each place where the text was found.
const AROUND: usize = 12;
/// Places shown for one search; the rest are counted.
const PLACES: usize = 6;

/// The `read` of a `canvas` call.
#[derive(Debug, Clone, Default, Deserialize)]
pub(in crate::chat) struct Read {
    /// Show the places where this text is.
    find: Option<String>,
    /// Or show lines from this one, counted from 1.
    from_line: Option<usize>,
    lines: Option<usize>,
}

/// The `read` of a `canvas` call's `arguments`, when reading is all it asks for. A model may fill
/// in every field it knows: an empty `read` is none, and a call that also changes the canvas is
/// taken as that change.
pub(in crate::chat) fn asked(arguments: &Map<String, Value>) -> Option<&Value> {
    let given = |value: &&Value| match value {
        Value::Null => false,
        Value::String(text) => !text.trim().is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(fields) => !fields.is_empty(),
        _ => true,
    };
    let field = |name: &str| arguments.get(name).filter(given);
    let changes = ["content", "edits", "files", "page"]
        .iter()
        .any(|f| field(f).is_some());
    field("read").filter(|_| !changes)
}

/// What `read` asks for of `text`: each part under a line that says which lines it holds.
pub(in crate::chat) fn read(text: &str, read: &Read) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let (ranges, about) = match read
        .find
        .as_deref()
        .map(str::trim)
        .filter(|f| !f.is_empty())
    {
        Some(find) => places(text, &lines, find),
        None => {
            let from = read.from_line.unwrap_or(1).saturating_sub(1);
            if from >= lines.len() {
                return format!("The canvas ends at line {}.\n", lines.len());
            }
            let to = from.saturating_add(read.lines.unwrap_or(LINES).max(1));
            (std::iter::once(from..to.min(lines.len())).collect(), None)
        }
    };
    let mut out = about.unwrap_or_default();
    for range in ranges {
        let left = MAX_CHARS.saturating_sub(out.chars().count());
        out.push_str(&part(&lines, range, left));
    }
    out
}

/// The ranges of lines around each place where `find` starts, joined where they touch, and a
/// sentence on how many there are.
fn places(text: &str, lines: &[&str], find: &str) -> (Vec<std::ops::Range<usize>>, Option<String>) {
    let starts: Vec<usize> = text.match_indices(find).map(|(at, _)| at).collect();
    if starts.is_empty() {
        return (
            Vec::new(),
            Some("That text is not in the canvas. Search for a shorter part of it.".into()),
        );
    }
    let tall = find.lines().count().max(1);
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    for at in starts.iter().take(PLACES) {
        let line = text[..*at].matches('\n').count();
        let (from, to) = (
            line.saturating_sub(AROUND),
            (line + tall + AROUND).min(lines.len()),
        );
        match ranges.last_mut() {
            Some(last) if from <= last.end => last.end = to.max(last.end),
            _ => ranges.push(from..to),
        }
    }
    let shown = starts.len().min(PLACES);
    let about = format!("Found in {} place(s); {shown} shown.\n", starts.len());
    (ranges, Some(about))
}

/// Lines `range` of `lines` under a heading, at most `room` characters of them.
fn part(lines: &[&str], range: std::ops::Range<usize>, room: usize) -> String {
    let (mut body, mut end) = (String::new(), range.start);
    let mut used = 0;
    for line in &lines[range.clone()] {
        used += line.chars().count() + 1;
        if used > room {
            break;
        }
        body.push_str(line);
        body.push('\n');
        end += 1;
    }
    let more = match end {
        _ if end == range.start && !range.is_empty() => {
            return format!("[Line {} is too long to show here.]\n", end + 1)
        }
        end if end < range.end => format!("; read on with from_line {}", end + 1),
        _ => String::new(),
    };
    format!(
        "[Lines {} to {end} of {}{more}]\n{body}",
        range.start + 1,
        lines.len()
    )
}

/// The part that `ask` names of canvas `id`, or of one `file` of an app that has several.
pub(in crate::chat) fn part_of(
    config_dir: &Path,
    conversation_id: &str,
    id: &str,
    file: Option<&str>,
    ask: &Read,
) -> Result<String, ChatError> {
    let canvas = load_to(config_dir, id, Depth::Head)?;
    if canvas.conversation_id != conversation_id {
        return Err(ChatError::Invalid(
            "That canvas belongs to another conversation.".into(),
        ));
    }
    if canvas.kind == "image" {
        return Err(ChatError::Invalid("An image has no text to read.".into()));
    }
    let content = super::without_data_urls(canvas.content());
    match app_files(&content) {
        Some(files) => Ok(read(&files[file_in(&files, file)?].content, ask)),
        None => Ok(read(&content, ask)),
    }
}

/// A canvas's text as the prompt shows it: whole when it is short, else its start and how to read
/// the rest. An app of several files shows each under its name.
pub(super) fn shown(id: &str, content: &str) -> String {
    let Some(files) = app_files(content) else {
        return start_of(id, None, content, PROMPT_CHARS);
    };
    let mut room = PROMPT_CHARS;
    let mut out = Vec::new();
    for AppFile { path, content } in &files {
        let text = start_of(id, Some(path), content, room);
        room = room.saturating_sub(content.chars().count());
        out.push(format!("<file path=\"{path}\">\n{text}\n</file>"));
    }
    out.join("\n")
}

/// The start of `text`, at most `max` characters, and where it stops what is missing and how to
/// read it.
fn start_of(id: &str, file: Option<&str>, text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let start: String = text.chars().take(max).collect();
    // Whole lines, unless one line alone is longer than that.
    let start = start
        .rsplit_once('\n')
        .map_or(start.as_str(), |(whole, _)| whole);
    let next = start.lines().count() + 1;
    let mut ask = serde_json::json!({ "id": id, "read": { "from_line": next } });
    if let Some(file) = file {
        ask["file"] = file.into();
    }
    format!(
        "{start}\n[Lines {next} to {} are not shown here. Before you change a part you do not see, read it with `canvas`: \
         {ask}, or `read` with {{\"find\":\"some text in it\"}}.]",
        text.lines().count()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long() -> String {
        (1..=1_000)
            .map(|n| format!("line {n}: something\n"))
            .collect()
    }

    #[test]
    fn a_call_that_changes_the_canvas_is_not_a_read() {
        let reads = |arguments: Value| asked(arguments.as_object().unwrap()).is_some();
        assert!(reads(
            serde_json::json!({ "read": { "from_line": 1 }, "edits": [], "content": "" })
        ));
        assert!(!reads(serde_json::json!({ "read": {}, "content": "<p>" })));
        let edit = serde_json::json!([{ "op": "delete", "find": "a" }]);
        assert!(!reads(
            serde_json::json!({ "read": { "find": "a" }, "edits": edit })
        ));
    }

    #[test]
    fn a_range_is_read_exactly() {
        let ask = Read {
            from_line: Some(500),
            lines: Some(2),
            ..Read::default()
        };
        assert_eq!(
            read(&long(), &ask),
            "[Lines 500 to 501 of 1000]\nline 500: something\nline 501: something\n"
        );
        let past = Read {
            from_line: Some(5_000),
            ..Read::default()
        };
        assert_eq!(read(&long(), &past), "The canvas ends at line 1000.\n");
    }

    #[test]
    fn a_long_range_says_where_to_read_on() {
        let ask = Read {
            lines: Some(1_000),
            ..Read::default()
        };
        let shown = read(&long(), &ask);
        assert!(shown.chars().count() < MAX_CHARS + 200);
        let next: usize = shown
            .split("from_line ")
            .nth(1)
            .unwrap()
            .split(']')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(
            !shown.contains(&format!("line {next}:"))
                && shown.contains(&format!("line {}:", next - 1))
        );
    }

    #[test]
    fn text_is_found_with_the_lines_around_it() {
        let find = |text: &str| {
            read(
                &long(),
                &Read {
                    find: Some(text.into()),
                    ..Read::default()
                },
            )
        };
        let one = find("line 640:");
        assert!(one.starts_with("Found in 1 place(s)"), "{one}");
        assert!(
            one.contains("line 628:") && one.contains("line 652:") && !one.contains("line 653:")
        );
        assert!(find("something").starts_with("Found in 1000 place(s); 6 shown."));
        assert!(find("nowhere").contains("not in the canvas"));
    }

    #[test]
    fn the_prompt_says_what_it_leaves_out() {
        assert_eq!(shown("c1", "short"), "short");
        let text = shown("c1", &long());
        let next: usize = text
            .split("[Lines ")
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(
            text.contains(&format!("line {}:", next - 1))
                && !text.contains(&format!("line {next}:"))
        );
        let ask = format!(r#"{{"id":"c1","read":{{"from_line":{next}}}}}"#);
        assert!(
            text.contains(&ask) && text.contains("to 1000 are not shown"),
            "{text}"
        );
    }

    #[test]
    fn an_app_of_several_files_shows_each_as_it_is() {
        let file = |path: &str, content: String| AppFile {
            path: path.into(),
            content,
        };
        let files = [
            file("index.html", "<p class=\"a\">Hi</p>\n".into()),
            file("app.js", long()),
            file("last.js", long()),
        ];
        let text = shown("c1", &super::super::bundle(&files).unwrap());
        assert!(
            text.contains("<p class=\"a\">Hi</p>"),
            "as an edit must quote it"
        );
        assert!(text.contains(r#""file":"app.js""#) && text.contains(r#""file":"last.js""#));
        assert!(text.chars().count() < PROMPT_CHARS + 1_500);
    }
}
