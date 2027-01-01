//! Canvases, mini apps, sheets, media and what chats produce.

use super::*;

#[tauri::command]
pub fn chat_media_models(app: AppHandle) -> Result<crate::chat::media::MediaModels, String> {
    Ok(crate::chat::media::models(&config_dir(&app)?))
}

/// Chooses the image and video models; an empty value goes back to the default. The voice models
/// are chosen apart (`chat_set_voice_models`), so saving one does not fix the other's default.
#[tauri::command]
pub fn chat_set_media_models(
    app: AppHandle,
    image_model: Option<String>,
    change_image: bool,
    video_model: Option<String>,
) -> Result<crate::chat::media::MediaModels, String> {
    let dir = config_dir(&app)?;
    crate::chat::providers::update(&dir, |file| {
        // An unrelated edit must not restore a choice invalidated by a server change.
        if change_image {
            file.choose_image_model(image_model);
        }
        // Without `media-extra` the field is not shown; a stored choice is left for a build that has it.
        if cfg!(feature = "media-extra") {
            file.video_model = video_model.filter(|m| !m.trim().is_empty());
        }
    })?;
    Ok(crate::chat::media::models(&dir))
}

/// Chooses which provider model transcribes and which one reads aloud; an empty value goes back to
/// the default.
#[tauri::command]
pub(crate) fn chat_set_voice_models(
    app: AppHandle,
    speech_model: Option<String>,
    voice_model: Option<String>,
) -> Result<crate::chat::media::MediaModels, String> {
    let dir = config_dir(&app)?;
    crate::chat::providers::update(&dir, |file| {
        file.speech_model = speech_model.filter(|m| !m.trim().is_empty());
        file.voice_model = voice_model.filter(|m| !m.trim().is_empty());
    })?;
    Ok(crate::chat::media::models(&dir))
}

/// The local image server's address (AUTOMATIC1111 API); empty to remove it.
#[tauri::command]
pub async fn chat_set_image_server(
    app: AppHandle,
    url: Option<String>,
) -> Result<crate::chat::media::MediaModels, String> {
    let dir = config_dir(&app)?;
    let url = url
        .map(|u| u.trim().trim_end_matches('/').to_string())
        .filter(|u| !u.is_empty());
    if let Some(u) = &url {
        if !(u.starts_with("http://") || u.starts_with("https://")) {
            return Err("Give the server's address, like http://127.0.0.1:7860.".into());
        }
        let probe = crate::chat::egress::receipt::Operation::ImageProbe;
        probe.check(&dir, u)?;
        // A quick check that something answers there.
        let ok = (probe.pass(&dir))
            .client(u, std::time::Duration::from_secs(8))?
            .get(format!("{u}/sdapi/v1/sd-models"))
            .send()
            .await;
        if !ok.is_ok_and(|r| r.status().is_success()) {
            return Err(format!("No AUTOMATIC1111-style image server answered at {u} (Stable Diffusion WebUI needs --api)."));
        }
    }
    crate::chat::providers::update(&dir, |file| file.set_image_server(url))?;
    Ok(crate::chat::media::models(&dir))
}

/// Reads an uploaded workbook (base64) into CSV text per sheet.
#[tauri::command]
pub async fn chat_read_spreadsheet(
    state: State<'_, ChatState>,
    data: String,
) -> Result<Vec<(String, String, Option<String>)>, String> {
    use base64::Engine as _;
    let readers = state.part();
    tokio::task::spawn_blocking(move || {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data.as_bytes())
            .map_err(|e| e.to_string())?;
        if bytes.len() > 30 * 1024 * 1024 {
            return Err("That workbook is too large.".into());
        }
        crate::chat::sheets::read_workbook(&readers, &bytes).map_err(String::from)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The value of every formula of a sheet, as the window shows it now (name and rows of each of
/// its sheets). It is calculated in a process of its own, with a limit of time.
#[tauri::command]
pub(crate) async fn chat_calculate_sheet(
    sheets: Vec<(String, Vec<Vec<String>>)>,
) -> Result<crate::chat::sheets::SheetValues, String> {
    tokio::task::spawn_blocking(move || crate::chat::sheets::values(&sheets))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn chat_get_canvas(app: AppHandle, id: String) -> Result<crate::chat::canvas::Canvas, String> {
    crate::chat::canvas::load(&config_dir(&app)?, &id).map_err(String::from)
}

/// Saves the user's edit as a new version.
#[tauri::command]
pub fn chat_save_canvas(
    app: AppHandle,
    id: String,
    title: Option<String>,
    content: String,
) -> Result<crate::chat::canvas::Canvas, String> {
    let dir = config_dir(&app)?;
    let existing = crate::chat::canvas::load(&dir, &id)?;
    crate::chat::canvas::write(
        &dir,
        &existing.conversation_id,
        Some(&id),
        title.as_deref(),
        &content,
        "user",
    )
    .map_err(String::from)
}

/// Makes an earlier version current again as a new version by the user (the panel's "Undo" and
/// "Restore this version"); every version is kept.
#[tauri::command]
pub fn chat_restore_canvas(
    app: AppHandle,
    id: String,
    version: usize,
) -> Result<crate::chat::canvas::Canvas, String> {
    crate::chat::canvas::restore(&config_dir(&app)?, &id, version, "user").map_err(String::from)
}

/// Opens an app canvas in a window of its own (LibreChat's artifact in a new window), or brings
/// its window forward when it is open already.
#[tauri::command]
pub async fn chat_open_app_window(app: AppHandle, id: String) -> Result<(), String> {
    use crate::chat::canvas::window;
    use tauri::Manager as _;
    let dir = config_dir(&app)?;
    let canvas = crate::chat::canvas::load(&dir, &id)?;
    if canvas.kind != "app" {
        return Err("Only apps open in a window of their own.".into());
    }
    let (label, page) =
        window::window_page(&dir, &canvas.id, canvas.content()).map_err(String::from)?;
    let closing = app.state::<crate::app_windows::Closing>();
    let _opening = closing.opening.lock().await;
    // A window just closed and still saving stays; one on its way out is waited for.
    if let Some(mut gone) = closing.reopen(&label) {
        let _ = tokio::time::timeout(crate::app_windows::LIMIT, gone.changed()).await;
    }
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.show();
        let _ = window.unminimize();
        crate::app_windows::changed(&app);
        return window.set_focus().map_err(|e| e.to_string());
    }
    let window = tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::App(page.into()))
        .title(if canvas.title.is_empty() {
            "App".to_string()
        } else {
            canvas.title.clone()
        })
        .inner_size(1000.0, 760.0)
        .min_inner_size(360.0, 300.0)
        .build()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    {
        crate::pointer_lock::install(&window);
        crate::app_windows::close_when_crashed(&window);
    }
    let closed = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            crate::app_windows::close(&closed);
        }
    });
    crate::app_windows::changed(&app);
    Ok(())
}

/// Whether app `id` is on screen in a window of its own, so that a card does not start a second
/// copy. One being opened is waited for; one just closed no longer counts.
#[tauri::command]
pub(crate) async fn chat_app_window_open(app: AppHandle, id: String) -> bool {
    use tauri::Manager as _;
    let Some(label) = crate::chat::canvas::window::window_label(&id) else {
        return false;
    };
    let closing = app.state::<crate::app_windows::Closing>();
    let _opening = closing.opening.lock().await;
    app.get_webview_window(&label).is_some() && !closing.is_closing(&label)
}

/// Returns once the window of app `id` has written what it was closing with, so a copy loaded
/// next does not start without it.
#[tauri::command]
pub async fn chat_app_window_settled(app: AppHandle, id: String) -> Result<(), String> {
    use tauri::Manager as _;
    if let Some(label) = crate::chat::canvas::window::window_label(&id) {
        app.state::<crate::app_windows::Closing>()
            .settled(&label)
            .await;
    }
    Ok(())
}

/// Takes what a copy of a mini app holds in its `localStorage` (change `app-storage`); `id` is
/// the app whose frame the window made.
#[tauri::command]
pub async fn chat_app_storage_save(
    app: AppHandle,
    id: String,
    copy: String,
    revision: u64,
    sequence: u64,
    values: std::collections::BTreeMap<String, String>,
) -> Result<crate::chat::canvas::storage::SaveOutcome, String> {
    save_storage(&app, id, copy, revision, sequence, values).await
}

/// The page of an app's window says everything its app sent is written, so the window the
/// person closed may go.
// IPC: own permission
#[tauri::command]
pub fn chat_app_window_saved(app: AppHandle, window: tauri::WebviewWindow) {
    use tauri::Manager as _;
    app.state::<crate::app_windows::Closing>()
        .saved(window.label());
}

/// The same for an app's own window, which says nothing about which app it is: its label does.
// IPC: own permission
#[tauri::command]
pub async fn chat_app_window_save(
    app: AppHandle,
    window: tauri::WebviewWindow,
    copy: String,
    revision: u64,
    sequence: u64,
    values: std::collections::BTreeMap<String, String>,
) -> Result<crate::chat::canvas::storage::SaveOutcome, String> {
    let id = crate::chat::canvas::window::window_app(window.label())
        .ok_or("This window shows no app.")?;
    save_storage(&app, id, copy, revision, sequence, values).await
}

/// What apps of temporary chats keep, in memory only.
fn app_memory(app: &AppHandle) -> std::sync::Arc<crate::chat::canvas::storage::Memory> {
    app.state::<ChatState>().part()
}

async fn save_storage(
    app: &AppHandle,
    id: String,
    copy: String,
    revision: u64,
    sequence: u64,
    values: std::collections::BTreeMap<String, String>,
) -> Result<crate::chat::canvas::storage::SaveOutcome, String> {
    use crate::chat::canvas::storage;
    let (dir, memory) = (config_dir(app)?, app_memory(app));
    tokio::task::spawn_blocking(move || {
        storage::save(&dir, &memory, &id, &copy, revision, sequence, values)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

/// How many characters a mini app keeps.
#[tauri::command]
pub async fn chat_app_storage_size(app: AppHandle, id: String) -> Result<usize, String> {
    let (dir, memory) = (config_dir(&app)?, app_memory(&app));
    tokio::task::spawn_blocking(move || crate::chat::canvas::storage::size(&dir, &memory, &id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

/// Clears what a mini app keeps, after the person confirmed it.
#[tauri::command]
pub async fn chat_app_storage_clear(app: AppHandle, id: String) -> Result<(), String> {
    let (dir, memory) = (config_dir(&app)?, app_memory(&app));
    tokio::task::spawn_blocking(move || crate::chat::canvas::storage::clear(&dir, &memory, &id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

/// What a chat made (canvases, apps, images, files), or with no id, what every chat made.
#[tauri::command]
pub async fn chat_outputs(
    app: AppHandle,
    conversation_id: Option<String>,
) -> Result<Vec<crate::chat::outputs::Output>, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || match conversation_id {
        Some(id) => crate::chat::outputs::for_conversation(&dir, &id),
        None => crate::chat::outputs::all(&dir),
    })
    .await
    .map_err(|e| e.to_string())
}

/// Saves a copy of a file from a chat's workspace where the user picks.
#[tauri::command]
pub async fn chat_save_output(
    app: AppHandle,
    conversation_id: String,
    path: String,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = config_dir(&app)?;
    let ws = crate::chat::sandbox::workspace(&dir, &conversation_id)?;
    let file = ws.join(&path);
    let (Ok(root), Ok(real)) = (ws.canonicalize(), file.canonicalize()) else {
        return Err("No such file.".into());
    };
    if !real.starts_with(&root) {
        return Err("No such file.".into());
    }
    let bytes = crate::chat::at_rest::read(&real).map_err(|e| e.to_string())?;
    let name = real
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(target) =
        crate::support::dialogs::save_file(&app, app.dialog().file().set_file_name(&name)).await?
    else {
        return Ok(false);
    };
    std::fs::write(target.into_path().map_err(|e| e.to_string())?, bytes)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// The video as Ogg Theora (base64), which the Linux media player can decode with only its base
/// plugins, for systems without H.264 or WebM support. Converted once and kept beside the clip
/// (in a hidden folder, out of Outputs).
#[tauri::command]
pub async fn chat_playable_video(
    app: AppHandle,
    conversation_id: String,
    path: String,
) -> Result<String, String> {
    use base64::Engine as _;
    let workspace = crate::chat::sandbox::Workspace::open(&config_dir(&app)?, &conversation_id)?;
    let ogv = tokio::task::spawn_blocking(move || playable(&workspace, &path, theora))
        .await
        .map_err(|e| e.to_string())??;
    Ok(base64::engine::general_purpose::STANDARD.encode(ogv))
}

/// The copy of the video at `path` this window can play, made with `convert` the first time.
fn playable(
    workspace: &crate::chat::sandbox::Workspace,
    path: &str,
    convert: impl FnOnce(&[u8]) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let copy = format!(".playable/{}.ogv", path.replace(['/', '\\'], "_"));
    if let Ok(ogv) = workspace.read(&copy) {
        return Ok(ogv);
    }
    let bytes = workspace.read(path).map_err(|_| "No such file.")?;
    if bytes.len() > 200 * 1024 * 1024 {
        return Err("The video is too large to convert here.".into());
    }
    let ogv = convert(&bytes)?;
    // It plays all the same when the copy cannot be kept.
    if let Err(e) = workspace.save(&copy, &ogv) {
        log::info!("a converted video was not kept: {e}");
    }
    Ok(ogv)
}

/// Converts a video to Ogg Theora with FFmpeg, in a folder of its own.
fn theora(video: &[u8]) -> Result<Vec<u8>, String> {
    let scratch = tempfile::Builder::new()
        .prefix("cortex-play-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let (from, to) = (scratch.path().join("in"), scratch.path().join("out.ogv"));
    std::fs::write(&from, video).map_err(|e| e.to_string())?;
    let out = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-i"])
        .arg(&from)
        .args([
            "-c:v",
            "libtheora",
            "-q:v",
            "7",
            "-c:a",
            "libvorbis",
            "-q:a",
            "4",
        ])
        .arg(&to)
        .output();
    match out {
        Ok(o) if o.status.success() => std::fs::read(&to).map_err(|e| e.to_string()),
        Ok(o) => Err(format!(
            "The video could not be converted: {}",
            String::from_utf8_lossy(&o.stderr)
                .lines()
                .last()
                .unwrap_or_default()
        )),
        Err(_) => Err("ffmpeg is not installed.".to_string()),
    }
}

/// A still from a video (JPEG, base64), for when the window cannot play it itself.
#[tauri::command]
pub async fn chat_video_poster(
    app: AppHandle,
    conversation_id: String,
    path: String,
) -> Result<String, String> {
    use base64::Engine as _;
    let real = workspace_file(&app, &conversation_id, &path)?;
    let bytes = crate::chat::at_rest::read(&real).map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        let tmp =
            std::env::temp_dir().join(format!("cortex-poster-{}", uuid::Uuid::new_v4().simple()));
        std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
        let out = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-ss", "1", "-i"])
            .arg(&tmp)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale=960:-2",
                "-q:v",
                "4",
                "-f",
                "image2",
                "-c:v",
                "mjpeg",
                "pipe:1",
            ])
            .output();
        let _ = std::fs::remove_file(&tmp);
        let out = out.map_err(|_| "ffmpeg is not installed.".to_string())?;
        if out.stdout.is_empty() {
            return Err("No still could be taken.".into());
        }
        Ok(base64::engine::general_purpose::STANDARD.encode(out.stdout))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Every canvas, newest change first, to add one to a chat as context.
#[tauri::command]
pub fn chat_list_canvases(app: AppHandle) -> Result<Vec<CanvasEntry>, String> {
    Ok(crate::chat::canvas::list_all(&config_dir(&app)?)
        .into_iter()
        .map(|c| CanvasEntry {
            id: c.id,
            title: c.title,
            kind: c.kind,
            conversation_id: c.conversation_id,
        })
        .collect())
}

/// Every artifact a person makes, newest change first: the Library's Artifacts gallery. With
/// `skills`, the skills too, for its Skills filter (R8.25).
#[tauri::command]
pub async fn chat_gallery(
    app: AppHandle,
    skills: Option<bool>,
) -> Result<Vec<crate::chat::gallery::GalleryItem>, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        if skills.unwrap_or(false) {
            crate::chat::gallery::list_with_skills(&dir)
        } else {
            crate::chat::gallery::list(&dir)
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Local metadata only. Opening content must still use the artifact's current access rules.
#[tauri::command]
pub(crate) async fn list_run_outputs(
    app: AppHandle,
    agent: String,
    task: String,
    run: String,
    expected: Option<(cortex_artifacts::Uuid7, cortex_artifacts::Uuid7)>,
) -> Result<crate::chat::run_results::history::RoutineResults, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        crate::chat::run_results::history::lookup(&dir, &agent, &task, &run, expected)
    })
    .await
    .map_err(|e| e.to_string())
}

/// The visible agent chats' recorded invocations, without loading gallery previews.
#[tauri::command]
pub(crate) async fn list_agent_run_outputs(
    app: AppHandle,
    agent: String,
    chats: Vec<String>,
) -> Result<Vec<crate::chat::run_results::history::RoutineResults>, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        crate::chat::run_results::history::for_chats(&dir, &agent, &chats)
    })
    .await
    .map_err(|e| e.to_string())
}

/// What the gallery's miniatures of artifacts `ids` are drawn from: the start of each source,
/// read in memory (nothing is written). At most a screen or two of cards per call.
#[tauri::command]
pub(crate) async fn chat_gallery_previews(
    app: AppHandle,
    ids: Vec<String>,
) -> Result<Vec<crate::chat::gallery::PreviewSource>, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::gallery::preview_sources(&dir, &ids))
        .await
        .map_err(|e| e.to_string())
}

/// Records that the artifact panel opened an artifact, for the gallery's "Opened 2 h ago".
#[tauri::command]
pub(crate) async fn chat_artifact_opened(app: AppHandle, id: String) -> Result<(), String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::gallery::mark_opened(&dir, &id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

/// Sets which models may read an artifact (R5.10): its menu in the panel or the gallery.
#[tauri::command]
pub(crate) async fn chat_set_artifact_classification(
    app: AppHandle,
    id: String,
    classification: cortex_artifacts::Classification,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        crate::chat::gallery::set_classification(&dir, &id, classification)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

/// A mini app asks for text through the host bridge (R5.10): Rápido only, under the app's
/// classification, once the person allowed it.
#[tauri::command]
pub(crate) async fn chat_app_model(
    app: AppHandle,
    id: String,
    text: String,
    max_tokens: Option<u64>,
) -> Result<crate::chat::canvas::app_model::AppAnswer, String> {
    use crate::chat::canvas::app_model;
    let dir = config_dir(&app)?;
    let calls = app.state::<ChatState>().part::<app_model::AppCalls>();
    app_model::ask(
        &dir,
        &app_model::Installed(&dir),
        &calls,
        &id,
        &text,
        max_tokens,
    )
    .await
    .map_err(String::from)
}

/// The person allowed a mini app to use a model, or the Ligação `connection:<server>` (R6.10),
/// for its current version.
#[tauri::command]
pub(crate) fn chat_app_grant(
    app: AppHandle,
    id: String,
    capability: Option<String>,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    match capability.as_deref() {
        None | Some("model") => crate::chat::canvas::app_model::grant(&dir, &id),
        Some(other) => match other.strip_prefix("connection:") {
            Some(server) => crate::chat::canvas::app_connections::grant(&dir, &id, server),
            None => Err(crate::chat::error::ChatError::Invalid(format!(
                "`{other}` is not a capability an app can be given."
            ))),
        },
    }
    .map_err(String::from)
}

/// Deletes an artifact with every version, after the person confirmed it in the gallery.
#[tauri::command]
pub async fn chat_delete_artifact(app: AppHandle, id: String) -> Result<(), String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::gallery::delete(&dir, &id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

/// Imports a Word, PowerPoint or Excel file the person picked or dropped (base64) as a new
/// artifact, of chat `chat_id` when given; a file the import does not read is refused, not an
/// error.
#[tauri::command]
pub(crate) async fn chat_import_office(
    app: AppHandle,
    state: State<'_, ChatState>,
    name: String,
    data: String,
    chat_id: Option<String>,
    project_id: Option<String>,
) -> Result<crate::chat::office_import::ImportOutcome, String> {
    use base64::Engine as _;
    let readers = state.part();
    let dir = config_dir(&app)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        let owner = crate::chat::canvas::Owner::of(chat_id.as_deref(), project_id.as_deref());
        crate::chat::office_import::import(&readers, &dir, &name, bytes, owner)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(String::from)
}

/// Creates a document or presentation from a built-in template, written by the window in the
/// person's language, in project `project_id` when one is given (the Library scoped to it);
/// returns the new artifact's id.
#[tauri::command]
pub(crate) async fn chat_create_from_template(
    app: AppHandle,
    artifact_type: cortex_artifacts::ArtifactType,
    title: String,
    content: String,
    project_id: Option<String>,
) -> Result<String, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || {
        let owner = crate::chat::canvas::Owner::of(None, project_id.as_deref());
        crate::chat::canvas::create_from_template(&dir, owner, artifact_type, &title, &content)
    })
    .await
    .map_err(|e| e.to_string())?
    .map(|c| c.id)
    .map_err(String::from)
}

/// Opens a local dev server's page in Cortex's browser window (the Terminal panel's preview).
#[tauri::command]
pub fn chat_open_preview(app: AppHandle, url: String) -> Result<(), String> {
    let parsed: url::Url = url
        .parse()
        .map_err(|_| "That is not a web address.".to_string())?;
    let local = matches!(
        parsed.host_str(),
        Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
    );
    if !local || !matches!(parsed.scheme(), "http" | "https") {
        return Err("Only pages served on this computer open as a preview.".into());
    }
    crate::inapp_browser::open(&app, &parsed)
}

/// A video attachment as frames and a soundtrack transcript (ffmpeg).
#[tauri::command]
pub async fn chat_read_video<R: tauri::Runtime>(
    app: AppHandle<R>,
    name: String,
    data: String,
    approved: String,
    place: Option<engine::Place>,
) -> Result<crate::chat::video::Digest, String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .map_err(|e| e.to_string())?;
    if bytes.len() > 200 * 1024 * 1024 {
        return Err("Videos can be at most 200 MB.".into());
    }
    let ext = std::path::Path::new(&name)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("mp4");
    // A private temporary file, removed once read.
    let file = format!("cortex-video-{}.{ext}", uuid::Uuid::new_v4().simple());
    let path = std::env::temp_dir().join(file);
    crate::chat::at_rest::write(&path, bytes).map_err(|e| e.to_string())?;
    let dir = config_dir(&app)?;
    let open = engine::speech_stays(&app.state::<ChatState>(), &dir, place).open();
    let reading = crate::chat::video::digest(&dir, &path, &approved);
    let digest = crate::chat::egress::only_while(open, reading).await;
    let _ = std::fs::remove_file(&path);
    digest.map_err(String::from)
}

/// A web page's title, description and preview image, for the hover card on a citation.
#[tauri::command]
pub async fn chat_link_preview(
    app: AppHandle,
    url: String,
) -> Result<crate::chat::preview::Preview, String> {
    crate::chat::preview::get(&config_dir(&app)?, &url)
        .await
        .map_err(String::from)
}

/// Saves a file an app offers through a download link, where the person picks (change
/// `app-downloads`). Returns false when they cancel, or while another of these dialogs is open.
#[tauri::command]
pub async fn chat_app_save_file(
    app: AppHandle,
    name: String,
    data: String,
) -> Result<bool, String> {
    crate::chat::canvas::downloads::save(&app, &name, &data)
        .await
        .map_err(|e| e.to_string())
}

// IPC: own permission
/// [`chat_app_save_file`] for an app's own window.
#[tauri::command]
pub async fn chat_app_window_download(
    app: AppHandle,
    name: String,
    data: String,
) -> Result<bool, String> {
    crate::chat::canvas::downloads::save(&app, &name, &data)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_video_is_converted_once_and_its_copy_stays_in_the_workspace() {
        let base = tempfile::tempdir().unwrap();
        let (data, outside) = (base.path().join("data"), base.path().join("outside"));
        std::fs::create_dir(&outside).unwrap();
        let workspace = crate::chat::sandbox::Workspace::open(&data, "c1").unwrap();
        workspace.save("videos/a.mp4", b"video").unwrap();
        let convert = |video: &[u8]| Ok([video, b" converted"].concat());
        let copy = playable(&workspace, "videos/a.mp4", convert).unwrap();
        assert_eq!(copy, b"video converted");
        let again = playable(&workspace, "videos/a.mp4", |_| panic!("converted already"));
        assert_eq!(again.unwrap(), copy);
        assert!(playable(&workspace, "videos/b.mp4", convert).is_err());

        // Where its folder is a link the video still plays, and nothing is kept.
        let kept = crate::chat::sandbox::workspace(&data, "c1")
            .unwrap()
            .join(".playable");
        std::fs::remove_dir_all(&kept).unwrap();
        std::os::unix::fs::symlink(&outside, &kept).unwrap();
        std::fs::write(outside.join("videos_a.mp4.ogv"), "another").unwrap();
        let copy = playable(&workspace, "videos/a.mp4", convert).unwrap();
        assert_eq!(copy, b"video converted");
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);
        assert_eq!(
            std::fs::read_to_string(outside.join("videos_a.mp4.ogv")).unwrap(),
            "another"
        );
    }
}
