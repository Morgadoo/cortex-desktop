//! Publish notebook versions through the project grant. Only the sealed manifest
//! identifies active pages; unrelated Markdown and historical copies are never input.
use super::super::{fingerprint, Record};
use super::{version_text, ArtifactStore, ChatError, Envelope, Notebook};
use crate::chat::{grounding::notes, store};
use crate::support::settings_file::{read_json, Storage};
use cortex_vault::Vault;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
struct Page {
    heading: Option<String>,
    path: String,
    hash: String,
    /// The chats that changed it with the notes tools.
    #[serde(default)]
    chats: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct Published {
    version: usize,
    pages: Vec<Page>,
}

pub(super) struct Book {
    vault: Vault,
    marker: PathBuf,
    published: Published,
}

pub(super) fn conflict() -> ChatError {
    ChatError::Invalid("The project notes changed. Reopen the project and try again.".into())
}

fn config(store: &ArtifactStore) -> Option<&Path> {
    let dir = store.root().parent()?.parent()?;
    (ArtifactStore::local(dir).root() == store.root()).then_some(dir)
}

fn marker(dir: &Path, root: &Path, id: &impl std::fmt::Display) -> PathBuf {
    let key = Sha256::digest(root.as_os_str().as_encoded_bytes());
    store::chat_dir(dir)
        .join("project-notes")
        .join(format!("{id}-{key:x}.migrated.json"))
}

/// Project search ranks these separately, after applying the artifact gate.
pub(crate) fn managed_paths(dir: &Path, project: &str, root: &Path) -> HashSet<String> {
    let Some(envelope) = super::find(&ArtifactStore::local(dir), project) else {
        return HashSet::new();
    };
    let pages = pages(dir, root, &envelope).unwrap_or_default();
    pages.into_iter().map(|(_, path, _)| path).collect()
}

/// Whether pages of the notebook `id` were published in the folder `root`.
pub(crate) fn has_pages(dir: &Path, root: &Path, id: &str) -> bool {
    let path = marker(dir, root, &id);
    path.with_extension("pending").exists() || path.exists()
}

/// The pages of `envelope` in the folder `root`: the heading, the place and the chats that changed it.
pub(crate) fn pages(
    dir: &Path,
    root: &Path,
    envelope: &Envelope,
) -> Result<Vec<(String, String, Vec<String>)>, ChatError> {
    let path = marker(dir, root, &envelope.id);
    cortex_store::index::kept(dir, &format!("pages {}", path.display()), || {
        let mut all = Vec::new();
        for path in [&path.with_extension("pending"), &path] {
            let plan = read_json::<Published>(path, Storage::Sealed)?.unwrap_or_default();
            let pages = plan.pages.into_iter();
            all.extend(pages.map(|p| (p.heading.unwrap_or_default(), p.path, p.chats)));
        }
        Ok(all)
    })
}

/// Notes that `chat` is about to change the page at `path`, whose section then comes from it too. Before
/// the write, so a write that fails errs to the closed side; an error when the pages cannot be read, for
/// then the page would not follow the chat.
pub(crate) fn changed_by(dir: &Path, root: &Path, path: &str, chat: &str) -> Result<(), ChatError> {
    let store = ArtifactStore::local(dir);
    for envelope in store.list() {
        let origin = envelope.provenance.origin.as_ref();
        let project = origin.and_then(|o| o.project_id.as_ref());
        let Some(project) = project.filter(|_| has_pages(dir, root, &envelope.id.to_string()))
        else {
            continue;
        };
        // With the lock that a new version is published under, which ends what is pending.
        let _grant = lock(&store, project.as_str());
        let marker = marker(dir, root, &envelope.id);
        if marker.with_extension("pending").exists() {
            return Err(conflict());
        }
        let mut plan = read_json::<Published>(&marker, Storage::Sealed)?.unwrap_or_default();
        let page = plan.pages.iter_mut().find(|p| p.path == path);
        if let Some(page) = page.filter(|p| !p.chats.iter().any(|c| c == chat)) {
            page.chats.push(chat.to_string());
            store::write_json(&marker, &plan)?;
        }
    }
    Ok(())
}

pub(super) fn lock(
    store: &ArtifactStore,
    project: &str,
) -> Option<cortex_store::file_lock::FileLock> {
    Some(cortex_store::file_lock::hold(&notes::metadata(
        config(store)?,
        project,
    )))
}

fn open(store: &ArtifactStore, envelope: &Envelope) -> Result<Option<Book>, ChatError> {
    let Some(dir) = config(store) else {
        return Ok(None);
    };
    let Some(id) = envelope
        .provenance
        .origin
        .as_ref()
        .and_then(|o| o.project_id.as_ref())
    else {
        return Ok(None);
    };
    let Some(grant) = notes::grant(dir, id.as_str()) else {
        return Ok(None);
    };
    open_book(dir, &grant.root, envelope).map(Some)
}

fn open_book(dir: &Path, root: &Path, envelope: &Envelope) -> Result<Book, ChatError> {
    if root.canonicalize().map_err(ChatError::internal)? != root {
        return Err(conflict());
    }
    let vault = Vault::open(root, dir).map_err(ChatError::internal)?;
    let marker = marker(dir, root, &envelope.id);
    let published = if marker.try_exists().map_err(ChatError::internal)? {
        store::read_json(&marker).ok_or_else(conflict)?
    } else {
        Published::default()
    };
    Ok(Book {
        vault,
        marker,
        published,
    })
}

fn stem(title: &str) -> String {
    let name: String = title
        .chars()
        .scan(0, |bytes, c| {
            *bytes += c.len_utf8();
            (*bytes <= 180).then_some(if c.is_control() || "<>:\"/\\|?*#[]^".contains(c) {
                '_'
            } else {
                c
            })
        })
        .collect();
    let name = name.trim_matches([' ', '.']);
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if name.is_empty() {
        return "Page".into();
    }
    if matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit())
    {
        return format!("_{name}");
    }
    name.into()
}

fn linked(mut body: String, pages: &[Page]) -> String {
    for link in cortex_vault::parse(&body).links.into_iter().rev() {
        if link.embed || link.wiki {
            continue;
        }
        let target = if link.target.is_empty() {
            link.fragment.as_deref().unwrap_or_default()
        } else {
            link.target.trim_end_matches(".md")
        };
        let Some(page) = pages.iter().find(|p| {
            p.heading.as_ref().is_some_and(|h| {
                h.eq_ignore_ascii_case(target)
                    || h.to_lowercase().replace(' ', "-") == target.to_lowercase()
            })
        }) else {
            continue;
        };
        let path = page.path.trim_end_matches(".md");
        let alias = link
            .alias
            .filter(|a| !a.is_empty())
            .map(|a| format!("|{a}"))
            .unwrap_or_default();
        body.replace_range(link.range, &format!("[[{path}{alias}]]"));
    }
    body
}

fn create(vault: &mut Vault, path: &str, text: &str) -> Result<(), ChatError> {
    vault.ensure_folders(path).map_err(ChatError::internal)?;
    match vault.create_with_text(path, text.into()) {
        Ok(_) => (),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(ChatError::internal(e)),
    }
    if vault.read(path).map_err(ChatError::internal)?.text != text {
        return Err(conflict());
    }
    Ok(())
}

impl Book {
    fn current(&self) -> Result<String, ChatError> {
        self.snapshot().map(|(text, _)| text)
    }

    fn snapshot(&self) -> Result<(String, Vec<String>), ChatError> {
        let mut book = Notebook::default();
        let mut hashes = Vec::new();
        for page in &self.published.pages {
            let note = self.vault.read(&page.path).map_err(ChatError::internal)?;
            hashes.push(note.hash);
            let body = note.text;
            if let Some(heading) = &page.heading {
                book.sections.push(super::super::Section {
                    heading: heading.clone(),
                    body,
                });
            } else {
                book.preamble = body
            }
        }
        Ok((book.render(), hashes))
    }

    fn publish(
        &mut self,
        store: &ArtifactStore,
        envelope: &Envelope,
        markdown: &str,
    ) -> Result<(), ChatError> {
        let version = envelope.versions.len();
        if self.published.version > version {
            return Err(conflict());
        }
        if self.published.version == version
            && self.current()? == Notebook::parse(markdown).render()
        {
            return Ok(());
        }
        for n in self.published.version + 1..=version {
            let path = format!("Caderno/History/{}-{n}.history.md", envelope.id);
            create(&mut self.vault, &path, &version_text(store, envelope, n)?)?;
        }
        let book = Notebook::parse(markdown);
        let mut pages = Vec::<Page>::new();
        let mut texts = Vec::new();
        let mut old = std::mem::take(&mut self.published.pages);
        let entries = (!book.preamble.is_empty())
            .then_some((None, book.preamble))
            .into_iter()
            .chain(book.sections.into_iter().map(|s| (Some(s.heading), s.body)));
        for (heading, body) in entries {
            let previous = old
                .iter()
                .position(|p| p.heading == heading)
                .map(|i| old.remove(i));
            let (path, hash, chats) = if let Some(p) = previous {
                (p.path, p.hash, p.chats)
            } else {
                let name = stem(heading.as_deref().unwrap_or("Caderno"));
                let mut path = format!("Caderno/{name}.md");
                let mut number = 1;
                while pages
                    .iter()
                    .any(|p| p.path.to_lowercase() == path.to_lowercase())
                    || old.iter().any(|p| p.path == path)
                    || self
                        .vault
                        .files()
                        .keys()
                        .any(|p| p.to_lowercase() == path.to_lowercase())
                {
                    number += 1;
                    path = format!("Caderno/{name} ({number}).md");
                }
                (path, String::new(), Vec::new())
            };
            pages.push(Page {
                heading,
                path,
                hash,
                chats,
            });
            texts.push(body);
        }
        let pending = self.marker.with_extension("pending");
        if pending.try_exists().map_err(ChatError::internal)? {
            let plan: Published = store::read_json(&pending).ok_or_else(conflict)?;
            if plan.version == version && plan.pages.len() == pages.len() {
                pages = plan.pages;
            } else if plan.version > self.published.version {
                return Err(conflict());
            }
        }
        let plan = Published { version, pages };
        store::write_json(&pending, &plan)?;
        let mut pages = plan.pages;
        let texts: Vec<_> = texts.into_iter().map(|body| linked(body, &pages)).collect();
        for (page, text) in pages.iter_mut().zip(texts) {
            if page.hash.is_empty() {
                create(&mut self.vault, &page.path, &text)?;
            } else {
                let current = self.vault.read(&page.path).map_err(ChatError::internal)?;
                if current.text != text {
                    self.vault
                        .restore(&page.path, &page.hash, Some(&text))
                        .map_err(ChatError::internal)?;
                }
            }
            let note = self.vault.read(&page.path).map_err(ChatError::internal)?;
            if note.text != text {
                return Err(conflict());
            }
            page.hash = note.hash;
        }
        for page in old {
            if self.vault.files().contains_key(&page.path) {
                self.vault
                    .restore(&page.path, &page.hash, None)
                    .map_err(ChatError::internal)?;
            }
        }
        self.published = Published { version, pages };
        store::write_json(&self.marker, &self.published)?;
        std::fs::remove_file(pending).map_err(ChatError::internal)?;
        Ok(())
    }
}

pub(super) fn prepare(
    store: &ArtifactStore,
    envelope: Option<&Envelope>,
) -> Result<Option<Book>, ChatError> {
    let Some(envelope) = envelope else {
        return Ok(None);
    };
    let Some(mut book) = open(store, envelope)? else {
        return Ok(None);
    };
    if book.published.version != envelope.versions.len() {
        book.publish(
            store,
            envelope,
            &version_text(store, envelope, envelope.versions.len())?,
        )?;
    }
    // Keep an exact copy of outside edits before applying a later edit or restore.
    for page in &mut book.published.pages {
        let note = book.vault.read(&page.path).map_err(ChatError::internal)?;
        if note.hash != page.hash {
            let path = format!("Caderno/History/{}-{}.history.md", envelope.id, note.hash);
            create(&mut book.vault, &path, &note.text)?;
            page.hash = note.hash;
        }
    }
    Ok(Some(book))
}

pub(super) fn finish(
    store: &ArtifactStore,
    envelope: &Envelope,
    markdown: &str,
    prepared: Option<Book>,
) -> Result<(), ChatError> {
    let mut book = match prepared {
        Some(book) => book,
        None => {
            let Some(book) = open(store, envelope)? else {
                return Ok(());
            };
            book
        }
    };
    book.publish(store, envelope, markdown)
}

pub(super) fn live(
    store: &ArtifactStore,
    envelope: &Envelope,
    markdown: String,
    record: &mut Record,
) -> Result<String, ChatError> {
    let _grant = envelope
        .provenance
        .origin
        .as_ref()
        .and_then(|o| o.project_id.as_ref())
        .and_then(|id| lock(store, id.as_str()));
    let Some(mut book) = open(store, envelope)? else {
        return Ok(markdown);
    };
    if book.published.version != envelope.versions.len() {
        book.publish(store, envelope, &markdown)?;
    }
    transfer_authorship(&markdown, record, &book.published.pages);
    let now = book.current()?;
    trace(&markdown, &now, record, &book.published.pages);
    Ok(now)
}

/// Where the sections came from, after what was done in the folder since `before` was published.
fn trace(before: &str, now: &str, record: &mut Record, pages: &[Page]) {
    for page in pages {
        let heading = page.heading.as_deref().unwrap_or_default();
        record.came_from(heading, page.chats.iter().cloned());
    }
    record.trace(before, now);
}

fn transfer_authorship(markdown: &str, record: &mut Record, pages: &[Page]) {
    // Rewriting a link changes its fingerprint. Only transfer authorship from
    // the sealed source, never from content an external editor supplied.
    for section in Notebook::parse(markdown).sections {
        if let Some(written) = record
            .cortex
            .iter_mut()
            .find(|w| w.heading == section.heading && w.fingerprint == fingerprint(&section.body))
        {
            written.fingerprint = fingerprint(&linked(section.body, pages));
        }
    }
}

/// Caller holds the grant lock until revocation. Never publish during detach:
/// either side may have changed since the last successful publication.
pub(crate) fn import_edits(dir: &Path, project: &str, root: &Path) -> Result<(), ChatError> {
    let store = ArtifactStore::local(dir);
    let Some(envelope) = super::find(&store, project) else {
        return Ok(());
    };
    let book = open_book(dir, root, &envelope)?;
    if book
        .marker
        .with_extension("pending")
        .try_exists()
        .map_err(ChatError::internal)?
    {
        return Err(conflict());
    }
    let (text, hashes) = book.snapshot()?;
    let pages = &book.published.pages;
    let changed = pages
        .iter()
        .zip(&hashes)
        .any(|(page, hash)| page.hash != *hash);
    let version = envelope.versions.len();
    let (markdown, mut record) = super::version_files(&store, &envelope, version)?;
    // A previous attempt may have committed the artifact before revocation failed.
    if book.published.version == 0
        || book.published.version > version
        || (book.published.version != version && text != markdown)
    {
        return Err(conflict());
    }
    if changed && text != markdown {
        transfer_authorship(&markdown, &mut record, pages);
        trace(&markdown, &text, &mut record, pages);
        let (source, files) = super::files(&text, &record)?;
        store.save(
            &envelope.id,
            super::Save {
                source,
                files,
                author: super::Author::Person.actor(),
                message: Some("Edited".into()),
                title: None,
            },
        )?;
    }
    if book.snapshot()?.1 != hashes {
        return Err(conflict());
    }
    Ok(())
}
