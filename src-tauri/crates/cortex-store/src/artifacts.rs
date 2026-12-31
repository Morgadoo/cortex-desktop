//! The artifact store: every artifact Cortex keeps, each in its own folder with its envelope
//! (`artifact.json`), and every version's files as content-addressed blobs (design of the
//! `artifact-store` change; the format is `cortex-artifacts`).
//!
//! ```text
//! <root>/artifacts/<year>/<id>/artifact.json      the envelope; the one record of versions
//! <root>/artifacts/<year>/<id>/source/…           the head's files, as plain files of the type
//! <root>/blobs/sha256/<2 hex>/<64 hex>            every file and version tree, gzip-compressed,
//!                                                 and each file an artifact was imported from
//! ```
//!
//! Versions only grow and have no cap (decision C3): a save whose files equal the head's adds
//! none, and a blob already present is not written again, whichever artifact it belongs to.
//! A sealed store writes every file through encryption at rest, which seals the app's store
//! (`chat/artifact-store`) whether or not the rest of the data folder is (decision B5:
//! encrypted by default), and it names folders by id only, so no title shows on disk. A plain
//! store writes files as they are (the plain-text copy of a project's artifacts, R4.6, is not a
//! store: see the app's `toolkit/project_folder.rs`). The `source/` files are a view for people: reads always go
//! through the blobs, whose hashes are checked.
//!
//! `<root>/items.json` finds the artifacts Cortex keeps under a name of its own (an agent, the
//! memory list): see [`items`].
//!
//! `<root>/opened.json` says when each artifact was last opened (ids and times only), for the
//! gallery's "Opened 2 h ago"; it is written like the manifests, so sealed in a sealed store.

mod app_data;
mod blobs;
mod items;
mod needed;
mod routine;

pub use app_data::{AppData, APP_DATA};
pub use items::{joined_index, Item, ITEMS_FORMAT_VERSION};
pub use routine::REPORT;

use std::path::{Path, PathBuf};

use cortex_artifacts::{
    Actor, AiGenerated, ArtifactType, Asset, Capabilities, Capability, Change, Classification,
    ContentHash, ContentPath, Envelope, Export, ExportPath, MediaType, NewArtifact, Origin,
    OwnerId, Saved, Slug, Source, SourceKind, SourceRef, StoreKind, Timestamp, Tree, Uuid7,
    Version,
};

use crate::error::StoreError;
use crate::settings_file::{self, Storage};

/// The manifest's file name in every artifact folder.
const MANIFEST: &str = "artifact.json";
/// The file at the store's root that says when each artifact was last opened.
const OPENED: &str = "opened.json";
/// The folders of an artifact that hold the head's files.
const CONTENT_DIRS: [&str; 2] = ["source", "assets"];

/// One file of a version: where it goes in the artifact folder, its type and its bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct ContentFile {
    pub path: ContentPath,
    pub media_type: MediaType,
    pub bytes: Vec<u8>,
}

/// A new artifact: its first version's files, and who made it where.
#[derive(Clone, Debug)]
pub struct Create {
    pub artifact_type: ArtifactType,
    pub title: String,
    /// The entry file; its path is one of `files`. The others become `assets`.
    pub source: Source,
    pub files: Vec<ContentFile>,
    pub author: Actor,
    pub ai_generated: AiGenerated,
    pub origin: Option<Origin>,
    /// Which models may read it (R5.10); the person's default for new artifacts.
    pub classification: Classification,
}

/// A save of an existing artifact: its files as they are now.
#[derive(Clone, Debug)]
pub struct Save {
    pub source: Source,
    pub files: Vec<ContentFile>,
    pub author: Actor,
    pub message: Option<String>,
    /// A new title; a title change alone updates the manifest without adding a version.
    pub title: Option<String>,
}

/// A file an artifact was imported from (a DOCX, a PPTX…), kept unchanged beside its versions.
#[derive(Clone, Debug)]
pub struct Original {
    /// The file's name as the person had it; kept in the sealed manifest only.
    pub name: String,
    pub bytes: Vec<u8>,
}

/// A file made from one version (a DOCX, a PDF) to record in the envelope's `exports`.
#[derive(Clone, Debug)]
pub struct NewExport {
    /// `docx`, `pdf`…
    pub format: Slug,
    /// Where the copy is kept; a fixed name per format, so a sealed store shows no title.
    pub path: ExportPath,
    pub media_type: MediaType,
    pub bytes: Vec<u8>,
    pub tool: Option<String>,
    /// The version that was rendered, which need not be the head by the time it is recorded.
    pub from_version: Uuid7,
}

/// A folder of artifacts and its blobs.
#[derive(Clone, Debug)]
pub struct ArtifactStore {
    root: PathBuf,
    kind: StoreKind,
}

fn invalid(e: impl std::fmt::Display) -> StoreError {
    StoreError::Invalid(e.to_string())
}

fn not_found(id: &Uuid7) -> StoreError {
    StoreError::NotFound {
        kind: "artifact",
        id: id.to_string(),
    }
}

/// `rel` (`/`-separated, already checked) under `base`, joined with the platform's separator.
fn under(base: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .fold(base.to_path_buf(), |p, seg| p.join(seg))
}

/// The tree of `files`, which also checks that no path is given twice.
fn tree_of(files: &[ContentFile]) -> Result<Tree, StoreError> {
    Tree::from_files(files.iter().map(|f| (f.path.as_str(), f.bytes.as_slice()))).map_err(invalid)
}

/// The `assets` entry for every file but the source: what the head holds besides its entry.
fn assets_of(source: &Source, files: &[ContentFile]) -> Option<Vec<Asset>> {
    let assets: Vec<Asset> = files
        .iter()
        .filter(|f| f.path.as_str() != source.path.as_str())
        .map(|f| Asset {
            path: f.path.clone(),
            media_type: f.media_type.clone(),
        })
        .collect();
    (!assets.is_empty()).then_some(assets)
}

impl ArtifactStore {
    /// A store at `root`. Nothing is created until something is saved.
    pub fn open(root: impl Into<PathBuf>, kind: StoreKind) -> Self {
        Self {
            root: root.into(),
            kind,
        }
    }

    /// The app's own store, `<config>/chat/artifact-store`: inside the data folder, so sealed
    /// whenever encryption at rest is on, and laid out as a sealed store either way.
    pub fn local(config_dir: &Path) -> Self {
        Self::open(
            crate::store::chat_dir(config_dir).join("artifact-store"),
            StoreKind::Sealed,
        )
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether files go through encryption at rest.
    fn sealed(&self) -> bool {
        self.kind == StoreKind::Sealed
    }

    fn storage(&self) -> Storage {
        if self.sealed() {
            Storage::Sealed
        } else {
            Storage::Plain
        }
    }

    fn artifacts_dir(&self) -> PathBuf {
        self.root.join("artifacts")
    }

    /// The year folders, in no particular order.
    fn years(&self) -> Vec<PathBuf> {
        std::fs::read_dir(self.artifacts_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect()
    }

    /// The folder of artifact `id`. Every year folder is looked in, so the year the folder was
    /// named after need not be known.
    fn folder(&self, id: &Uuid7) -> Option<PathBuf> {
        let name = id.to_string();
        let suffix = id.last8();
        for year in self.years() {
            match self.kind {
                StoreKind::Sealed => {
                    let dir = year.join(&name);
                    if dir.join(MANIFEST).is_file() {
                        return Some(dir);
                    }
                }
                StoreKind::Plain => {
                    // `<slug>-<last 8 hex>` or just the 8 hex; the manifest confirms the id.
                    for entry in std::fs::read_dir(&year).into_iter().flatten().flatten() {
                        let file_name = entry.file_name().to_string_lossy().into_owned();
                        let candidate =
                            file_name == suffix || file_name.ends_with(&format!("-{suffix}"));
                        if candidate
                            && read_manifest(&entry.path().join(MANIFEST))
                                .is_ok_and(|e| e.id == *id)
                        {
                            return Some(entry.path());
                        }
                    }
                }
            }
        }
        None
    }

    /// Creates an artifact with one version.
    pub fn create(&self, new: Create) -> Result<Envelope, StoreError> {
        self.create_from(new, None, Vec::new(), None)
    }

    /// Creates an artifact with one version from an imported file, keeping the file unchanged.
    ///
    /// The original is no file of a version: a save writes the version's files from the edited
    /// content. It is a blob of its own, named in `provenance.sources` (`file`,
    /// `upload:<name>`, its hash), which a save keeps and [`Self::delete`] sweeps.
    pub fn create_with_original(
        &self,
        new: Create,
        original: Original,
    ) -> Result<Envelope, StoreError> {
        self.create_from(new, Some(original), Vec::new(), None)
    }

    /// Creates an artifact with one version that came from outside material, named in
    /// `provenance.sources` without a kept copy (R8.25: a skill imported from a link or a file).
    pub fn create_with_sources(
        &self,
        new: Create,
        sources: Vec<SourceRef>,
    ) -> Result<Envelope, StoreError> {
        self.create_from(new, None, sources, None)
    }

    /// The original file `envelope` was imported from, read from its blob and checked against
    /// its hash; `None` when it was not imported.
    pub fn original(&self, envelope: &Envelope) -> Result<Option<Vec<u8>>, StoreError> {
        kept_sources(envelope)
            .next()
            .map(|hash| blobs::read(&self.root, hash))
            .transpose()
    }

    fn create_from(
        &self,
        new: Create,
        original: Option<Original>,
        sources: Vec<SourceRef>,
        routine: Option<routine::Publication<'_>>,
    ) -> Result<Envelope, StoreError> {
        let tree = tree_of(&new.files)?;
        let mut envelope = Envelope::new(NewArtifact {
            artifact_type: new.artifact_type,
            title: new.title,
            source: new.source,
            content_hash: tree.hash(),
            created_by: new.author,
            ai_generated: new.ai_generated,
            owner: OwnerId::local_user(),
        });
        envelope.assets = assets_of(&envelope.source, &new.files);
        envelope.provenance.origin = new.origin;
        envelope.classification = new.classification;
        if !sources.is_empty() {
            envelope.provenance.sources = Some(sources);
        }
        let original = original.map(|o| {
            let hash = ContentHash::of(&o.bytes);
            envelope.provenance.sources = Some(vec![SourceRef {
                kind: SourceKind::File,
                reference: format!("upload:{}", o.name),
                hash: Some(hash.clone()),
                retrieved_at: Some(Timestamp::now()),
                source_id: None,
            }]);
            (hash, o.bytes)
        });
        let rel = cortex_artifacts::folder_path(
            self.kind,
            &envelope.title,
            &envelope.id,
            &envelope.created_at,
        );
        let folder = under(&self.artifacts_dir(), &rel);
        let manifest = folder.join(MANIFEST);
        let _one_writer = crate::file_lock::hold(&manifest);
        if let Some(run) = routine {
            run.begin(&mut envelope)?;
        }
        envelope.validate().map_err(invalid)?;
        let _blobs = self.blob_lock();
        self.put_version(&tree, &new.files)?;
        if let Some((hash, bytes)) = &original {
            blobs::put(&self.root, hash, bytes, self.sealed())?;
        }
        write_view(&folder, &new.files, self.sealed())?;
        settings_file::write_json(&manifest, self.storage(), &envelope)?;
        Ok(envelope)
    }

    /// Saves the artifact's files as they are now: a new version when they differ from the
    /// head's, none when they are the same.
    pub fn save(&self, id: &Uuid7, save: Save) -> Result<(Envelope, Saved), StoreError> {
        self.save_from(id, save, None)
    }

    fn save_from(
        &self,
        id: &Uuid7,
        save: Save,
        routine: Option<routine::Publication<'_>>,
    ) -> Result<(Envelope, Saved), StoreError> {
        let folder = self.folder(id).ok_or_else(|| not_found(id))?;
        let manifest = folder.join(MANIFEST);
        let _one_writer = crate::file_lock::hold(&manifest);
        let _blobs = self.blob_lock();
        let mut envelope = read_manifest(&manifest)?;
        let tree = tree_of(&save.files)?;
        if let Some(run) = &routine {
            if run.check(&envelope, id, &tree.hash())? {
                if run.protect(&mut envelope) {
                    settings_file::write_json(&manifest, self.storage(), &envelope)?;
                }
                return Ok((envelope, Saved::Unchanged));
            }
        }
        let retitled = match save.title {
            Some(title) if title != envelope.title => {
                envelope.title = title;
                true
            }
            _ => false,
        };
        let saved = envelope.add_version(Change {
            content_hash: tree.hash(),
            author: save.author,
            message: save.message,
        });
        match saved {
            Saved::Added(_) => {
                envelope.assets = assets_of(&save.source, &save.files);
                envelope.source = save.source;
            }
            Saved::Unchanged if retitled || routine.is_some() => {
                envelope.modified_at = Timestamp::now()
            }
            Saved::Unchanged => return Ok((envelope, saved)),
        }
        if let Some(run) = routine {
            run.bind(&mut envelope);
        }
        envelope.validate().map_err(invalid)?;
        if matches!(saved, Saved::Added(_)) {
            self.put_version(&tree, &save.files)?;
            write_view(&folder, &save.files, self.sealed())?;
        }
        settings_file::write_json(&manifest, self.storage(), &envelope)?;
        Ok((envelope, saved))
    }

    /// Sets which models may read the artifact (R5.10). The manifest changes; the versions do
    /// not, as with a title.
    pub fn set_classification(
        &self,
        id: &Uuid7,
        classification: Classification,
    ) -> Result<Envelope, StoreError> {
        self.rewrite_manifest(id, |e| e.classification = classification)
    }

    /// Sets the artifact's `subtype` (R6.8: a run's report is a `run-report` document). The
    /// manifest changes; the versions do not.
    pub fn set_subtype(&self, id: &Uuid7, subtype: Option<Slug>) -> Result<Envelope, StoreError> {
        self.rewrite_manifest(id, |e| e.subtype = subtype)
    }

    /// Records what an app asks for (`capabilities.requested`). A grant given for an earlier
    /// request stays only for what is still requested.
    pub fn request_capabilities(
        &self,
        id: &Uuid7,
        requested: Vec<Capability>,
    ) -> Result<Envelope, StoreError> {
        self.rewrite_manifest(id, |e| {
            let mut caps = e.capabilities.take().unwrap_or(Capabilities {
                requested: Vec::new(),
                granted: Vec::new(),
                granted_for_version: None,
            });
            caps.granted.retain(|g| requested.contains(g));
            caps.requested = requested;
            if caps.requested.is_empty() && caps.granted.is_empty() {
                e.capabilities = None;
            } else {
                e.capabilities = Some(caps);
            }
        })
    }

    /// Records the person's approval of `capability` for `version` and the later ones, for as
    /// long as the app asks for it (report 09 §11.2). Only a requested capability can be granted.
    ///
    /// All grants start at one version. A later one moves the start of the others to it; for an
    /// earlier one only the new grant stays, so none ever covers a version it was not given to.
    pub fn grant_capability(
        &self,
        id: &Uuid7,
        capability: Capability,
        version: &Uuid7,
    ) -> Result<Envelope, StoreError> {
        self.rewrite_manifest(id, |e| {
            let at = |id: &Uuid7| e.versions.iter().position(|v| v.id == *id);
            let Some(from) = at(version) else {
                return;
            };
            let Some(caps) = e.capabilities.as_mut() else {
                return;
            };
            if !caps.requested.contains(&capability) {
                return;
            }
            let start = caps.granted_for_version.as_ref().and_then(at);
            if start.is_none_or(|start| from < start) {
                caps.granted.clear();
            }
            if !caps.granted.contains(&capability) {
                caps.granted.push(capability);
            }
            caps.granted_for_version = Some(*version);
        })
    }

    /// Reads, changes and writes artifact `id`'s manifest under its writer lock, validated.
    fn rewrite_manifest(
        &self,
        id: &Uuid7,
        change: impl FnOnce(&mut Envelope),
    ) -> Result<Envelope, StoreError> {
        let folder = self.folder(id).ok_or_else(|| not_found(id))?;
        let manifest = folder.join(MANIFEST);
        let _one_writer = crate::file_lock::hold(&manifest);
        let mut envelope = read_manifest(&manifest)?;
        change(&mut envelope);
        envelope.validate().map_err(invalid)?;
        settings_file::write_json(&manifest, self.storage(), &envelope)?;
        Ok(envelope)
    }

    /// Keeps a copy of an export under the artifact's `exports/` and records it in `exports`,
    /// replacing an earlier export at the same path, so exporting again never grows the list.
    /// The record names the version it was made from: a later save leaves it out of date.
    pub fn record_export(&self, id: &Uuid7, export: NewExport) -> Result<Envelope, StoreError> {
        let folder = self.folder(id).ok_or_else(|| not_found(id))?;
        let manifest = folder.join(MANIFEST);
        let _one_writer = crate::file_lock::hold(&manifest);
        let mut envelope = read_manifest(&manifest)?;
        let entry = Export {
            format: export.format,
            path: export.path,
            media_type: export.media_type,
            from_version: export.from_version,
            content_hash: Some(ContentHash::of(&export.bytes)),
            tool: export.tool,
            created: Timestamp::now(),
        };
        let mut exports = envelope.exports.take().unwrap_or_default();
        exports.retain(|e| e.path != entry.path);
        exports.push(entry.clone());
        envelope.exports = Some(exports);
        envelope.validate().map_err(invalid)?;
        blobs::write_atomically(
            &under(&folder, entry.path.as_str()),
            &export.bytes,
            self.sealed(),
        )?;
        settings_file::write_json(&manifest, self.storage(), &envelope)?;
        Ok(envelope)
    }

    /// The kept copy of `export` (one of `envelope.exports`), read and checked against its hash;
    /// `None` when the copy is not on disk. For the plain-text copy of a project's artifacts
    /// (R4.6), which writes exports beside the sources.
    pub fn export_bytes(
        &self,
        envelope: &Envelope,
        export: &Export,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        let folder = self
            .folder(&envelope.id)
            .ok_or_else(|| not_found(&envelope.id))?;
        let path = under(&folder, export.path.as_str());
        let bytes = match crate::at_rest::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(StoreError::read(&path, e)),
        };
        if export
            .content_hash
            .as_ref()
            .is_some_and(|h| *h != ContentHash::of(&bytes))
        {
            return Err(invalid(format!(
                "{}: the export does not match its hash",
                path.display()
            )));
        }
        Ok(Some(bytes))
    }

    /// Removes artifact `id`: its folder (manifest, the head's files, exports) and every blob
    /// of its versions that no other artifact uses, so its content is no longer on the disk.
    /// Only the person's confirmed action calls it (the gallery's Delete); no model tool does.
    ///
    /// Blobs are shared by hash, so the other artifacts' trees are read to keep theirs. When one
    /// of them cannot be read the blobs stay: a blob kept by mistake costs space, one removed by
    /// mistake loses another artifact's content.
    pub fn delete(&self, id: &Uuid7) -> Result<(), StoreError> {
        let folder = self.folder(id).ok_or_else(|| not_found(id))?;
        let manifest = folder.join(MANIFEST);
        let _one_writer = crate::file_lock::hold(&manifest);
        // Held until the sweep ends, as `create` and `save` hold it from their first blob to
        // their manifest: no blob written for a manifest not yet on disk is taken for unused.
        let blob_lock = self.blob_lock();
        let envelope = read_manifest(&manifest)?;
        let mut unused = std::collections::BTreeSet::new();
        for version in &envelope.versions {
            if let Ok(tree) = self.tree(version) {
                unused.extend(tree.files().iter().map(|f| f.hash.clone()));
            }
            unused.insert(version.content_hash.clone());
        }
        unused.extend(kept_sources(&envelope).cloned());
        crate::at_rest::with_stored_bytes(&manifest, &[], |_| std::fs::remove_dir_all(&folder))
            .map_err(|e| StoreError::write(&folder, e))?;
        for other in self.list() {
            for hash in kept_sources(&other) {
                unused.remove(hash);
            }
            for version in &other.versions {
                unused.remove(&version.content_hash);
                match self.tree(version) {
                    Ok(tree) => tree.files().iter().for_each(|f| {
                        unused.remove(&f.hash);
                    }),
                    Err(e) => {
                        log::warn!("blobs of a deleted artifact kept: {e}");
                        return Ok(());
                    }
                }
            }
        }
        for hash in &unused {
            blobs::remove(&self.root, hash);
        }
        drop(blob_lock);
        if let Err(e) = self.forget_opened(id) {
            log::warn!("when a deleted artifact was opened is kept: {e}");
        }
        Ok(())
    }

    fn opened_path(&self) -> PathBuf {
        self.root.join(OPENED)
    }

    /// When each artifact was last opened, by id. A file that cannot be read gives none, logged:
    /// it only feeds a time line, which then says when the artifact was edited.
    pub fn opened(&self) -> std::collections::BTreeMap<String, Timestamp> {
        let path = self.opened_path();
        match crate::at_rest::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                log::warn!("{}: {e}", path.display());
                Default::default()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
            Err(e) => {
                log::warn!("{}: {e}", path.display());
                Default::default()
            }
        }
    }

    /// Records that artifact `id` was opened now.
    pub fn mark_opened(&self, id: &Uuid7) -> Result<(), StoreError> {
        self.folder(id).ok_or_else(|| not_found(id))?;
        self.change_opened(|times| {
            times.insert(id.to_string(), Timestamp::now());
        })
    }

    fn forget_opened(&self, id: &Uuid7) -> Result<(), StoreError> {
        if !self.opened_path().is_file() {
            return Ok(());
        }
        self.change_opened(|times| {
            times.remove(&id.to_string());
        })
    }

    /// Reads, changes and writes `opened.json` under its lock, through the store's own write.
    fn change_opened(
        &self,
        change: impl FnOnce(&mut std::collections::BTreeMap<String, Timestamp>),
    ) -> Result<(), StoreError> {
        let path = self.opened_path();
        let _one_writer = crate::file_lock::hold(&path);
        let mut times = self.opened();
        change(&mut times);
        let json = serde_json::to_vec(&times).map_err(invalid)?;
        blobs::write_atomically(&path, &json, self.sealed())
    }

    /// The whole store's blobs, for a change that writes or removes them (see [`Self::delete`]).
    fn blob_lock(&self) -> crate::file_lock::FileLock {
        crate::file_lock::hold(&self.root.join("blobs"))
    }

    /// The artifact's envelope.
    pub fn load(&self, id: &Uuid7) -> Result<Envelope, StoreError> {
        let folder = self.folder(id).ok_or_else(|| not_found(id))?;
        read_manifest(&folder.join(MANIFEST))
    }

    /// Every artifact whose manifest is valid. A folder whose manifest is not is left out and
    /// logged: it is not an artifact (envelope spec), and one bad folder must not hide the rest.
    pub fn list(&self) -> Vec<Envelope> {
        let mut out = Vec::new();
        for year in self.years() {
            for entry in std::fs::read_dir(&year).into_iter().flatten().flatten() {
                let manifest = entry.path().join(MANIFEST);
                if !manifest.is_file() {
                    continue;
                }
                match read_manifest(&manifest) {
                    Ok(envelope) => out.push(envelope),
                    Err(e) => log::warn!("not listed as an artifact: {e}"),
                }
            }
        }
        out
    }

    /// The manifest of every artifact folder, sorted, without reading any: for a caller that
    /// keeps envelopes between reads and loads each with [`Self::envelope_at`].
    pub fn manifests(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = self
            .years()
            .iter()
            .flat_map(|year| std::fs::read_dir(year).into_iter().flatten().flatten())
            .map(|entry| entry.path().join(MANIFEST))
            .filter(|manifest| manifest.is_file())
            .collect();
        out.sort();
        out
    }

    /// The envelope a manifest from [`Self::manifests`] holds.
    pub fn envelope_at(&self, manifest: &Path) -> Result<Envelope, StoreError> {
        read_manifest(manifest)
    }

    /// The tree of `version`: its files' paths, hashes and sizes, without their content.
    pub fn tree(&self, version: &Version) -> Result<Tree, StoreError> {
        blobs::read_tree(&self.root, &version.content_hash)
    }

    /// Every file of `version`, read from the blobs and checked against their hashes.
    pub fn files(&self, version: &Version) -> Result<Vec<(ContentPath, Vec<u8>)>, StoreError> {
        self.tree(version)?
            .files()
            .iter()
            .map(|f| Ok((f.path.clone(), blobs::read(&self.root, &f.hash)?)))
            .collect()
    }

    /// One file of `version`, read from its blob and checked against its hash; `None` when the
    /// version has no file at `path`.
    pub fn file(&self, version: &Version, path: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.tree(version)?
            .files()
            .iter()
            .find(|f| f.path.as_str() == path)
            .map(|f| blobs::read(&self.root, &f.hash))
            .transpose()
    }

    /// Stores the blobs of a version: each file, then its tree, each only if not there yet.
    fn put_version(&self, tree: &Tree, files: &[ContentFile]) -> Result<(), StoreError> {
        for f in files {
            blobs::put(
                &self.root,
                &ContentHash::of(&f.bytes),
                &f.bytes,
                self.sealed(),
            )?;
        }
        blobs::put(
            &self.root,
            &tree.hash(),
            &tree.canonical_json(),
            self.sealed(),
        )
    }
}

/// The blobs an envelope keeps besides its versions: the files it was imported from.
fn kept_sources(envelope: &Envelope) -> impl Iterator<Item = &ContentHash> {
    envelope
        .provenance
        .sources
        .iter()
        .flatten()
        .filter(|s| s.kind == SourceKind::File)
        .filter_map(|s| s.hash.as_ref())
}

/// Reads and checks a manifest.
fn read_manifest(path: &Path) -> Result<Envelope, StoreError> {
    let text = crate::at_rest::read_to_string(path).map_err(|e| StoreError::read(path, e))?;
    Envelope::from_json(&text).map_err(|e| invalid(format!("{}: {e}", path.display())))
}

/// Writes the head's files under the folder, and removes the ones the head no longer has.
fn write_view(folder: &Path, files: &[ContentFile], sealed: bool) -> Result<(), StoreError> {
    let keep: Vec<PathBuf> = files
        .iter()
        .map(|f| under(folder, f.path.as_str()))
        .collect();
    for dir in CONTENT_DIRS {
        for entry in walkdir::WalkDir::new(folder.join(dir))
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file())
        {
            if !keep.iter().any(|k| k == entry.path()) {
                if sealed {
                    crate::at_rest::remove_file(entry.path())
                        .map_err(|e| StoreError::write(entry.path(), e))?;
                } else {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
    for (f, path) in files.iter().zip(&keep) {
        blobs::write_atomically(path, &f.bytes, sealed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
