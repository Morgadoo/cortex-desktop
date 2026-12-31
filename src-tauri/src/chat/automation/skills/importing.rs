//! Skills that come from a file or a link. One whose name is taken waits for the person's yes, and
//! then the skill that had the name stays under another one, turned off.

use std::sync::{Mutex, PoisonError};

use super::*;

/// What an import did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) enum SkillImport {
    Imported {
        name: String,
    },
    /// The name is taken: nothing was written, and [`Waiting::replace`] goes on after a yes.
    Exists {
        name: String,
        /// The name the person's own skill gets; `None` when only a built-in one has the name.
        kept_as: Option<String>,
    },
}

/// A skill as it was read, checked and not written yet.
pub(crate) struct Found {
    name: String,
    description: String,
    body: String,
    from: SkillSource,
    files: Vec<(String, Vec<u8>)>,
}

/// The skill whose name is taken, for as long as the person is asked about it. What they say yes
/// to is what was read, not what the file or the link holds by then.
#[derive(Default)]
pub(crate) struct Waiting(Mutex<Option<Found>>);

impl Waiting {
    /// Adds a skill, or keeps it waiting when another one has its name.
    pub(crate) fn add(&self, config_dir: &Path, found: Found) -> Result<SkillImport, ChatError> {
        let name = found.name.clone();
        let own = folder_of(config_dir, &name).is_some();
        if !own && find(config_dir, &name).is_none() {
            write(config_dir, found)?;
            return Ok(SkillImport::Imported { name });
        }
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(found);
        Ok(SkillImport::Exists {
            kept_as: own.then(|| free_name(config_dir, &name)),
            name,
        })
    }

    /// Puts the waiting skill in the place of the one with its name, once the person said yes.
    pub(crate) fn replace(&self, config_dir: &Path, name: &str) -> Result<String, ChatError> {
        let found = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take_if(|found| found.name == name)
            .ok_or_else(|| ChatError::Invalid("Import the skill again.".into()))?;
        set_aside(config_dir, name)?;
        write(config_dir, found)?;
        // The one that had the name may have been off.
        set_enabled(config_dir, name, true)?;
        Ok(name.to_string())
    }
}

fn write(config_dir: &Path, found: Found) -> Result<(), ChatError> {
    let Found {
        name,
        description,
        body,
        from,
        files,
    } = found;
    save_from(config_dir, &name, &description, &body, &from)?;
    for (rel, bytes) in files {
        add_file(config_dir, &name, &rel, &bytes)?;
    }
    Ok(())
}

/// The folder of the person's own skill `name`: the one of that name, when it holds anything, or
/// one they named otherwise themselves.
fn folder_of(config_dir: &Path, name: &str) -> Option<PathBuf> {
    let holds_files = |dir: &PathBuf| {
        let mut entries = walkdir::WalkDir::new(dir).into_iter().flatten();
        entries.any(|entry| !entry.file_type().is_dir())
    };
    let named_so = |dir: &PathBuf| {
        let text = crate::chat::at_rest::read_to_string(dir.join("SKILL.md"));
        text.is_ok_and(|text| parse(&text).is_some_and(|(found, ..)| found == name))
    };
    let dir = skills_dir(config_dir);
    Some(dir.join(name)).filter(holds_files).or_else(|| {
        let entries = std::fs::read_dir(dir).ok()?.flatten();
        entries.map(|entry| entry.path()).find(named_so)
    })
}

/// A name nothing has, for the skill that had `name`: `<name>-old`, `<name>-old-2`…
fn free_name(config_dir: &Path, name: &str) -> String {
    let mut n = 1;
    loop {
        let end = match n {
            1 => "-old".to_string(),
            _ => format!("-old-{n}"),
        };
        let start = &name[..name.len().min(MAX_NAME - end.len())];
        let free = format!("{start}{end}");
        if find(config_dir, &free).is_none() && !skills_dir(config_dir).join(&free).exists() {
            return free;
        }
        n += 1;
    }
}

/// Gives the person's skill `name` a free name, with its files, earlier versions, origin and
/// classification, and turns it off. Whatever fails, it stays as it was.
fn set_aside(config_dir: &Path, name: &str) -> Result<(), ChatError> {
    let Some(dir) = folder_of(config_dir, name) else {
        return Ok(());
    };
    let text = match crate::chat::at_rest::read_to_string(dir.join("SKILL.md")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        other => Some(other.map_err(ChatError::internal)?),
    };
    let kept_as = free_name(config_dir, name);
    let aside = skills_dir(config_dir).join(&kept_as);
    // Off before it has the name, so it is never offered beside the new one.
    set_enabled(config_dir, &kept_as, false)?;
    std::fs::rename(&dir, &aside).map_err(ChatError::internal)?;
    let Some(text) = text else { return Ok(()) };
    let next = renamed(&text, &kept_as);
    let file = aside.join("SKILL.md");
    let done = crate::chat::at_rest::write(&file, &next)
        .map_err(ChatError::internal)
        .and_then(|()| crate::chat::skill_manifest::rename(config_dir, name, &kept_as, &next));
    if done.is_err() {
        let _ = crate::chat::at_rest::write(&file, &text);
        let _ = std::fs::rename(&aside, &dir);
    }
    done
}

/// A `SKILL.md` with another name in its front matter, and the rest as it was.
fn renamed(text: &str, name: &str) -> String {
    let line = format!("name: {name}");
    let mut lines: Vec<&str> = text.lines().collect();
    let key = |l: &str| l.split_once(':').map(|(key, _)| key.trim_end().to_string());
    if let Some(at) = lines.iter().position(|l| key(l).as_deref() == Some("name")) {
        lines[at] = &line;
    }
    lines.join("\n") + "\n"
}

/// The skill in the text of a `SKILL.md`, once all that saving it needs is there.
fn read(text: &str, from: SkillSource) -> Result<Found, ChatError> {
    let (name, description, body) = parse(text).ok_or_else(|| {
        ChatError::Invalid(
            "That file has no `---` front matter with a name and description.".into(),
        )
    })?;
    check(&name, &description)?;
    Ok(Found {
        name,
        description,
        body,
        from,
        files: Vec::new(),
    })
}

/// Reads a `SKILL.md`, or a folder holding one with its supporting files.
pub(crate) fn from_path(source: &Path) -> Result<Found, ChatError> {
    let file = if source.is_dir() {
        source.join("SKILL.md")
    } else {
        source.to_path_buf()
    };
    let text = crate::chat::at_rest::read_to_string(&file)
        .map_err(|e| ChatError::Invalid(format!("could not read {file:?}: {e}")))?;
    let from = source.file_name().unwrap_or_default().to_string_lossy();
    let mut found = read(&text, SkillSource::File(from.into_owned()))?;
    if source.is_dir() {
        for rel in supporting_files(source) {
            if let Ok(bytes) = std::fs::read(source.join(&rel)) {
                check_file(&rel, &bytes)?;
                found.files.push((rel, bytes));
            }
        }
    }
    Ok(found)
}

/// Where to fetch a skill's `SKILL.md` from a link to it: a GitHub folder or file (tree, blob or
/// raw), a repository with the skill at its root, or any `https` link to a Markdown file.
fn skill_sources(link: &str) -> Result<Vec<String>, ChatError> {
    let link = link.trim().trim_end_matches('/');
    let url = url::Url::parse(link)
        .map_err(|_| "That is not a link.".to_string())
        .map_err(ChatError::Invalid)?;
    if url.scheme() != "https" {
        return Err(ChatError::Invalid("Use an https link.".into()));
    }
    let parts: Vec<&str> = url
        .path()
        .trim_matches('/')
        .split('/')
        .filter(|p| !p.is_empty())
        .collect();
    let skill_md = |base: String| {
        if base.to_lowercase().ends_with(".md") {
            base
        } else {
            format!("{base}/SKILL.md")
        }
    };
    match url.host_str() {
        Some("github.com") => match parts.as_slice() {
            [owner, repo] => Ok(["HEAD", "main", "master"]
                .iter()
                .map(|r| format!("https://raw.githubusercontent.com/{owner}/{repo}/{r}/SKILL.md"))
                .collect()),
            [owner, repo, "tree" | "blob", reference, rest @ ..] => Ok(vec![skill_md(format!(
                "https://raw.githubusercontent.com/{owner}/{repo}/{reference}/{}",
                rest.join("/")
            ))]),
            _ => Err(ChatError::Invalid(
                "Link to the skill's folder or its SKILL.md on GitHub.".into(),
            )),
        },
        Some("raw.githubusercontent.com") => Ok(vec![skill_md(link.to_string())]),
        Some(_) if link.to_lowercase().ends_with(".md") => Ok(vec![link.to_string()]),
        _ => Err(ChatError::Invalid(
            "Link to a SKILL.md file, or to a skill's folder on GitHub.".into(),
        )),
    }
}

/// Downloads a skill from a link. Only the instructions come along: scripts and other files in
/// the skill's folder are not downloaded.
pub(in crate::chat) async fn from_link(config_dir: &Path, link: &str) -> Result<Found, ChatError> {
    crate::chat::egress::check_in(
        config_dir,
        crate::chat::egress::Purpose::SkillDownload,
        link,
    )?;
    let client = crate::support::http::client(std::time::Duration::from_secs(20))
        .map_err(ChatError::Invalid)?;
    let mut last = String::from("No SKILL.md was found there.");
    for source in skill_sources(link)? {
        let response = match client.get(&source).send().await {
            Ok(r) => r,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        if !response.status().is_success() {
            last = format!("{source} answered {}.", response.status());
            continue;
        }
        let bytes = response.bytes().await.map_err(ChatError::internal)?;
        if bytes.len() > 512 * 1024 {
            return Err(ChatError::Invalid(
                "That file is too large for a skill.".into(),
            ));
        }
        let text = String::from_utf8_lossy(&bytes);
        return read(&text, SkillSource::Link(link.to_string()));
    }
    Err(ChatError::Invalid(last))
}

/// Imports a skill whose name is free.
#[cfg(test)]
pub(super) fn import(config_dir: &Path, source: &Path) -> Result<String, ChatError> {
    match Waiting::default().add(config_dir, from_path(source)?)? {
        SkillImport::Imported { name } => Ok(name),
        SkillImport::Exists { name, .. } => panic!("{name} is taken"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::skill_manifest::{origin, SkillMaker};

    const NAME: &str = "weekly-report";

    /// A folder with a skill called `name` and its files.
    fn skill_folder(name: &str, body: &str, files: &[&str]) -> tempfile::TempDir {
        let source = tempfile::tempdir().unwrap();
        std::fs::write(
            source.path().join("SKILL.md"),
            render(name, "Use it.", body),
        )
        .unwrap();
        for file in files {
            std::fs::write(source.path().join(file), "theirs").unwrap();
        }
        source
    }

    fn taken(kept_as: Option<&str>, name: &str) -> SkillImport {
        SkillImport::Exists {
            name: name.into(),
            kept_as: kept_as.map(String::from),
        }
    }

    #[test]
    fn an_import_takes_a_name_only_after_a_yes_and_the_other_skill_stays_whole() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        save(d, NAME, "Use for mine.", "First.").unwrap();
        save(d, NAME, "Use for mine.", "Mine.").unwrap();
        add_file(d, NAME, "template.md", b"mine").unwrap();
        add_file(d, NAME, "only-mine.md", b"mine").unwrap();
        let mine = origin(d, NAME).unwrap().artifact_id;
        let private = cortex_artifacts::Classification::Confidential;
        crate::chat::gallery::set_classification(d, &mine, private).unwrap();
        let before = find(d, NAME).unwrap();

        let source = skill_folder(NAME, "Theirs.", &["template.md"]);
        let waiting = Waiting::default();
        let said = waiting.add(d, from_path(source.path()).unwrap()).unwrap();
        assert_eq!(said, taken(Some("weekly-report-old"), NAME));
        assert_eq!(find(d, NAME).unwrap(), before, "nothing before the yes");
        assert_eq!(read_file(d, NAME, "template.md").unwrap(), "mine");
        assert!(waiting.replace(d, "another").is_err());

        // What the person said yes to is what was read then.
        std::fs::write(source.path().join("template.md"), "changed since").unwrap();
        assert_eq!(waiting.replace(d, NAME).unwrap(), NAME);
        let new = find(d, NAME).unwrap();
        assert_eq!((new.body.as_str(), new.enabled), ("Theirs.", true));
        assert_eq!(new.files, ["template.md"], "none of the old one's");
        assert_eq!(read_file(d, NAME, "template.md").unwrap(), "theirs");
        assert!(history(d, NAME).unwrap().is_empty());
        assert_eq!(origin(d, NAME).unwrap().by, SkillMaker::Imported);

        let old = find(d, "weekly-report-old").unwrap();
        assert_eq!((old.body.as_str(), old.enabled), ("Mine.", false));
        assert_eq!(old.description, "Use for mine.");
        assert_eq!(old.files, ["only-mine.md", "template.md"]);
        assert_eq!(read_file(d, &old.name, "template.md").unwrap(), "mine");
        assert_eq!(history(d, &old.name).unwrap()[0].body, "First.");
        let kept = origin(d, &old.name).unwrap();
        assert_eq!((kept.artifact_id, kept.by), (mine, SkillMaker::You));
        assert_eq!(kept.classification, private);

        assert!(
            waiting.replace(d, NAME).is_err(),
            "one yes is for one import"
        );
        let said = waiting.add(d, from_path(source.path()).unwrap()).unwrap();
        assert_eq!(said, taken(Some("weekly-report-old-2"), NAME));
    }

    #[test]
    fn a_built_in_name_asks_too_and_a_free_one_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let waiting = Waiting::default();
        let source = skill_folder("write-email", "Theirs.", &[]);
        let said = waiting.add(d, from_path(source.path()).unwrap()).unwrap();
        assert_eq!(said, taken(None, "write-email"));
        assert_eq!(find(d, "write-email").unwrap().origin, "builtin");
        waiting.replace(d, "write-email").unwrap();
        assert_eq!(find(d, "write-email").unwrap().body, "Theirs.");
        assert_eq!(
            import(d, skill_folder("new", "B", &[]).path()).unwrap(),
            "new"
        );
    }

    /// A skill the person put in a folder of another name, with more in its front matter.
    #[test]
    fn a_skill_put_there_by_hand_is_kept_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let by_hand = skills_dir(d).join("My folder");
        std::fs::create_dir_all(&by_hand).unwrap();
        let text = "---\nname: weekly-report\nlicense: MIT\ndescription: Mine.\n---\nname: kept\n";
        std::fs::write(by_hand.join("SKILL.md"), text).unwrap();
        let waiting = Waiting::default();
        let source = skill_folder(NAME, "Theirs.", &[]);
        waiting.add(d, from_path(source.path()).unwrap()).unwrap();
        waiting.replace(d, NAME).unwrap();
        assert_eq!(find(d, NAME).unwrap().body, "Theirs.");
        let old = skills_dir(d).join("weekly-report-old/SKILL.md");
        let kept = text.replacen("weekly-report", "weekly-report-old", 1);
        assert_eq!(std::fs::read_to_string(old).unwrap(), kept);
    }

    #[test]
    fn what_cannot_be_saved_is_refused_before_anything_moves() {
        let source = skill_folder("Not A Name", "B", &[]);
        assert!(from_path(source.path()).is_err());
        let source = skill_folder(NAME, "B", &[]);
        std::fs::write(source.path().join("big.md"), vec![0; MAX_FILE_BYTES + 1]).unwrap();
        assert!(from_path(source.path()).is_err());
    }

    #[test]
    fn links_point_at_the_skill_file() {
        assert_eq!(
            skill_sources("https://github.com/anthropics/skills/tree/main/document-skills/pdf").unwrap(),
            ["https://raw.githubusercontent.com/anthropics/skills/main/document-skills/pdf/SKILL.md"]
        );
        assert_eq!(
            skill_sources("https://github.com/acme/tools/blob/v2/skills/report/SKILL.md").unwrap(),
            ["https://raw.githubusercontent.com/acme/tools/v2/skills/report/SKILL.md"]
        );
        assert_eq!(
            skill_sources("https://github.com/acme/my-skill/")
                .unwrap()
                .len(),
            3,
            "a repository is tried at HEAD, main and master"
        );
        assert_eq!(
            skill_sources("https://example.com/skills/x.md").unwrap(),
            ["https://example.com/skills/x.md"]
        );
        assert!(skill_sources("http://github.com/a/b").is_err());
        assert!(skill_sources("https://example.com/page").is_err());
        assert!(skill_sources("not a link").is_err());
    }
}
