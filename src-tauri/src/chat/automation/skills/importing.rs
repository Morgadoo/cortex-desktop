//! Skills that come from a file or a link. One whose name is taken waits for the person's yes, and
//! then the skill that had the name stays under another one, turned off.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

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
    /// The name is taken: nothing was written, and [`Waiting::answer`] goes on after a yes.
    Exists {
        id: String,
        name: String,
        /// The name the person's own skill gets; `None` when only a built-in one has the name.
        kept_as: Option<String>,
        /// The file or the address the new one was read from, with hidden characters made visible.
        from: String,
    },
}

/// A skill as it was read, checked and not written yet.
pub(crate) struct Found {
    name: String,
    description: String,
    body: String,
    from: SkillSource,
    /// The whole path or address, for the question only: what is saved has a file's name.
    place: String,
    files: Vec<(String, Vec<u8>)>,
}

/// How long a question waits: the window that asked may be gone, and then nobody answers it.
const WAITS: Duration = Duration::from_secs(60 * 60);

/// The skills whose name is taken, by the id of the question about each, with the name it gives the
/// person's own skill. A yes is to what was read and said then.
#[derive(Default)]
pub(crate) struct Waiting(Mutex<HashMap<String, (Option<String>, Found)>>);

impl Waiting {
    /// Adds a skill, or keeps it waiting when another one has its name.
    pub(crate) fn add(
        self: &Arc<Self>,
        config_dir: &Path,
        found: Found,
    ) -> Result<SkillImport, ChatError> {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let name = found.name.clone();
        let kept_as = name_aside(config_dir, &name);
        if kept_as.is_none() && find(config_dir, &name).is_none() {
            write(config_dir, found)?;
            return Ok(SkillImport::Imported { name });
        }
        let id = uuid::Uuid::new_v4().to_string();
        tauri::async_runtime::spawn(self.clone().forget_in_time(id.clone()));
        let from = cortex_tools::hidden_text::reveal(&found.place.as_str().into());
        let from = from.as_str().unwrap_or_default().to_string();
        asked.insert(id.clone(), (kept_as.clone(), found));
        Ok(SkillImport::Exists {
            id,
            name,
            kept_as,
            from,
        })
    }

    async fn forget_in_time(self: Arc<Self>, id: String) {
        tokio::time::sleep(WAITS).await;
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        asked.remove(&id);
    }

    /// The answer to question `id`, which is over with it. After a yes its skill takes the name,
    /// which is returned, unless what the question said is no longer so.
    pub(crate) fn answer(
        &self,
        config_dir: &Path,
        id: &str,
        yes: bool,
    ) -> Result<Option<String>, ChatError> {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let said = asked.remove(id);
        if !yes {
            return Ok(None);
        }
        let (kept_as, found) = said
            .filter(|(kept_as, found)| *kept_as == name_aside(config_dir, &found.name))
            .ok_or_else(|| {
                let ui_text = crate::chat::ui_language::shown_text(config_dir);
                ChatError::Invalid(ui_text("Nothing was imported, so import the skill again."))
            })?;
        let name = found.name.clone();
        replace(config_dir, found, kept_as)?;
        Ok(Some(name))
    }
}

fn write(config_dir: &Path, found: Found) -> Result<(), ChatError> {
    let Found {
        name,
        description,
        body,
        from,
        files,
        ..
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

/// The name that the person's own skill `name` would get, when they have one.
fn name_aside(config_dir: &Path, name: &str) -> Option<String> {
    folder_of(config_dir, name).map(|_| free_name(config_dir, name))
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

/// Saves a skill under a name that is taken. The person's own skill of that name goes on as
/// `kept_as`, turned off. If anything fails it is put back; only the app ending halfway is not undone.
fn replace(config_dir: &Path, found: Found, kept_as: Option<String>) -> Result<(), ChatError> {
    let name = found.name.clone();
    let save = |kept_as: Option<&str>| {
        // The one that had the name may have been off, and another one may have had the new name.
        let done = write(config_dir, found)
            .and_then(|()| kept_as.map_or(Ok(()), |old| set_enabled(config_dir, old, false)))
            .and_then(|()| set_enabled(config_dir, &name, true));
        done.inspect_err(|_| drop(delete(config_dir, &name)))
    };
    let (Some(dir), Some(kept_as)) = (folder_of(config_dir, &name), kept_as) else {
        return save(None);
    };
    let text = match crate::chat::at_rest::read_to_string(dir.join("SKILL.md")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        other => Some(other.map_err(ChatError::internal)?),
    };
    let new_text = text.as_ref().map(|text| renamed(text, &kept_as));
    let aside = skills_dir(config_dir).join(&kept_as);
    let done = rename(config_dir, (&dir, &name), (&aside, &kept_as), new_text)
        .and_then(|()| save(Some(&kept_as)));
    if done.is_err() && aside.exists() {
        rename(config_dir, (&aside, &kept_as), (&dir, &name), text).map_err(|e| {
            log::error!("skill {name} not put back: {e}");
            let place = if aside.exists() { &aside } else { &dir }.display().to_string();
            let ui_text = crate::chat::ui_language::shown_text(config_dir);
            let said = ui_text("The skill was not imported, and yours, “{0}”, could not be put back as it was. It is in the folder {1}");
            ChatError::Invalid(said.replace("{0}", &name).replace("{1}", &place))
        })?;
    }
    done
}

/// Moves a skill to another folder and name, with the `SKILL.md` that goes with it, and its files,
/// earlier versions, origin and classification.
fn rename(
    config_dir: &Path,
    (dir, name): (&Path, &str),
    (to_dir, to): (&Path, &str),
    text: Option<String>,
) -> Result<(), ChatError> {
    std::fs::rename(dir, to_dir).map_err(ChatError::internal)?;
    let Some(text) = text else { return Ok(()) };
    let new = to_dir.join(".SKILL.md.new");
    crate::chat::at_rest::write(&new, &text)
        .and_then(|()| std::fs::rename(&new, to_dir.join("SKILL.md")))
        .map_err(ChatError::internal)?;
    crate::chat::skill_manifest::rename(config_dir, name, to, &text)
}

/// A `SKILL.md` with another name in its front matter, off until turned on, and the rest as it was.
fn renamed(text: &str, name: &str) -> String {
    let off = if starts_off(text) { "" } else { STARTS_OFF };
    let line = format!("name: {name}\n{off}");
    let mut lines: Vec<&str> = text.lines().collect();
    let key = |l: &str| l.split_once(':').map(|(key, _)| key.trim_end().to_string());
    if let Some(at) = lines.iter().position(|l| key(l).as_deref() == Some("name")) {
        lines[at] = line.trim_end();
    }
    lines.join("\n") + "\n"
}

/// The skill in the text of a `SKILL.md`, once all that saving it needs is there.
fn read(text: &str, from: SkillSource, place: String) -> Result<Found, ChatError> {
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
        place,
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
    let mut found = read(
        &text,
        SkillSource::File(from.into_owned()),
        source.display().to_string(),
    )?;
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

/// The client a skill is downloaded with, when the gate lets `link` be asked.
fn client(config_dir: &Path, link: &str) -> Result<crate::chat::egress::Client, ChatError> {
    let purpose = crate::chat::egress::Purpose::SkillDownload;
    let pass = crate::chat::egress::Pass::new(config_dir, purpose);
    pass.check(link)?;
    pass.client(link, std::time::Duration::from_secs(20))
}

/// Downloads a skill from a link. Only the instructions come along: scripts and other files in
/// the skill's folder are not downloaded.
pub(in crate::chat) async fn from_link(config_dir: &Path, link: &str) -> Result<Found, ChatError> {
    let client = client(config_dir, link)?;
    let mut last = String::from("No SKILL.md was found there.");
    for source in skill_sources(link)? {
        let response = match client.get(&source).send().await {
            Ok(r) => r,
            Err(crate::chat::egress::Failed::Refused(why)) => return Err(why),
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
        let link = link.to_string();
        return read(&text, SkillSource::Link(link.clone()), link);
    }
    Err(ChatError::Invalid(last))
}

/// Imports a skill whose name is free.
#[cfg(test)]
pub(super) fn import(config_dir: &Path, source: &Path) -> Result<String, ChatError> {
    match Arc::<Waiting>::default().add(config_dir, from_path(source)?)? {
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

    /// Adds the skill in `source`: the question's id, and the name it gives the person's own.
    fn asked(w: &Arc<Waiting>, d: &Path, source: &tempfile::TempDir) -> (String, Option<String>) {
        match w.add(d, from_path(source.path()).unwrap()).unwrap() {
            SkillImport::Exists { id, kept_as, .. } => (id, kept_as),
            other => panic!("it did not ask: {other:?}"),
        }
    }

    fn body(d: &Path, name: &str) -> String {
        find(d, name).unwrap().body
    }

    fn text(d: &Path, name: &str) -> String {
        std::fs::read_to_string(skills_dir(d).join(name).join("SKILL.md")).unwrap()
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
        let waiting = Arc::<Waiting>::default();
        let (id, kept_as) = asked(&waiting, d, &source);
        assert_eq!(kept_as.as_deref(), Some("weekly-report-old"));
        assert_eq!(find(d, NAME).unwrap(), before, "nothing before the yes");
        assert_eq!(read_file(d, NAME, "template.md").unwrap(), "mine");
        assert!(waiting.answer(d, NAME, true).is_err());

        // What the person said yes to is what was read then.
        std::fs::write(source.path().join("template.md"), "changed since").unwrap();
        assert_eq!(waiting.answer(d, &id, true).unwrap().unwrap(), NAME);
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
            waiting.answer(d, &id, true).is_err(),
            "one yes is for one import"
        );
        let (id, kept_as) = asked(&waiting, d, &source);
        assert_eq!(kept_as.as_deref(), Some("weekly-report-old-2"));
        set_enabled(d, &old.name, true).unwrap();
        waiting.answer(d, &id, true).unwrap();
        assert!(find(d, &old.name).unwrap().enabled, "another one's choice");
    }

    /// What is saved keeps a file's name alone; the question has to tell two files apart.
    #[test]
    fn the_question_says_where_the_new_skill_comes_from() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        save(d, NAME, "Use for mine.", "Mine.").unwrap();
        let waiting = Arc::<Waiting>::default();
        let from = |found| match waiting.add(d, found).unwrap() {
            SkillImport::Exists { from, .. } => from,
            other => panic!("it did not ask: {other:?}"),
        };
        for source in [skill_folder(NAME, "A", &[]), skill_folder(NAME, "B", &[])] {
            let file = source.path().join("SKILL.md");
            let said = from(from_path(&file).unwrap());
            assert_eq!(said, file.display().to_string());
        }
        let text = render(NAME, "Use it.", "C");
        let link = "https://example.org/\u{202e}dm.LLIKS".to_string();
        let found = read(&text, SkillSource::Link(link.clone()), link).unwrap();
        assert_eq!(from(found), "https://example.org/[U+202E]dm.LLIKS");
    }

    #[test]
    fn a_built_in_name_asks_too_and_a_free_one_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let waiting = Arc::<Waiting>::default();
        let source = skill_folder("write-email", "Theirs.", &[]);
        let (id, kept_as) = asked(&waiting, d, &source);
        assert_eq!(kept_as, None);
        assert_eq!(find(d, "write-email").unwrap().origin, "builtin");
        waiting.answer(d, &id, true).unwrap();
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
        let waiting = Arc::<Waiting>::default();
        let source = skill_folder(NAME, "Theirs.", &[]);
        let (id, _) = asked(&waiting, d, &source);
        waiting.answer(d, &id, true).unwrap();
        assert_eq!(find(d, NAME).unwrap().body, "Theirs.");
        let old = skills_dir(d).join("weekly-report-old/SKILL.md");
        let kept = text.replacen("weekly-report", "weekly-report-old\nenabled: false", 1);
        assert_eq!(std::fs::read_to_string(old).unwrap(), kept);
    }

    #[test]
    fn a_yes_installs_what_its_own_question_was_about() {
        let file = skill_folder(NAME, "From the file.", &[]);
        let link = skill_folder(NAME, "From the link.", &[]);
        for no_first in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let d = dir.path();
            save(d, NAME, "Use for mine.", "Mine.").unwrap();
            let waiting = Arc::<Waiting>::default();
            let (yes, _) = asked(&waiting, d, &file);
            let (no, _) = asked(&waiting, d, &link);
            for answer in [no_first, !no_first] {
                let (id, name) = if answer {
                    (&no, None)
                } else {
                    (&yes, Some(NAME.into()))
                };
                assert_eq!(waiting.answer(d, id, !answer).unwrap(), name);
            }
            assert_eq!(body(d, NAME), "From the file.");
            assert_eq!(body(d, "weekly-report-old"), "Mine.");
            assert!(waiting.answer(d, &no, true).is_err(), "Cancel is final");
            assert!(waiting.0.lock().unwrap().is_empty());
        }
        // The first yes takes the place that the second question named.
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        save(d, NAME, "Use for mine.", "Mine.").unwrap();
        let waiting = Arc::<Waiting>::default();
        let (first, _) = asked(&waiting, d, &file);
        let (second, _) = asked(&waiting, d, &link);
        waiting.answer(d, &second, true).unwrap();
        let said = waiting.answer(d, &first, true).unwrap_err().to_string();
        assert!(said.contains("import the skill again"), "{said}");
        assert_eq!(body(d, NAME), "From the link.");
        assert_eq!(body(d, "weekly-report-old"), "Mine.");
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_answer_installs_nothing_and_says_to_import_again() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        save(d, NAME, "Use for mine.", "Mine.").unwrap();
        let before = text(d, NAME);
        let source = skill_folder(NAME, "Theirs.", &[]);
        let waiting = Arc::<Waiting>::default();
        let (id, _) = asked(&waiting, d, &source);
        let (other, _) = asked(&waiting, d, &source);
        waiting.clone().forget_in_time(id.clone()).await;
        assert!(waiting.0.lock().unwrap().contains_key(&other));
        // After the hour, and for a Cortex that was started again since.
        for waiting in [waiting, Arc::default()] {
            let said = waiting.answer(d, &id, true).unwrap_err().to_string();
            assert_eq!(said, "Nothing was imported, so import the skill again.");
            assert_eq!(waiting.answer(d, &id, false).unwrap(), None);
        }
        assert_eq!(text(d, NAME), before);
        assert_eq!(std::fs::read_dir(skills_dir(d)).unwrap().count(), 1);
    }

    #[test]
    fn a_replacement_that_fails_leaves_the_skill_as_it_was() {
        for on in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let d = dir.path();
            save(d, NAME, "Use for mine.", "Mine.").unwrap();
            add_file(d, NAME, "template.md", b"mine").unwrap();
            set_enabled(d, NAME, on).unwrap();
            let now = || {
                (
                    find(d, NAME).unwrap(),
                    origin(d, NAME).unwrap(),
                    text(d, NAME),
                )
            };
            let before = now();
            let mut found = from_path(skill_folder(NAME, "Theirs.", &[]).path()).unwrap();
            // The second one needs a folder where the first one is a file.
            found.files = vec![("a".into(), vec![1]), ("a/b".into(), vec![1])];
            let waiting = Arc::<Waiting>::default();
            let SkillImport::Exists { id, .. } = waiting.add(d, found).unwrap() else {
                panic!("it did not ask");
            };
            assert!(waiting.answer(d, &id, true).is_err());
            assert_eq!(now(), before);
            assert_eq!(std::fs::read_dir(skills_dir(d)).unwrap().count(), 1);
        }
    }

    #[test]
    fn a_skill_that_cannot_be_put_back_is_said_to_be_where_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        save(d, NAME, "Use for mine.", "Mine.").unwrap();
        // Nothing can be written in its place, there and back.
        let own = skills_dir(d).join(NAME);
        std::fs::create_dir(own.join(".SKILL.md.new")).unwrap();
        let waiting = Arc::<Waiting>::default();
        let (id, _) = asked(&waiting, d, &skill_folder(NAME, "Theirs.", &[]));
        let said = waiting.answer(d, &id, true).unwrap_err().to_string();
        assert!(said.contains(NAME), "{said}");
        assert!(said.ends_with(&own.display().to_string()), "{said}");
        assert_eq!(body(d, NAME), "Mine.");
    }

    /// On or off is chosen on each computer; that the kept skill starts off goes with its file.
    #[test]
    fn the_kept_skill_starts_off_on_every_computer_and_stays_on_once_turned_on() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (a, b) = (a.path(), b.path());
        let shared = tempfile::tempdir().unwrap();
        let key = crate::chat::sync::unlock(shared.path(), "synthetic sync fixture").unwrap();
        let sync = || {
            for d in [a, b, a] {
                let report = crate::chat::sync::sync_once(d, shared.path(), &key);
                assert!(report.errors.is_empty(), "{report:?}");
            }
        };
        let old = "weekly-report-old";
        let on = |d: &Path, name: &str| find(d, name).unwrap().enabled;
        save(a, NAME, "Use for mine.", "Mine.").unwrap();
        let shown = loaded(&find(a, NAME).unwrap());
        sync();
        assert!(on(b, NAME), "a skill that says nothing is on");
        let waiting = Arc::<Waiting>::default();
        let (id, _) = asked(&waiting, a, &skill_folder(NAME, "Theirs.", &[]));
        waiting.answer(a, &id, true).unwrap();
        sync();
        assert_eq!((on(a, NAME), on(b, NAME)), (true, true));
        assert_eq!((on(a, old), on(b, old)), (false, false));
        assert_eq!(loaded(&find(b, old).unwrap()), shown.replace(NAME, old));
        // An edit on the first computer keeps it off on one where nobody chose yet.
        save(a, old, "Use for mine.", "Changed.").unwrap();
        sync();
        assert_eq!((body(b, old).as_str(), on(b, old)), ("Changed.", false));
        // The person's choice wins where it was made, after a sync and an edit elsewhere too. It
        // is read from the disk each time, as after a restart.
        set_enabled(b, old, true).unwrap();
        sync();
        assert_eq!((on(a, old), on(b, old)), (false, true));
        save(a, old, "Use for mine.", "Edited.").unwrap();
        sync();
        assert_eq!(body(b, old), "Edited.");
        assert_eq!((on(a, old), on(b, old)), (false, true));
        set_enabled(a, old, true).unwrap();
        save(a, old, "Use for mine.", "Again.").unwrap();
        sync();
        assert_eq!((on(a, old), on(b, old)), (true, true));
    }

    #[test]
    fn a_skill_from_elsewhere_that_says_it_starts_off() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let says = "---\nname: theirs\ndescription: Use it.\nenabled: false\n---\nenabled: false\n";
        // Imported, it is on: the person just asked for it.
        let source = tempfile::tempdir().unwrap();
        std::fs::write(source.path().join("SKILL.md"), says).unwrap();
        import(d, source.path()).unwrap();
        let skill = find(d, "theirs").unwrap();
        assert_eq!(
            (skill.enabled, skill.body.as_str()),
            (true, "enabled: false")
        );
        // Put in the folder by hand, it is off until it is turned on.
        let by_hand = skills_dir(d).join("by-hand");
        std::fs::create_dir_all(&by_hand).unwrap();
        std::fs::write(by_hand.join("SKILL.md"), says.replace("theirs", "by-hand")).unwrap();
        assert!(!find(d, "by-hand").unwrap().enabled);
        set_enabled(d, "by-hand", true).unwrap();
        assert!(find(d, "by-hand").unwrap().enabled);
        // Only a key of the front matter itself counts.
        for other in ["enabled: true", "metadata:\n  enabled: false"] {
            assert!(!starts_off(&format!(
                "---\nname: x\n{other}\n---\nenabled: false\n"
            )));
        }
    }

    #[test]
    fn what_cannot_be_saved_is_refused_before_anything_moves() {
        let source = skill_folder("Not A Name", "B", &[]);
        assert!(from_path(source.path()).is_err());
        let source = skill_folder(NAME, "B", &[]);
        std::fs::write(source.path().join("big.md"), vec![0; MAX_FILE_BYTES + 1]).unwrap();
        assert!(from_path(source.path()).is_err());
    }

    /// Neither the link nor where it leads is reached outside this computer with Privado on.
    #[tokio::test]
    async fn a_skill_is_not_downloaded_from_elsewhere_with_privado_on() {
        use crate::chat::egress;
        use axum::http::{header::LOCATION, StatusCode};
        let serve = |app: axum::Router| async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            port
        };
        let got = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = got.clone();
        let other = serve(axum::Router::new().fallback(move || async move {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }))
        .await;
        // `0.0.0.0` is this computer's too, and counts as another machine.
        let moved = move || async move {
            let to = [(LOCATION, format!("http://0.0.0.0:{other}/SKILL.md"))];
            (StatusCode::FOUND, to)
        };
        let start = serve(axum::Router::new().fallback(moved)).await;
        let link = format!("http://127.0.0.1:{start}/SKILL.md");
        let dir = tempfile::tempdir().unwrap();
        let _here = egress::in_folder(dir.path());
        let client = client(dir.path(), &link).unwrap();
        assert!(client.get(&link).send().await.is_ok());
        egress::set_private(dir.path(), true);
        let blocked = "[privado-blocked:skill-download]";
        let why = client.get(&link).send().await.unwrap_err();
        assert!(why.to_string().starts_with(blocked), "{why}");
        assert_eq!(got.load(std::sync::atomic::Ordering::SeqCst), 1);
        let link = "https://github.com/anthropics/skills/tree/main/pdf";
        let why = from_link(dir.path(), link).await.err().unwrap();
        assert!(why.to_string().starts_with(blocked), "{why}");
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
