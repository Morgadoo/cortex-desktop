//! Resolve against current paths so adding a duplicate also updates old backlinks.
use super::{markdown, Link, Vault};

#[derive(Debug, PartialEq, Eq)]
pub enum Resolution<'a> {
    Found(&'a str),
    Ambiguous(Vec<&'a str>),
    Missing,
}

fn unique(mut hits: Vec<&str>) -> Resolution<'_> {
    match hits.len() {
        0 => Resolution::Missing,
        1 => Resolution::Found(hits.remove(0)),
        _ => Resolution::Ambiguous(hits),
    }
}

fn relative(from: &str, target: &str) -> Option<String> {
    let mut parts: Vec<_> = from.split('/').collect();
    parts.pop();
    for piece in target.split('/') {
        match piece {
            ".." => {
                parts.pop()?;
            }
            "." | "" => {}
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

impl Vault {
    fn matches_path(&self, path: &str, suffix: bool) -> Resolution<'_> {
        if let Some((key, _)) = self.entries.get_key_value(path) {
            return Resolution::Found(key);
        }
        let lower = path.to_lowercase();
        let tail = format!("/{lower}");
        let mut matches = Vec::new();
        for key in self.entries.keys() {
            let folded = key.to_lowercase();
            if folded == lower {
                matches.push(key.as_str());
            }
        }
        if suffix && matches.is_empty() {
            matches.extend(
                self.entries
                    .keys()
                    .filter(|k| k.to_lowercase().ends_with(&tail))
                    .map(String::as_str),
            );
        }
        unique(matches)
    }

    pub fn resolve(&self, from: &str, link: &Link) -> Resolution<'_> {
        let target = &link.target;
        if target.is_empty() {
            return self.matches_path(from, false);
        }
        let explicit = target.starts_with("./") || target.starts_with("../");
        let root = target.starts_with('/');
        let mut names = vec![];
        if !markdown(target) {
            names.push(format!("{target}.md"));
        }
        if target.rsplit('/').next().is_some_and(|s| s.contains('.')) {
            names.push(target.clone());
        }
        if !root && (explicit || !link.wiki) {
            for name in &names {
                let Some(path) = relative(from, name) else {
                    return Resolution::Missing;
                };
                let hit = self.matches_path(&path, false);
                if hit != Resolution::Missing {
                    return hit;
                }
            }
            if explicit {
                return Resolution::Missing;
            }
        }
        for name in names {
            let hit = self.matches_path(name.trim_start_matches('/'), !root);
            if hit != Resolution::Missing {
                return hit;
            }
        }
        if root {
            return Resolution::Missing;
        }
        let folded = target.to_lowercase();
        unique(
            self.entries
                .iter()
                .filter_map(|(name, e)| {
                    e.note
                        .as_ref()?
                        .aliases
                        .iter()
                        .any(|a| a.to_lowercase() == folded)
                        .then_some(name.as_str())
                })
                .collect(),
        )
    }

    pub fn shortest(&self, path: &str) -> Option<&str> {
        let (key, _) = self.entries.get_key_value(path)?;
        let mut candidate = key.as_str();
        for (i, _) in key.rmatch_indices('/') {
            if self.matches_path(&key[i + 1..], true) == Resolution::Found(key) {
                candidate = &key[i + 1..];
                break;
            }
        }
        Some(if markdown(candidate) {
            &candidate[..candidate.len() - 3]
        } else {
            candidate
        })
    }

    pub fn links(&self) -> impl Iterator<Item = (&str, &Link, Resolution<'_>)> {
        self.entries
            .iter()
            .filter_map(|(k, e)| Some((k.as_str(), &e.note.as_ref()?.links)))
            .flat_map(move |(k, links)| links.iter().map(move |l| (k, l, self.resolve(k, l))))
    }
    pub fn backlinks<'a>(&'a self, path: &'a str) -> impl Iterator<Item = (&'a str, &'a Link)> {
        self.links()
            .filter_map(move |(k, l, r)| (r == Resolution::Found(path)).then_some((k, l)))
    }
    pub fn unresolved(&self) -> impl Iterator<Item = (&str, &Link, Resolution<'_>)> {
        self.links()
            .filter(|(_, _, r)| !matches!(r, Resolution::Found(_)))
    }
}
