//! What the package store gives for one request of a tool (design D4 to D7 of `trusted-packages`):
//! a registry's answer without the versions that are not let in, or a file that was checked.
//!
//! Reading, hashing and filtering are done off the threads that serve the connections.

use std::collections::{HashMap, HashSet};
use std::io::{self, Read as _, Seek as _};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::{Body, Bytes as Part};
use chrono::{DateTime, Utc};
use cortex_packages::answer::{required, Announced, Answer, BadAnswer, LARGEST};
use cortex_packages::checksum::Checksum;
use cortex_packages::files::{FileKey, Files, Kept, NotKept};
use cortex_packages::list::List;
use cortex_packages::request::{crates_config, Asked, AskedFile, Fetch, Refused};
use cortex_packages::rules::{self, malicious, outside, refusal, Bytes, Decision, WAIT};
use cortex_packages::Ecosystem;
use futures::stream::{self, BoxStream};
use futures::StreamExt as _;
use tokio::io::AsyncReadExt as _;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, SemaphorePermit};
use tokio::time::Instant;

use super::choice::{choose, Facts, Source, AWAY, LATELY};
use super::names::Names;
use super::question::{Question, Why};

mod card;
mod needed;
mod shown;
mod visit;
pub(super) use visit::Visit;
use visit::{Had, MISSING};

/// What is read or sent at a time.
const BLOCK: usize = 1 << 18;
/// A command has one answer larger than this in memory at a time: npm's largest has some 80 MB.
const LARGE: usize = 4 << 20;
/// What all commands together read, hash, filter and write at a time, and their large answers.
const WORK: usize = 4;
/// Free space on the disk below which nothing more is kept.
const LEAST_FREE: u64 = 1 << 30;
/// Times that a registry may send on to another address, for one request.
const MOST_REDIRECTS: usize = 3;
/// Where the store gets what it does not have: [`super::fetch`].
///
/// Each call is one request, and the store asks Privado's gate right before it ([`Visit::may_ask`]).
/// Whoever implements this sends with that pass too, as it can wait before it sends, and follows
/// no redirect: the store calls again for each. It also limits the time of a slow registry.
#[async_trait]
pub(super) trait Registry: Send + Sync {
    /// `Err` is [`No::NotThere`], [`No::Failed`] or [`No::CannotAsk`].
    async fn get(&self, fetch: &Fetch, visit: &Visit) -> Result<Got, No>;
}

/// What a registry answered.
pub(super) enum Got {
    /// The bytes as they come. The store reads no more than [`Fetch::most`].
    Parts(Parts),
    /// It is at this address.
    GoOn(String),
}

pub(super) type Parts = BoxStream<'static, io::Result<Part>>;

/// Why a tool gets nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum No {
    /// It is no request for a package.
    NotAsked(Refused),
    HasBody,
    /// The registry has no such package or file.
    NotThere,
    /// It is not let in, in a sentence that names it.
    Refused(String),
    /// It enters only when a person allows it.
    Ask(Question),
    /// Why, after "Cortex could not get it: ". Always the app's own words.
    Failed(&'static str),
    /// Its registry cannot be asked now, so only what is stored is served.
    CannotAsk(&'static str),
}

impl From<Refused> for No {
    fn from(why: Refused) -> Self {
        Self::NotAsked(why)
    }
}

impl From<BadAnswer> for No {
    fn from(why: BadAnswer) -> Self {
        Self::Failed(match why {
            BadAnswer::TooLarge => "its registry's answer is larger than Cortex reads",
            _ => "its registry's answer was not understood",
        })
    }
}

/// The error itself, which can name a folder of the person, is only for the log.
fn cut_off(why: io::Error) -> No {
    log::warn!("a registry's answer ended early: {why}");
    No::Failed("the connection to its registry ended early")
}

const NOT_KEPT: No = No::Failed("its file was not kept");
const FULL: No = No::Failed("the package store is full, or the disk nearly is");

fn not_kept(why: NotKept) -> No {
    match why {
        NotKept::TooLarge => No::Failed("its file is larger than Cortex takes in"),
        NotKept::Full => FULL,
        why => on_disk(why),
    }
}

fn on_disk(why: impl std::fmt::Display) -> No {
    log::warn!("the package store could not use its folder: {why}");
    No::Failed("it could not be kept on this computer, whose disk may be full")
}

/// What a tool gets.
pub(super) struct Served {
    pub(super) kind: &'static str,
    pub(super) size: u64,
    pub(super) body: Body,
}

impl Served {
    /// `room` is given back once all of it was taken.
    fn text(text: Vec<u8>, kind: &'static str, room: Option<OwnedSemaphorePermit>) -> Self {
        let size = text.len() as u64;
        let parts = stream::unfold((Part::from(text), room), |(mut rest, room)| async {
            let part = rest.split_to(rest.len().min(BLOCK));
            (!part.is_empty()).then_some((Ok::<_, io::Error>(part), (rest, room)))
        });
        let body = Body::from_stream(parts);
        Self { kind, size, body }
    }

    /// Read as the tool takes it, so a slow one holds no thread.
    fn file(file: std::fs::File, size: u64) -> Self {
        let file = tokio::fs::File::from_std(file);
        let parts = stream::try_unfold(file, |mut file| async {
            let mut part = Vec::with_capacity(BLOCK);
            file.read_buf(&mut part).await?;
            Ok::<_, io::Error>((!part.is_empty()).then(|| (Part::from(part), file)))
        });
        Self {
            kind: "application/octet-stream",
            size,
            body: Body::from_stream(parts),
        }
    }
}

/// A file, and when its package was first published.
type Found = (Announced, Option<DateTime<Utc>>);

/// What a registry answered about a package.
struct Known {
    ecosystem: Ecosystem,
    name: String,
    bytes: Vec<u8>,
    /// Its places in memory, when it is large.
    room: Option<Room>,
    at: DateTime<Utc>,
    from: Source,
}

/// The command's own place for a large answer, and one of all commands.
type Room = (OwnedSemaphorePermit, OwnedSemaphorePermit);

/// Says to work on a thread of its own that nobody waits for it any more.
struct Left(Arc<AtomicBool>);

impl Drop for Left {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub(super) struct Store {
    files: Files,
    list: List,
    registry: Box<dyn Registry>,
    /// When a host could not be reached, and when an address was asked again for a version.
    noted: Mutex<HashMap<String, Instant>>,
    /// By project.
    names: Mutex<HashMap<String, Names>>,
    work: Arc<Semaphore>,
    large: Arc<Semaphore>,
    least_free: u64,
}

impl Store {
    pub(super) fn new(files: Files, list: List, registry: Box<dyn Registry>) -> Arc<Self> {
        Arc::new(Self {
            files,
            list,
            registry,
            noted: Mutex::default(),
            names: Mutex::default(),
            work: Arc::new(Semaphore::new(WORK)),
            large: Arc::new(Semaphore::new(WORK)),
            least_free: LEAST_FREE,
        })
    }

    pub(super) async fn serve(self: &Arc<Self>, asked: Asked, visit: &Visit) -> Result<Served, No> {
        let about = match &asked {
            Asked::CratesConfig => String::new(),
            Asked::Metadata { name, .. } => name.clone(),
            Asked::File(file) => format!("{} {}", file.name, file.version),
        };
        let served = match asked {
            Asked::CratesConfig => {
                let config = crates_config().into_bytes();
                Ok(Served::text(config, "application/json", None))
            }
            Asked::Metadata { ecosystem, name } => self.metadata(ecosystem, name, visit).await,
            Asked::File(asked) => self.file(asked, visit).await,
        };
        match &served {
            Err(No::Refused(why)) => visit.add(vec![why.clone()], true),
            // Here the cards of task 4.5 ask.
            Err(No::Ask(question)) => visit.ask(question.clone()),
            Err(No::Failed(why)) => {
                let about = outside(&about);
                let sentence = format!("Cortex could not get {about}: {why}.");
                visit.add(vec![sentence], true);
            }
            Err(No::CannotAsk(why)) => {
                let about = outside(&about);
                let sentence =
                    format!("Cortex could not get {about}: {why}, and it is not stored.");
                visit.add(vec![sentence], true);
            }
            _ => {}
        }
        served
    }

    /// Asks the registry, and again at each address it sends on to.
    async fn get(&self, mut fetch: Fetch, visit: &Visit) -> Result<Parts, No> {
        for _ in 0..=MOST_REDIRECTS {
            visit.may_ask(&fetch.address).map_err(No::CannotAsk)?;
            let host = host_of(&fetch.address).to_owned();
            if self.since(&host).is_some() {
                return Err(No::CannotAsk(AWAY));
            }
            match self.registry.get(&fetch, visit).await {
                Ok(Got::Parts(parts)) => return Ok(parts),
                Ok(Got::GoOn(address)) => {
                    let on = fetch.gone_on_to(address);
                    fetch = on.ok_or(No::Failed("its registry sent on to something else"))?;
                }
                Err(why) => {
                    if why == No::CannotAsk(AWAY) {
                        self.note(host);
                    }
                    return Err(why);
                }
            }
        }
        Err(No::Failed("its registry sent on too many times"))
    }

    /// Since `what` was noted, when that is not long ago.
    fn since(&self, what: &str) -> Option<Duration> {
        let noted = self.noted.lock().unwrap_or_else(PoisonError::into_inner);
        let since = noted.get(what).map(Instant::elapsed);
        since.filter(|since| *since < LATELY)
    }

    fn note(&self, what: String) {
        let mut noted = self.noted.lock().unwrap_or_else(PoisonError::into_inner);
        noted.retain(|_, at| at.elapsed() < LATELY);
        noted.insert(what, Instant::now());
    }

    /// What the registry says of a package, from where [`choose`] says. `lacks`: the answer that is
    /// kept does not have the version asked for.
    async fn known(
        self: &Arc<Self>,
        (ecosystem, name): (Ecosystem, &str),
        visit: &Visit,
        lacks: bool,
    ) -> Result<Known, No> {
        let kept = |most| {
            let (store, name) = (self.clone(), name.to_owned());
            self.apart(visit, move |_| store.files.answer(ecosystem, &name, most))
        };
        let fetch = Fetch::metadata(ecosystem, name);
        let mut facts = Facts {
            stays: visit.may_ask(&fetch.address).err(),
            away: self.since(host_of(&fetch.address)),
            age: kept(0).await?.map(|(at, _)| Utc::now() - at),
            lacks,
            again: self.since(&fetch.address),
        };
        // Each turn that gives nothing changes a fact for good.
        loop {
            let from = choose(&facts);
            let (found, room) = match from {
                Source::Nowhere(why) => return Err(No::CannotAsk(why)),
                Source::Registry => {
                    if lacks {
                        self.note(fetch.address.clone());
                    }
                    match self.whole((ecosystem, name), fetch.clone(), visit).await {
                        Ok((bytes, room)) => (Some((Utc::now(), bytes)), room),
                        Err(No::CannotAsk(AWAY)) => {
                            facts.away = Some(Duration::ZERO);
                            continue;
                        }
                        Err(No::CannotAsk(why)) => {
                            facts.stays = Some(why);
                            continue;
                        }
                        Err(why) => return Err(why),
                    }
                }
                Source::Kept | Source::Stored(_) => {
                    let (mut found, mut room) = (kept(LARGE).await?, None);
                    if found.as_ref().is_some_and(|(_, b)| b.len() > LARGE) {
                        room = self.room(visit).await;
                        found = kept(LARGEST).await?;
                    }
                    (found, room)
                }
            };
            let Some((at, bytes)) = found else {
                // It is damaged, or went since.
                facts.age = None;
                continue;
            };
            if let Source::Stored(why) = from {
                visit.used_stored(why, at);
            }
            let name = name.to_owned();
            return Ok(Known {
                ecosystem,
                name,
                bytes,
                room,
                at,
                from,
            });
        }
    }

    async fn metadata(
        self: &Arc<Self>,
        ecosystem: Ecosystem,
        name: String,
        visit: &Visit,
    ) -> Result<Served, No> {
        let kind = Fetch::metadata(ecosystem, &name).accept;
        let known = self.known((ecosystem, &name), visit, false).await?;
        let (store, had) = (self.clone(), visit.had(self).await?);
        let project = visit.project.clone();
        // Also when nobody waits any more, it keeps its places until it is done.
        let shown = self.apart(visit, move |_| {
            (store.shown(&known, &had, &project), known.room)
        });
        let (shown, room) = shown.await?;
        let (shown, left_out, left, wanted) = shown?;
        visit.add(left_out, false);
        visit.want(ecosystem, wanted);
        if let Some(left) = left {
            let nothing = left.shown.is_empty().then(|| left.newest.clone());
            visit.leave(left);
            nothing.map_or(Ok(()), |question| Err(No::Ask(question)))?;
        }
        Ok(Served::text(shown, kind, room.map(|(own, _)| own)))
    }

    async fn file(self: &Arc<Self>, asked: AskedFile, visit: &Visit) -> Result<Served, No> {
        // Before anything leaves.
        let reports = malicious(&self.list, asked.ecosystem, &asked.name, &asked.version);
        if let Some(why) = refusal(&reports, Bytes::NotSeen) {
            let why = why.sentence(&asked.name, &asked.version).to_string();
            return Err(No::Refused(why));
        }
        // `npm ci` asks for a file straight away, so what its registry announced is looked up here.
        let (mut found, mut from) = self.announced(&asked, visit, false).await?;
        if found.is_none() && matches!(from, Source::Kept) {
            // It may have been published since.
            (found, from) = self.announced(&asked, visit, true).await?;
        }
        let found = found.ok_or(match from {
            Source::Stored(why) | Source::Nowhere(why) => No::CannotAsk(why),
            Source::Registry | Source::Kept => No::NotThere,
        })?;
        self.judge(&asked, &found, visit, Bytes::NotSeen).await?;
        let checksum = found.0.checksum_of(&asked).ok_or(No::NotThere)?.clone();
        if let Some(served) = self.kept(&asked, &found, &checksum, visit).await? {
            return Ok(served);
        }
        self.receive(&asked, &found, &checksum, visit).await?;
        let served = self.kept(&asked, &found, &checksum, visit).await?;
        served.ok_or(NOT_KEPT)
    }

    /// What the registry announced for the file `asked`, and when its package was first published.
    async fn announced(
        self: &Arc<Self>,
        asked: &AskedFile,
        visit: &Visit,
        lacks: bool,
    ) -> Result<(Option<Found>, Source), No> {
        let of = (asked.ecosystem, asked.name.as_str());
        let known = self.known(of, visit, lacks).await?;
        let (store, asked) = (self.clone(), asked.clone());
        let found = self.apart(visit, move |_| {
            let answer = store.read(&known)?;
            let file = answer.file(&asked).cloned();
            Ok((file.map(|f| (f, answer.first_published())), known.from))
        });
        found.await?
    }

    /// An answer that has just come and is understood is kept for the next time.
    fn read<'k>(&self, known: &'k Known) -> Result<Answer<'k>, No> {
        let (ecosystem, name, bytes) = (known.ecosystem, &known.name, &known.bytes);
        let answer = Answer::read(ecosystem, name, bytes)?;
        if matches!(known.from, Source::Registry) && self.has_room() {
            let kept = self.files.keep_answer(ecosystem, name, bytes, known.at);
            kept.unwrap_or_else(|why| log::warn!("a registry's answer was not kept: {why}"));
        }
        Ok(answer)
    }

    /// The file, when it is here and is what it should be.
    async fn kept(
        self: &Arc<Self>,
        asked: &AskedFile,
        found: &Found,
        checksum: &Checksum,
        visit: &Visit,
    ) -> Result<Option<Served>, No> {
        let (store, key, checksum) = (self.clone(), FileKey::of(asked), checksum.clone());
        let (only_metadata, project) = (asked.only_metadata, visit.project.clone());
        let kept = self.apart(visit, move |is_left| {
            let is_over = || is_left.load(Ordering::Relaxed);
            let kept = store.files.open(&key, &checksum, Utc::now(), &is_over)?;
            let mut wanted = HashSet::new();
            if let (true, Kept::Whole { file, .. }) = (only_metadata, &kept) {
                let (mut file, mut text) = (file, Vec::new());
                file.take(LARGE as u64).read_to_end(&mut text)?;
                file.rewind()?;
                wanted = required(&String::from_utf8_lossy(&text));
                store.names_of(&project, |names| names.bring(Ecosystem::PyPi, &wanted));
            }
            Ok::<_, io::Error>((kept, wanted))
        });
        let (kept, wanted) = kept.await?.map_err(on_disk)?;
        visit.want(Ecosystem::PyPi, wanted);
        match kept {
            Kept::Whole { file, size } => {
                self.judge(asked, found, visit, Bytes::AsAnnounced).await?;
                Ok(Some(Served::file(file, size)))
            }
            Kept::NotAsAnnounced => {
                self.judge(asked, found, visit, Bytes::ChangedSinceFirst)
                    .await?;
                Ok(None)
            }
            Kept::NotHere | Kept::Damaged => Ok(None),
        }
    }

    /// Fetches the file and keeps it when it is the one announced.
    async fn receive(
        self: &Arc<Self>,
        asked: &AskedFile,
        found: &Found,
        checksum: &Checksum,
        visit: &Visit,
    ) -> Result<(), No> {
        let (store, key, checksum) = (self.clone(), FileKey::of(asked), checksum.clone());
        let incoming = self.apart(visit, move |_| match store.has_room() {
            true => store.files.receive(key, checksum, Utc::now()),
            false => Err(NotKept::Full),
        });
        let mut incoming = incoming.await?.map_err(not_kept)?;
        let fetch = Fetch::file(&found.0, asked.only_metadata);
        let mut parts = self.get(fetch, visit).await?;
        while let Some(part) = parts.next().await {
            let (part, store) = (part.map_err(cut_off)?, self.clone());
            let written = self.apart(visit, move |_| match store.has_room() {
                true => incoming.write(&part).map(|()| incoming),
                false => Err(NotKept::Full),
            });
            incoming = written.await?.map_err(not_kept)?;
        }
        let bytes = match self.apart(visit, move |_| incoming.keep()).await? {
            Ok(()) => return Ok(()),
            Err(NotKept::NotAsAnnounced) => Bytes::NotAsAnnounced,
            Err(NotKept::ChangedSinceFirst) => Bytes::ChangedSinceFirst,
            Err(why) => return Err(not_kept(why)),
        };
        self.judge(asked, found, visit, bytes).await?;
        Err(NOT_KEPT)
    }

    /// Whether a file enters the project of the command, in the store's words when it does not.
    async fn judge(
        &self,
        asked: &AskedFile,
        (file, first): &Found,
        visit: &Visit,
        bytes: Bytes,
    ) -> Result<(), No> {
        let (ecosystem, name) = (asked.ecosystem, asked.name.as_str());
        let had = visit.had(self).await?;
        let decision = self.decided((ecosystem, name), (file, *first), &had, bytes);
        if let Decision::Refused(why) = &decision {
            return Err(No::Refused(why.sentence(name, &file.version).to_string()));
        }
        let why = Why::of(&decision, file.published);
        why.map_or(Ok(()), |why| {
            Err(No::Ask(Question {
                project: visit.project.clone(),
                ecosystem,
                name: name.to_owned(),
                version: Some(file.version.clone()),
                why,
            }))
        })
    }

    /// The rules of design D7 for a file whose package was `first` published then, in a project
    /// that already had `had`, which a person's yes counts as.
    fn decided(
        &self,
        (ecosystem, name): (Ecosystem, &str),
        (file, first): (&Announced, Option<DateTime<Utc>>),
        had: &Had,
        bytes: Bytes,
    ) -> Decision {
        rules::decide(&rules::Facts {
            reports: malicious(&self.list, ecosystem, name, &file.version),
            bytes,
            is_locked: had.has((ecosystem, name), file),
            first_published: first,
            published: file.published,
            now: Utc::now(),
            wait: WAIT,
        })
    }

    fn names_of<T>(&self, project: &str, work: impl FnOnce(&mut Names) -> T) -> T {
        let mut names = self.names.lock().unwrap_or_else(PoisonError::into_inner);
        work(names.entry(project.to_owned()).or_default())
    }

    /// Whether a name may be sent to its registry (design D8). What is given back is held until
    /// that says whether the package exists.
    async fn may_name<'v>(
        &self,
        (ecosystem, name): (Ecosystem, &str),
        visit: &'v Visit,
    ) -> Result<Option<SemaphorePermit<'v>>, No> {
        let had = visit.had(self).await?;
        let own = ecosystem.normal(name).unwrap_or_else(|| name.to_owned());
        let own = (ecosystem, own);
        let is_brought = self.names_of(&visit.project, |names| names.is_brought(&own));
        if is_brought || had.committed.names(ecosystem, name) {
            return Ok(None);
        }
        let place = visit.unsure.acquire().await;
        let place = place.map_err(|_| No::CannotAsk(MISSING))?;
        match self.names_of(&visit.project, |names| names.count(own, Instant::now())) {
            true => Ok(Some(place)),
            false => Err(No::Ask(Question {
                project: visit.project.clone(),
                ecosystem,
                name: name.to_owned(),
                version: None,
                why: Why::ManyNames,
            })),
        }
    }

    /// Whether the disk has room for more; unknown is no limit.
    fn has_room(&self) -> bool {
        let disk = rustix::fs::statvfs(self.files.root());
        disk.map_or(true, |disk| {
            disk.f_bavail.saturating_mul(disk.f_frsize) >= self.least_free
        })
    }

    async fn room(&self, visit: &Visit) -> Option<Room> {
        let own = visit.large.clone().acquire_owned().await.ok()?;
        Some((own, self.large.clone().acquire_owned().await.ok()?))
    }

    /// Does `work`, which reads, hashes or writes, where it holds up no connection. It keeps its
    /// places until it ends, and is told when nobody waits for it any more.
    async fn apart<T: Send + 'static>(
        &self,
        visit: &Visit,
        work: impl FnOnce(&AtomicBool) -> T + Send + 'static,
    ) -> Result<T, No> {
        let own = visit.work.clone().acquire_owned().await;
        let places = (own, self.work.clone().acquire_owned().await);
        let left = Left(Arc::default());
        let is_left = left.0.clone();
        let done = tokio::task::spawn_blocking(move || {
            let _places = places;
            work(&is_left)
        });
        done.await
            .map_err(|_| No::Failed("something went wrong in Cortex"))
    }

    /// All of a registry's answer about a package.
    async fn whole(
        &self,
        of: (Ecosystem, &str),
        fetch: Fetch,
        visit: &Visit,
    ) -> Result<(Vec<u8>, Option<Room>), No> {
        let most = fetch.most;
        let place = self.may_name(of, visit).await?;
        let got = self.get(fetch, visit).await;
        match &got {
            Err(No::NotThere) => visit.is_missing(of.1, place),
            _ => drop(place),
        }
        let mut parts = got?;
        let (mut bytes, mut room) = (Vec::new(), None);
        while let Some(part) = parts.next().await {
            let part = part.map_err(cut_off)?;
            let size = bytes.len() + part.len();
            if size as u64 > most {
                return Err(BadAnswer::TooLarge.into());
            }
            if size > LARGE && room.is_none() {
                room = self.room(visit).await;
            }
            bytes.extend_from_slice(&part);
        }
        Ok((bytes, room))
    }
}

fn host_of(address: &str) -> &str {
    address.split('/').nth(2).unwrap_or_default()
}

#[cfg(test)]
mod tests;
