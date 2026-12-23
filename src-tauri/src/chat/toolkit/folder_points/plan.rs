//! What going back to before a request would do, path by path, and what speaks against it.
//!
//! Going back undoes that request and the chat's later ones. A path goes back to what the first
//! of them found there. It is only sure when all that happened to it since is theirs: each found
//! it as the one before left it, and it is now as the last one left it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use super::place::Place;
use super::record::{After, Change, Made, Record};
use super::request::NotSaved;
use super::state::{alike, look, State};
use super::store::Store;
use crate::support::folder::Folder;

/// Why a path is not put back unless the person picks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Doubt {
    /// No request explains what it is now: the person changed it, or another program.
    Changed,
    /// A chat changed it too.
    OtherChat(String),
    /// The app closed before it was written down what a request left.
    NotKnown,
}

/// What to do at one path.
#[derive(Debug, Clone)]
pub(super) struct Line {
    pub place: Place,
    pub target: Option<State>,
    pub now: Option<State>,
    /// Where the file that belongs here is now.
    pub from: Option<Place>,
    /// Where the file that is here belongs.
    pub goes_to: Option<Place>,
    pub doubt: Option<Doubt>,
    /// Its contents were not kept, and the file is nowhere.
    pub lost: bool,
}

#[derive(Debug, Default)]
pub(super) struct Plan {
    pub lines: Vec<Line>,
    /// A command ran without a picture before it: what it changed is not among the lines.
    pub unseen: bool,
    pub left_out: BTreeSet<Place>,
    pub not_files: BTreeSet<Place>,
}

/// What the chat's records did at one path, the oldest first.
type Chain<'a> = Vec<(&'a Record, &'a Change)>;

/// What going back to before the record `before` of `chat` would do.
pub(super) fn plan(
    store: &Store,
    open: &Folder,
    chat: &str,
    before: u32,
) -> Result<Plan, NotSaved> {
    let records = store.records()?;
    let mine = |record: &&Record| record.head.chat == chat && record.n >= before;
    let mut plan = Plan::default();
    let mut chains = BTreeMap::<&Place, Chain<'_>>::new();
    for record in records.iter().filter(mine) {
        plan.unseen |= record.covers.unseen;
        plan.left_out.extend(record.covers.left_out.iter().cloned());
        plan.not_files
            .extend(record.covers.not_files.iter().cloned());
        for (place, change) in &record.changes {
            chains.entry(place).or_default().push((record, change));
        }
    }
    for (place, chain) in chains {
        let (Some((first, found)), Some((last, left))) = (chain.first(), chain.last()) else {
            continue;
        };
        let now = now(store, open, place, [&found.found, &left.found], &left.left)?;
        if alike(found.found.as_ref(), now.as_ref()) {
            continue;
        }
        let others = records.iter().filter(|r| r.head.chat != chat);
        let doubt = others
            .filter(|other| other.ended.is_none_or(|ended| ended >= first.head.at))
            .find(|other| {
                let change = other.changes.get(place);
                change.is_some_and(|change| matches!(change.left, After::Is(_)))
            })
            .map(|other| Doubt::OtherChat(other.head.chat.clone()))
            .or_else(|| doubt(&chain, last, now.as_ref()));
        plan.lines.push(Line {
            place: place.clone(),
            target: found.found.clone(),
            now,
            from: None,
            goes_to: None,
            doubt,
            lost: false,
        });
    }
    find_moved(&mut plan.lines);
    for line in &mut plan.lines {
        let kept = !matches!(&line.target, Some(State::File { contents: None, .. }));
        let only_mode = match (&line.target, &line.now) {
            (Some(target), Some(now)) => target.marks().is_same_file(now.marks()),
            _ => false,
        };
        line.lost = !kept && line.from.is_none() && !only_mode;
    }
    Ok(plan)
}

/// Whether something in the chain, or since it, is not of these requests.
fn doubt(chain: &Chain<'_>, last: &Record, now: Option<&State>) -> Option<Doubt> {
    // Going back that was cut short did part of it, and says for each path what it was to leave.
    let fits = |record: &Record, change: &Change, next: Option<&State>| {
        let cut_short = record.ended.is_none() && matches!(record.head.made, Made::Back { .. });
        match &change.left {
            After::Is(left) if alike(left.as_ref(), next) => None,
            _ if cut_short && alike(change.found.as_ref(), next) => None,
            After::Is(_) => Some(Doubt::Changed),
            After::Unknown => Some(Doubt::NotKnown),
        }
    };
    let steps = chain.iter().zip(chain.iter().skip(1));
    let between = steps
        .filter_map(|((record, change), (_, next))| fits(record, change, next.found.as_ref()))
        .next();
    between.or_else(|| {
        let (_, change) = chain.last()?;
        fits(last, change, now)
    })
}

/// What is at `place` now. A file is read only where its marks do not already say that it is one
/// of the states it is compared with.
fn now(
    store: &Store,
    open: &Folder,
    place: &Place,
    found: [&Option<State>; 2],
    left: &After,
) -> Result<Option<State>, NotSaved> {
    let unreadable = |_| NotSaved::Unreadable(place.0.clone());
    let Some(now) = look(open, &place.0).map_err(unreadable)? else {
        return Ok(None);
    };
    let State::File { marks, .. } = &now else {
        return Ok(Some(now));
    };
    let left = match left {
        After::Is(left) => left.as_ref(),
        After::Unknown => None,
    };
    let kept: Vec<_> = found
        .into_iter()
        .flatten()
        .chain(left)
        .filter_map(|state| match state {
            State::File {
                marks,
                contents: Some(contents),
            } => Some((marks, contents)),
            _ => None,
        })
        .collect();
    let contents = match kept.iter().find(|(kept, _)| *kept == marks) {
        Some((_, contents)) => Some((*contents).clone()),
        None if kept.iter().any(|(kept, _)| kept.size == marks.size) => {
            Some(read(store, open, &place.0).map_err(|_| unreadable(()))?)
        }
        None => None,
    };
    Ok(Some(State::File {
        marks: marks.clone(),
        contents,
    }))
}

fn read(
    store: &Store,
    open: &Folder,
    path: &Path,
) -> Result<super::objects::Contents, super::objects::NotKept> {
    use super::objects::NotKept;
    let file = open.hold(path).and_then(|held| held.read());
    store.objects.read(file.map_err(NotKept::Unreadable)?)
}

/// Finds the files that only have another name now, so that they are given their old one back.
fn find_moved(lines: &mut [Line]) {
    let mut places = HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some(State::File { marks, .. }) = &line.now {
            places.insert((marks.number, marks.size, marks.modified), i);
        }
    }
    for i in 0..lines.len() {
        let Some(line) = lines.get(i) else { continue };
        let Some(State::File { marks, .. }) = &line.target else {
            continue;
        };
        let here = |now: &State| now.marks().is_same_file(marks);
        if line.now.as_ref().is_some_and(here) {
            continue;
        }
        let Some(&at) = places.get(&(marks.number, marks.size, marks.modified)) else {
            continue;
        };
        let place = line.place.clone();
        let Some(source) = lines.get_mut(at) else {
            continue;
        };
        source.goes_to = Some(place);
        let (from, doubt) = (source.place.clone(), source.doubt.clone());
        if let Some(line) = lines.get_mut(i) {
            line.from = Some(from);
            // One end that is not sure makes the move one that is not.
            line.doubt = line.doubt.take().or(doubt);
        }
    }
}
