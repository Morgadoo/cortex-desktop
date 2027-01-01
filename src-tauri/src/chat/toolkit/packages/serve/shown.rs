//! A registry's answer as a tool is shown it: without the versions that are not let in.

use std::collections::HashSet;

use cortex_packages::answer::Announced;
use cortex_packages::files::FileKey;
use cortex_packages::lockfile::Committed;
use cortex_packages::request::AskedFile;
use cortex_packages::rules::{outside, Bytes, Decision};
use cortex_packages::Version;

use super::super::question::{Question, Why};
use super::visit::{MOST_NAMED, MOST_SAID};
use super::{Known, No, Source, Store};

/// The answer as a tool is shown it, what to say of what is not in it, and the newest version that
/// only a person can allow.
type Shown = (Vec<u8>, Vec<String>, Option<Question>);

impl Store {
    /// What a tool of `project`, which already had `had`, is shown.
    pub(super) fn shown(&self, known: &Known, had: &Committed, project: &str) -> Result<Shown, No> {
        let (ecosystem, name) = (known.ecosystem, known.name.as_str());
        let mut answer = self.read(known)?;
        let is_here = |file: &Announced, only_metadata| {
            !matches!(known.from, Source::Stored(_))
                || self.files.has(&FileKey::of(&AskedFile {
                    ecosystem,
                    name: name.to_owned(),
                    version: file.version.clone(),
                    file: file.file.clone(),
                    only_metadata,
                }))
        };
        answer.only_metadata_of(|file| is_here(file, true));
        let (mut left_out, mut named) = (Vec::new(), Vec::new());
        let (mut in_it, mut asks, mut not_here) = (HashSet::new(), Vec::new(), false);
        let mut files = Vec::new();
        let first = answer.first_published();
        let shown = answer.without(|file| {
            let version = &file.version;
            let decision = self.decided((ecosystem, name), (file, first), had, Bytes::NotSeen);
            if let Decision::Refused(why) = &decision {
                // A version of Python has several files.
                if named.len() < MOST_SAID && !named.contains(version) {
                    left_out.push(why.sentence(name, version).to_string());
                    named.push(version.clone());
                }
            }
            let why = Why::of(&decision, file.published);
            asks.extend(why.map(|why| (version.clone(), why)));
            let enters = matches!(decision, Decision::Allowed { .. });
            let is_shown = enters && is_here(file, false);
            not_here |= enters && !is_shown;
            if is_shown {
                in_it.insert(version.clone());
            }
            files.push(is_shown);
            is_shown
        });
        if let (Source::Stored(why), true) = (known.from, not_here) {
            if in_it.is_empty() {
                return Err(No::CannotAsk(why));
            }
            left_out.push(format!(
                "Only the stored versions of {} could be used.",
                outside(name)
            ));
        }
        asks.retain(|(version, _)| !in_it.contains(version));
        let newest = Version::newest(ecosystem, asks.iter().map(|(v, _)| v.as_str()));
        let newest = newest.and_then(|newest| asks.iter().find(|(version, _)| version == newest));
        let newest = newest.map(|(version, why)| Question {
            project: project.to_owned(),
            ecosystem,
            name: name.to_owned(),
            version: Some(version.clone()),
            why: why.clone(),
        });
        if in_it.is_empty() {
            if let Some(question) = newest {
                return Err(No::Ask(question));
            }
        }
        let needed = answer.needed(&files);
        self.names_of(project, |names| names.bring(ecosystem, &needed));
        // These are the registry's words and no version that is understood: only what can be one.
        let plain = |v: &&String| {
            v.len() <= 40
                && v.chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-_+!".contains(c))
        };
        let old = answer.only_old_files().iter().filter(plain);
        let old: Vec<&str> = old.take(MOST_NAMED).map(String::as_str).collect();
        if !old.is_empty() {
            left_out.push(format!(
                "Cortex does not serve some old versions of {}, whose files are all of a kind that \
                 is no longer used, such as `.egg`: {}. Use a newer version.",
                outside(name),
                outside(&old.join(", "))
            ));
        }
        Ok((shown, left_out, newest))
    }
}
