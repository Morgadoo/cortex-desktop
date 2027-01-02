//! The files a person attached in a chat, for the programs that the model runs in it (change
//! `goal-and-proof`). A model that has a table only as text copied its numbers into a program by
//! hand, or counted by reading; a program that opens the file does neither.
//!
//! They are named here once for the whole chat, so that the note under a message, and the folder
//! a program finds them in, say the same.

use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::{Captures, Regex};
use rig_core::completion::message::{Message, UserContent};

use super::*;
use crate::chat::sandbox::{Attachments, ATTACHED};
use crate::chat::storage::uploads;
use crate::tools::session_scope::SessionScope;

/// The most bytes of them that a run is given.
const MOST_BYTES: usize = 20 * 1024 * 1024;

/// Kinds of file that the app reads into text when they are attached.
const READ_INTO_TEXT: &[&str] = &[
    "pdf", "docx", "pptx", "odt", "odp", "zip", "xlsx", "xlsm", "xlsb", "xls", "ods",
];

/// The note the message box writes for files that went to the "Uploads" library, each with its
/// name and, in brackets, the document's id. Older messages have no ids.
static NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(\(Attached and kept in the "Uploads" library: )((?:"[^"]*"(?: \[[0-9a-fA-F-]{36}\])?(?:, )?)+)(\. Search it with search_library[^)]*)\)"#,
    )
    .expect("a valid pattern")
});
static KEPT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""([^"]*)" \[([0-9a-fA-F-]{36})\]"#).expect("a valid pattern"));

/// Where the text of a file is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Source {
    /// In the message.
    Message(String),
    /// A document of a library, by its id.
    Library(String),
}

/// A file attached in a chat, and the name it has for a program.
#[derive(Debug)]
pub(super) struct File {
    name: String,
    source: Source,
}

/// Every file attached in `messages`, oldest first, each once and with a name of its own.
pub(super) fn listed(messages: &[Message]) -> Vec<File> {
    let mut files = Vec::new();
    let (mut seen, mut taken) = (HashSet::new(), HashSet::new());
    for (name, source) in messages.iter().flat_map(texts).flat_map(named) {
        if seen.insert((name.clone(), source.clone())) {
            let name = free(&for_program(&name), &mut taken);
            files.push(File { name, source });
        }
    }
    files
}

/// Whether `messages` have any, without reading them out.
pub(super) fn any(messages: &[Message]) -> bool {
    messages.iter().flat_map(texts).any(|text| {
        uploads::has_attachment(text)
            || mentions::documents(text).next().is_some()
            || KEPT.is_match(text)
    })
}

/// What the person wrote in `message`.
fn texts(message: &Message) -> Vec<&str> {
    let Message::User { content } = message else {
        return Vec::new();
    };
    let mut texts = Vec::new();
    for part in content.iter() {
        if let UserContent::Text(text) = part {
            texts.push(text.text.as_str());
        }
    }
    texts
}

fn named(text: &str) -> Vec<(String, Source)> {
    let mut found: Vec<_> = uploads::attachments(text)
        .into_iter()
        .filter(|(_, body)| !uploads::is_removed(body))
        .map(|(name, body)| (name, Source::Message(body)))
        .collect();
    // What a file says of another file is the file's own text.
    let own = uploads::without_attachments(text);
    found.extend(
        mentions::documents(&own).map(|(name, id)| (name.to_string(), Source::Library(id.into()))),
    );
    for note in NOTE.captures_iter(&own) {
        let kept = KEPT.captures_iter(note.get(2).map_or("", |list| list.as_str()));
        found.extend(kept.map(|file| (file[1].to_string(), Source::Library(file[2].to_string()))));
    }
    found
}

/// `name` as a file of one folder, with `.txt` after it when the app keeps only its text.
fn for_program(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let plain: String = last.chars().filter(|c| !c.is_control()).collect();
    let plain = match plain.trim().trim_start_matches('.') {
        "" => "file",
        name => name,
    };
    let kind = plain.rsplit_once('.').map(|(_, kind)| kind.to_lowercase());
    match kind.is_some_and(|kind| READ_INTO_TEXT.contains(&kind.as_str())) {
        true => format!("{plain}.txt"),
        false => plain.to_string(),
    }
}

/// `name`, or with a number when another file has it.
fn free(name: &str, taken: &mut HashSet<String>) -> String {
    let (stem, kind) = match name.rsplit_once('.') {
        Some((stem, kind)) if !stem.is_empty() => (stem, format!(".{kind}")),
        _ => (name, String::new()),
    };
    let numbered = (2..).map(|n| format!("{stem} ({n}){kind}"));
    let name = std::iter::once(name.to_string())
        .chain(numbered)
        // Two names that differ only in case are one file on some systems.
        .find(|name| taken.insert(name.to_lowercase()));
    name.unwrap_or_default()
}

/// Whether the programs of this turn run where the attached files are. In a task, and in a folder
/// where Cortex works by itself, a program runs in that folder instead.
pub(super) fn reach_programs(
    offered: &[ChatTool],
    request: &TurnRequest,
    scope: &SessionScope,
    config_dir: &Path,
) -> bool {
    offered.iter().any(|tool| tool.name == sandbox::RUN_CODE)
        && !tools::code_runs_in_folder(request.approval, scope, config_dir)
}

/// Says in the description of `run_code` where they are.
pub(super) fn describe(offered: &mut [ChatTool]) {
    if let Some(tool) = offered.iter_mut().find(|t| t.name == sandbox::RUN_CODE) {
        tool.description.push_str(&format!(
            " The files attached in this chat are in its `{ATTACHED}/` folder while a program \
             runs, a document as its text (`report.pdf.txt`): read them there instead of copying \
             from the chat."
        ));
    }
}

/// `text` without the note of the message box.
pub(super) fn without_note(text: &str) -> String {
    NOTE.replace_all(text, "").into_owned()
}

/// `text` with its note as the model gets it: without the ids, which are for the app, and, when
/// `files` reach the programs of this turn, with where they are.
pub(super) fn fill_note(text: &str, files: Option<&[File]>) -> String {
    NOTE.replace_all(text, |note: &Captures<'_>| {
        let kept: Vec<(&str, &str)> = KEPT
            .captures_iter(note.get(2).map_or("", |list| list.as_str()))
            .map(|file| file.extract::<2>().1)
            .map(|[name, id]| (name, id))
            .collect();
        let list = KEPT.replace_all(&note[2], "\"$1\"");
        let paths: Vec<String> = files
            .unwrap_or_default()
            .iter()
            .filter(|file| {
                kept.iter()
                    .any(|(_, id)| file.source == Source::Library((*id).to_string()))
            })
            .map(|file| format!("`{ATTACHED}/{}`", file.name))
            .collect();
        let finds = match paths.len() {
            0 => String::new(),
            many => format!(
                " A program in `run_code` finds {} in its folder as {}: count and add up there, \
                 not from what you read.",
                if many == 1 { "it" } else { "them" },
                paths.join(", ")
            ),
        };
        format!("{}{list}{}{finds})", &note[1], &note[3])
    })
    .into_owned()
}

/// The text of `files`, as far as this chat's model may read them, and whether any is a library's:
/// a library can mirror a folder that others write in.
pub(super) fn read(files: Vec<File>, config_dir: &Path, gate: &Gate) -> (Attachments, bool) {
    let mut out = Attachments::default();
    let (mut room, mut from_library) = (MOST_BYTES, false);
    let libraries = match files.iter().any(|f| matches!(f.source, Source::Library(_))) {
        true => libraries::list(config_dir),
        false => Vec::new(),
    };
    for File { name, source } in files {
        let library = matches!(source, Source::Library(_));
        let text = match source {
            Source::Message(text) => Some(text),
            Source::Library(id) => libraries
                .iter()
                .find(|library| library.documents.iter().any(|doc| doc.id == id))
                .and_then(|library| gate.pass(&library.name, library.classification, library))
                .and_then(|library| {
                    gate.gave(crate::chat::artifact_gate::Given::Library(
                        library.id.clone(),
                    ));
                    libraries::document_text(config_dir, &library.id, &id, usize::MAX).ok()
                }),
        };
        match text.filter(|text| text.len() <= room) {
            Some(text) => {
                room -= text.len();
                from_library |= library;
                out.files.push((name, text));
            }
            None => out.left_out.push(name),
        }
    }
    (out, from_library)
}

#[cfg(test)]
mod tests;
