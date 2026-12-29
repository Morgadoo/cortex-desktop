//! Where the paths of an isolated command start once it has gone into a folder: in a trial,
//! `cd src-tauri && cargo test > ../test.log` asked as if it wrote outside the task.
//!
//! Only for an isolated command, which cannot write outside its folder whatever it says: should
//! the `cd` fail and the rest still run, the sandbox stops what a path would then reach.

/// The place in `words` of the folder that `text` goes into and stays in, and that folder. `None`
/// unless that is plain: one `cd`, to a relative folder that is spelled out, and no subshell.
pub(super) fn to_a_folder<'a>(text: &str, words: &'a [String]) -> Option<(usize, &'a str)> {
    let subshell = text.contains(['(', '{', '`']);
    let more = words.iter().any(|w| w == "pushd" || w == "popd");
    let mut moves = words.iter().enumerate().filter(|(_, w)| *w == "cd");
    let (at, _) = moves.next()?;
    if subshell || more || moves.next().is_some() {
        return None;
    }
    let starts = text
        .split([';', '|', '&', '\n'])
        .any(|command| command.split_whitespace().next() == Some("cd"));
    let folder = words.get(at + 1)?;
    let plain = !folder.is_empty()
        && !folder.starts_with(['/', '~', '-', '\\'])
        && !folder.contains(['$', '%', '*', '?', '[', ':'])
        && !folder.split(['/', '\\']).any(|part| part == "..");
    (starts && plain).then_some((at + 1, folder.as_str()))
}
