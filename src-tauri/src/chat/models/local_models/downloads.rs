//! Downloading the built-in models' files and the local runtime: resumed after a cut, checked
//! against a pinned SHA-256, with progress, cancelling and removal.

use super::*;
use crate::chat::error::ChatError;
use crate::chat::profiles::Profile;
use sha2::Digest as _;

// Downloads

pub(super) fn downloads() -> &'static Mutex<Vec<String>> {
    &super::LOCAL_MODELS.downloads
}

pub(super) fn cancelled() -> &'static Mutex<Vec<String>> {
    &super::LOCAL_MODELS.cancelled
}

pub(crate) fn cancel(id: &str) {
    if let Ok(mut c) = cancelled().lock() {
        c.push(id.to_string());
    }
}

fn is_cancelled(id: &str) -> bool {
    cancelled().lock().is_ok_and(|c| c.iter().any(|x| x == id))
}

/// Where a file comes from: its repository at the pinned revision. `CORTEX_MODELS_URL` points at
/// a mirror with the same layout.
pub(super) fn file_url(file: &ModelFile) -> String {
    let base =
        std::env::var("CORTEX_MODELS_URL").unwrap_or_else(|_| "https://huggingface.co".into());
    format!(
        "{}/{}/resolve/{}/{}",
        base.trim_end_matches('/'),
        file.repo,
        file.revision,
        file.path
    )
}

/// The files a download fetches: the model's, and its projector when `vision` asks for it.
pub(super) fn files_to_fetch(e: &'static Entry, vision: bool) -> Vec<&'static ModelFile> {
    let projector = e
        .llama
        .as_ref()
        .and_then(|l| l.projector.as_ref())
        .filter(|_| vision);
    e.files.iter().chain(projector).collect()
}

/// Downloads the model `profile` uses on this computer (the hardware table, R5.4), with the
/// projector for Equilibrado; a model already here gets only what it lacks. The model's id.
pub(crate) async fn download_profile(
    root: &Path,
    profile: Profile,
    progress: impl FnMut(u64, u64),
) -> Result<String, ChatError> {
    let stored = device::probe::stored_with_hardware(root).await;
    let Some(Some(id)) = stored.model_for(profile) else {
        return Err(ChatError::Invalid(NOT_HERE.into()));
    };
    let vision = device::Candidate::of(id, profile).is_some_and(|c| c.vision);
    if installed_for(root, id, vision) {
        return Ok(id.into());
    }
    download_with(root, id, vision, progress).await?;
    Ok(id.into())
}

/// Why a profile has no local model here.
pub(crate) const NOT_HERE: &str = "This profile is not available on this computer: it needs more memory. With Private off, it uses the cloud.";

/// The partial file a download of `dest` writes to; kept when it stops, so the next one resumes.
pub(super) fn part_of(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dest.with_file_name(name)
}

/// The SHA-256 of what a file holds so far, to go on hashing where a resumed download starts.
async fn hash_so_far(path: &Path) -> Result<sha2::Sha256, ChatError> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut hasher = sha2::Sha256::new();
        let mut file = std::fs::File::open(&path)?;
        std::io::copy(&mut file, &mut hasher)?;
        Ok::<_, std::io::Error>(hasher)
    })
    .await
    .map_err(ChatError::internal)?
    .map_err(ChatError::internal)
}

/// Fetches `url` into `dest`, through `<dest>.part`: resumes a part left by an earlier attempt
/// when the server honours ranges, and, when `sha256` is given, refuses (and deletes) a file that
/// does not match it. `on_bytes` hears every byte counted, those resumed included; `stop` is
/// asked between chunks and keeps the part for next time.
pub(super) async fn fetch_verified(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    sha256: Option<&str>,
    mut on_bytes: impl FnMut(u64),
    stop: impl Fn() -> bool,
) -> Result<(), ChatError> {
    use futures::StreamExt as _;
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let part = part_of(dest);
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let response = loop {
        let mut request = client.get(url);
        if have > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={have}-"));
        }
        let response = request
            .send()
            .await
            .map_err(|err| ChatError::Invalid(format!("The download failed: {err}")))?;
        if response.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && have > 0 {
            // The part is as long as the file, or longer: start again from nothing.
            let _ = std::fs::remove_file(&part);
            have = 0;
            continue;
        }
        break response;
    };
    let status = response.status();
    if !status.is_success() {
        return Err(ChatError::Invalid(format!(
            "The server answered {status} for {name}."
        )));
    }
    let resumed = have > 0
        && status == reqwest::StatusCode::PARTIAL_CONTENT
        && response
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .is_none_or(|v| v.starts_with(&format!("bytes {have}-")));
    let (mut out, mut hasher) = if resumed {
        let hasher = hash_so_far(&part).await?;
        on_bytes(have);
        let out = std::fs::OpenOptions::new()
            .append(true)
            .open(&part)
            .map_err(ChatError::internal)?;
        (out, hasher)
    } else {
        // A server that ignores the range sends the whole file: it replaces the part.
        let out = std::fs::File::create(&part).map_err(ChatError::internal)?;
        (out, sha2::Sha256::new())
    };
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if stop() {
            return Err(ChatError::Invalid("Download cancelled.".into()));
        }
        let chunk =
            chunk.map_err(|err| ChatError::Invalid(format!("The download stopped: {err}")))?;
        out.write_all(&chunk).map_err(ChatError::internal)?;
        hasher.update(&chunk);
        on_bytes(chunk.len() as u64);
    }
    out.flush().map_err(ChatError::internal)?;
    drop(out);
    if let Some(expected) = sha256 {
        let got = format!("{:x}", hasher.finalize());
        if !got.eq_ignore_ascii_case(expected) {
            let _ = std::fs::remove_file(&part);
            return Err(ChatError::Invalid(format!(
                "{name} did not match its checksum, so it was deleted. Try the download again."
            )));
        }
    }
    std::fs::rename(&part, dest).map_err(ChatError::internal)
}

/// Downloads a model's files, reporting `(bytes done, bytes in all)` as it goes. A chat model
/// also brings the runtime it runs on, when this copy of Cortex does not include it.
pub(crate) async fn download(
    root: &Path,
    id: &str,
    progress: impl FnMut(u64, u64),
) -> Result<(), ChatError> {
    download_with(root, id, false, progress).await
}

/// As [`download`], with the vision projector when `vision` is set and the model has one.
async fn download_with(
    root: &Path,
    id: &str,
    vision: bool,
    mut progress: impl FnMut(u64, u64),
) -> Result<(), ChatError> {
    let e = entry(id)
        .ok_or_else(|| format!("Unknown model `{id}`."))
        .map_err(ChatError::Invalid)?;
    if !offered(id) {
        return Err(ChatError::Invalid(format!(
            "{} is no longer offered.",
            e.name
        )));
    }
    {
        let mut d = downloads().lock().map_err(ChatError::internal)?;
        if d.iter().any(|x| x == id) {
            return Err(ChatError::Invalid("It is already downloading.".into()));
        }
        d.push(id.to_string());
    }
    let result = async {
        let dir = model_dir(root, id)?;
        std::fs::create_dir_all(&dir).map_err(ChatError::internal)?;
        // Allowed in Privado (it sends nothing of the person's); asked so the rule stays in one place.
        crate::chat::egress::check(
            crate::chat::egress::Purpose::ModelDownload,
            "https://huggingface.co",
        )?;
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(20))
            .user_agent(crate::support::http::USER_AGENT)
            .redirect(crate::chat::egress::redirects(
                crate::chat::egress::Purpose::ModelDownload,
            ))
            .build()
            .map_err(ChatError::internal)?;
        let files = files_to_fetch(e, vision);
        // Sizes first, for one progress bar over all files; pinned ones need no request.
        let mut sizes = Vec::new();
        for f in &files {
            if f.bytes > 0 {
                sizes.push(f.bytes);
                continue;
            }
            let head =
                client.head(file_url(f)).send().await.map_err(|err| {
                    ChatError::Invalid(format!("Hugging Face did not answer: {err}"))
                })?;
            sizes.push(
                head.headers()
                    .get("x-linked-size")
                    .or_else(|| head.headers().get("content-length"))
                    .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
                    .unwrap_or(0),
            );
        }
        let total: u64 = sizes.iter().sum();
        let mut done = 0u64;
        let mut last = std::time::Instant::now();
        for (i, f) in files.iter().enumerate() {
            let target = dir.join(f.name);
            if target.exists()
                && std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0) == sizes[i]
                && sizes[i] > 0
            {
                // An interrupted installation may leave a same-size file without a completion marker.
                let verified = match (e.kind, f.sha256) {
                    (Kind::Speech | Kind::Decision, Some(expected)) => {
                        format!("{:x}", hash_so_far(&target).await?.finalize()) == expected
                    }
                    _ => true,
                };
                if verified {
                    done += sizes[i];
                    progress(done, total);
                    continue;
                }
                std::fs::remove_file(&target).map_err(ChatError::internal)?;
            }
            fetch_verified(
                &client,
                &file_url(f),
                &target,
                f.sha256,
                |n| {
                    done += n;
                    if last.elapsed().as_millis() > 250 {
                        last = std::time::Instant::now();
                        progress(done, total);
                    }
                },
                || is_cancelled(id),
            )
            .await?;
        }
        if matches!(e.kind, Kind::Chat | Kind::Decision) || served_retrieval(e) {
            // The runtime is tried again when the model is first used (and with `local-models`
            // an older model answers on candle without it), so a failure here is not the
            // download's.
            if let Err(err) = runtime::obtain(root).await {
                log::warn!("the local runtime could not be downloaded: {err}");
            }
        }
        if e.kind == Kind::Speech {
            super::speech_cache::remove(id);
        }
        std::fs::write(dir.join(".complete"), b"").map_err(ChatError::internal)?;
        progress(total, total);
        Ok(())
    }
    .await;
    if let Ok(mut d) = downloads().lock() {
        d.retain(|x| x != id);
    }
    if let Ok(mut c) = cancelled().lock() {
        c.retain(|x| x != id);
    }
    result
}

pub(crate) fn remove(root: &Path, id: &str) -> Result<(), ChatError> {
    #[cfg(feature = "local-models")]
    super::candle_chat::unload(id);
    if entry(id).is_some_and(|e| e.kind == Kind::Speech) {
        super::speech_cache::remove(id);
    }
    // A running server holds the file open (on Windows the folder could not be deleted).
    if super::LOCAL_MODELS.sidecar.stop_model(id) {
        super::gpu().release(super::gpu::Owner::Chat);
    }
    if super::LOCAL_MODELS.embed_sidecar.stop_model(id) {
        super::gpu().release(super::gpu::Owner::Embedding);
    }
    if super::LOCAL_MODELS.rerank_sidecar.stop_model(id) {
        super::gpu().release(super::gpu::Owner::Reranker);
    }
    if super::LOCAL_MODELS.decisor_sidecar.stop_model(id) {
        super::gpu().release(super::gpu::Owner::Decisor);
    }
    match std::fs::remove_dir_all(model_dir(root, id)?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(ChatError::Invalid(e.to_string())),
    }
}

#[cfg(test)]
mod tests;
