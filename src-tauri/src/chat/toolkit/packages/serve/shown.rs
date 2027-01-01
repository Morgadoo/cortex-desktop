//! A registry's answer as a tool is shown it: without the versions that are not let in.

use cortex_packages::answer::Announced;
use cortex_packages::files::FileKey;
use cortex_packages::request::AskedFile;
use cortex_packages::rules::{outside, Bytes};

use super::visit::{MOST_NAMED, MOST_SAID};
use super::{Known, No, Source, Store};

impl Store {
    /// The answer as a tool is shown it, and what to say of what is not in it.
    pub(super) fn shown(&self, known: &Known) -> Result<(Vec<u8>, Vec<String>), No> {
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
        let (mut here, mut not_here) = (false, false);
        let shown = answer.without(|file| {
            let version = &file.version;
            let why = self.refusal(ecosystem, name, version, Bytes::NotSeen);
            if let Some(why) = &why {
                // A version of Python has several files.
                if named.len() < MOST_SAID && !named.contains(version) {
                    left_out.push(why.sentence(name, version).to_string());
                    named.push(version.clone());
                }
            }
            let is_here = why.is_none() && is_here(file, false);
            here |= is_here;
            not_here |= why.is_none() && !is_here;
            is_here
        });
        if let (Source::Stored(why), true) = (known.from, not_here) {
            if !here {
                return Err(No::CannotAsk(why));
            }
            left_out.push(format!(
                "Only the stored versions of {} could be used.",
                outside(name)
            ));
        }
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
        Ok((shown, left_out))
    }
}
