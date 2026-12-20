//! Optimistic source edits and a blocking change feed for a background worker.
use super::{digest, invalid, markdown, parse, Entry, Vault};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write},
    ops::Range,
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub text: String,
    pub hash: String,
}

impl Snapshot {
    fn new(text: String) -> Self {
        Self {
            hash: digest(text.as_bytes()),
            text,
        }
    }
}

#[derive(Debug)]
pub enum Save {
    Unchanged,
    Saved(Snapshot),
    Conflict {
        mine: Snapshot,
        disk: Option<Snapshot>,
    },
}

impl Vault {
    fn path(&self, name: &str) -> io::Result<PathBuf> {
        if !markdown(name) {
            return Err(invalid());
        }
        self.checked_path(name)
    }

    fn checked_path(&self, name: &str) -> io::Result<PathBuf> {
        if name.contains(['\\', ':']) {
            return Err(invalid());
        }
        let mut path = self.root.clone();
        for part in name.split('/') {
            if part.is_empty() || part.starts_with('.') {
                return Err(invalid());
            }
            path.push(part);
            match path.symlink_metadata() {
                Ok(m) if m.is_symlink() || (!m.is_dir() && !m.is_file()) => return Err(invalid()),
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        if path.parent().ok_or_else(invalid)?.canonicalize()?
            != path.parent().ok_or_else(invalid)?
        {
            return Err(invalid());
        }
        Ok(path)
    }

    pub fn read(&self, name: &str) -> io::Result<Snapshot> {
        fs::read_to_string(self.path(name)?).map(Snapshot::new)
    }

    /// Only indexed attachments may be previewed, even after a directory change.
    pub fn attachment(&self, name: &str) -> io::Result<Vec<u8>> {
        use io::Read;
        if markdown(name) || !self.entries.contains_key(name) {
            return Err(invalid());
        }
        let mut bytes = Vec::new();
        const LIMIT: u64 = 16 * 1024 * 1024;
        fs::File::open(self.checked_path(name)?)?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > LIMIT {
            return Err(invalid());
        }
        Ok(bytes)
    }

    /// Publish a reviewed draft atomically without replacing a concurrent edit.
    pub fn create_draft_in_folder(&mut self, name: &str, text: &str) -> io::Result<()> {
        let (folder, file) = name.split_once('/').ok_or_else(invalid)?;
        if file.contains('/')
            || file.starts_with('.')
            || file.contains([':', '\\'])
            || !markdown(file)
        {
            return Err(invalid());
        }
        let dir = self.checked_path(folder)?;
        if !dir.is_dir() {
            fs::create_dir(&dir)?;
        }
        let path = self.path(name)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(text.as_bytes())?;
        tmp.persist_noclobber(path)?;
        self.refresh()?;
        Ok(())
    }

    pub fn create_note(&mut self, name: &str) -> io::Result<Snapshot> {
        fs::File::create_new(self.path(name)?)?;
        self.refresh()?;
        self.read(name)
    }

    /// Create missing calendar folders one checked component at a time. Never
    /// use a concurrent writer's content as the base for a template.
    pub fn ensure_folders(&self, name: &str) -> io::Result<()> {
        if !markdown(name)
            || name.contains(['\\', ':'])
            || name.split('/').any(|p| p.is_empty() || p.starts_with('.'))
        {
            return Err(invalid());
        }
        for (end, _) in name.match_indices('/') {
            let folder = self.checked_path(&name[..end])?;
            if !folder.is_dir() {
                fs::create_dir(folder)?;
            }
        }
        Ok(())
    }

    pub fn daily(&mut self, name: &str, initial: &str) -> io::Result<Snapshot> {
        self.ensure_folders(name)?;
        match fs::File::create_new(self.path(name)?) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return self.read(name),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        self.refresh()?;
        let empty = Snapshot::new(String::new());
        match self.patch(name, &empty, 0..0, initial)? {
            Save::Saved(note) => Ok(note),
            Save::Unchanged => Ok(empty),
            Save::Conflict { .. } => self.read(name),
        }
    }

    /// Publish a complete new note without replacing an existing file.
    pub fn create_with_text(&mut self, name: &str, text: String) -> io::Result<Snapshot> {
        let path = self.path(name)?;
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or_else(invalid)?)?;
        tmp.write_all(text.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(path)?;
        let _ = self.refresh();
        Ok(Snapshot::new(text))
    }

    /// Undo must preserve even mixed line endings. None means the note was created.
    pub fn restore(
        &mut self,
        name: &str,
        expected: &str,
        previous: Option<&str>,
    ) -> io::Result<()> {
        let base = self.read(name)?;
        if base.hash != expected {
            return Err(invalid());
        }
        if let Some(text) = previous {
            if matches!(
                self.save_exact(name, &base, text.into())?,
                Save::Conflict { .. }
            ) {
                return Err(invalid());
            }
        } else {
            fs::remove_file(self.path(name)?)?;
            let _ = self.refresh();
        }
        Ok(())
    }

    /// `base` carries the expected hash and original bytes, so a stale range is
    /// never applied to a different revision. Ranges count bytes including BOM.
    pub fn patch(
        &mut self,
        name: &str,
        base: &Snapshot,
        range: Range<usize>,
        replacement: &str,
    ) -> io::Result<Save> {
        if digest(base.text.as_bytes()) != base.hash || base.text.get(range.clone()).is_none() {
            return Err(invalid());
        }
        let mut text = base.text.clone();
        let replacement = if base.text.contains("\r\n") {
            replacement.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            replacement.into()
        };
        text.replace_range(range, &replacement);
        self.save_exact(name, base, text)
    }

    fn save_exact(&mut self, name: &str, base: &Snapshot, text: String) -> io::Result<Save> {
        let mine = Snapshot::new(text);
        let path = self.path(name)?;
        let mut tmp = tempfile::Builder::new()
            .prefix(".cortex-")
            .tempfile_in(path.parent().ok_or_else(invalid)?)?;
        tmp.write_all(mine.text.as_bytes())?;
        tmp.as_file().sync_all()?;
        let disk = match self.read(name) {
            Ok(s) => Some(s),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        if disk.as_ref().map(|s| &s.hash) != Some(&base.hash) {
            return Ok(Save::Conflict { mine, disk });
        }
        if mine.hash == base.hash {
            return Ok(Save::Unchanged);
        }
        tmp.as_file()
            .set_permissions(fs::metadata(&path)?.permissions())?;
        tmp.persist(path)?;
        self.entries.insert(
            name.into(),
            Entry {
                hash: Some(mine.hash.clone()),
                note: Some(parse(&mine.text)),
            },
        );
        self.names = super::resolve::Names::build(&self.entries);
        // A cache error after rename must never invite a second application of the edit.
        let _ = self.persist();
        Ok(Save::Saved(mine))
    }

    pub fn watch(&self) -> notify::Result<Changes> {
        let (tx, rx) = mpsc::channel();
        let mut watcher = RecommendedWatcher::new(
            move |event: notify::Result<Event>| {
                if !matches!(&event,Ok(e) if matches!(e.kind,EventKind::Access(_))) {
                    let _ = tx.send(event);
                }
            },
            Config::default().with_follow_symlinks(false),
        )?;
        watcher.watch(&self.root, RecursiveMode::Recursive)?;
        Ok(Changes {
            _watcher: watcher,
            rx,
            root: self.root.clone(),
        })
    }
}

pub struct Changes {
    _watcher: RecommendedWatcher,
    rx: Receiver<notify::Result<Event>>,
    root: PathBuf,
}

impl Changes {
    /// Batch bursts, including the two halves of an editor's atomic rename.
    pub fn wait(&self, vault: &mut Vault, timeout: Duration) -> io::Result<Vec<String>> {
        if self.root != vault.root {
            return Err(invalid());
        }
        let mut deadline = Instant::now() + timeout;
        let mut dirty = BTreeSet::new();
        let mut rescan = false;
        loop {
            match self
                .rx
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                Ok(Ok(e)) if !e.need_rescan() && !e.paths.is_empty() => dirty.extend(e.paths),
                Ok(_) => rescan = true,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(io::Error::other("watcher stopped"))
                }
                Err(RecvTimeoutError::Timeout) => break,
            }
            deadline = deadline.min(Instant::now() + Duration::from_millis(55));
            if Instant::now() >= deadline {
                break;
            }
        }
        if rescan {
            vault.refresh()
        } else if dirty.is_empty() {
            Ok(vec![])
        } else {
            vault.reconcile(Some(&dirty))
        }
    }
}
