//! Libraries: documents, uploads, folders kept in sync, semantic search, and its self-test.

use super::*;

/// Attachment previews always use the built-in reader, even with a library server configured.
#[tauri::command]
pub async fn chat_read_document(name: String, data: String) -> Result<String, String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .map_err(|e| e.to_string())?;
    if bytes.len() > 50 * 1024 * 1024 {
        return Err("That document is too large.".into());
    }
    let ext = std::path::Path::new(&name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    tokio::task::spawn_blocking(move || {
        let text = if ext == "pdf" {
            // The PDF reader takes a path.
            let tmp = std::env::temp_dir().join(format!(
                "cortex-attachment-{}.pdf",
                uuid::Uuid::new_v4().simple()
            ));
            crate::chat::at_rest::write(&tmp, &bytes).map_err(|e| e.to_string())?;
            let text = crate::chat::libraries::read_text(&tmp);
            let _ = std::fs::remove_file(&tmp);
            text?
        } else if crate::chat::libraries::OFFICE_EXTENSIONS.contains(&ext.as_str()) {
            crate::chat::libraries::office_text(&bytes, &ext)?
        } else if ext == "zip" {
            crate::chat::libraries::zip_text(&bytes, 400_000)?
        } else {
            return Err(
                "Only PDF, Word, PowerPoint and OpenDocument files are read this way.".to_string(),
            );
        };
        if text.trim().is_empty() {
            return Err(if ext == "pdf" {
                "This PDF has no text layer (a scan?). Attach its pages as images instead."
                    .to_string()
            } else {
                "This document has no text.".to_string()
            });
        }
        Ok(text.trim().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn chat_list_libraries(app: AppHandle) -> Result<Vec<crate::chat::libraries::Library>, String> {
    Ok(crate::chat::libraries::list(&config_dir(&app)?))
}

#[tauri::command]
pub fn chat_create_library(
    app: AppHandle,
    name: String,
    description: String,
) -> Result<crate::chat::libraries::Library, String> {
    crate::chat::libraries::create(&config_dir(&app)?, &name, &description).map_err(String::from)
}

#[tauri::command]
pub fn chat_delete_library(app: AppHandle, id: String) -> Result<(), String> {
    crate::chat::libraries::delete(&config_dir(&app)?, &id).map_err(String::from)
}

/// The file picker's title and what it calls the documents it shows, in the interface's language.
fn picker_words(dir: &std::path::Path) -> (String, String) {
    let ui_text = crate::chat::ui_language::shown_text(dir);
    (ui_text("Add documents"), ui_text("Documents"))
}

/// Asks for files and adds each to the library, reporting the ones that could not be read.
#[tauri::command]
pub async fn chat_add_documents(app: AppHandle, id: String) -> Result<Option<AddResult>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dir = config_dir(&app)?;
    let (title, documents) = picker_words(&dir);
    let Some(paths) =
        crate::support::dialogs::pick_files(app.dialog().file().set_title(title).add_filter(
            documents,
            &[
                "pdf", "docx", "pptx", "odt", "odp", "md", "txt", "html", "htm", "csv", "json",
                "yaml", "yml", "xml", "rs", "py", "js", "ts", "go", "java", "c", "cpp", "h", "sql",
                "log", "png", "jpg", "jpeg", "webp", "gif",
            ],
        ))
        .await?
    else {
        return Ok(None);
    };
    let paths = paths.into_iter().filter_map(|p| p.into_path().ok());
    let errors = add_files(&dir, &id, paths.collect()).await?;
    Ok(Some(AddResult {
        library: crate::chat::libraries::load(&dir, &id)?,
        errors,
    }))
}

/// Reads each file into library `id`: what could not be read, and why. A reason that holds for
/// several photos comes first, on its own so that the window translates it, and then their names.
async fn add_files(
    dir: &std::path::Path,
    id: &str,
    paths: Vec<std::path::PathBuf>,
) -> Result<Vec<String>, String> {
    let mut errors: Vec<String> = Vec::new();
    let mut unseen: Vec<(String, Vec<String>)> = Vec::new();
    for path in paths {
        // For each file: a long list may outlast a change of the classification.
        let class = crate::chat::libraries::load(dir, id)?.classification;
        // And again before a request that comes after a wait.
        let open = crate::chat::libraries::open_now(dir, vec![id.to_string()]);
        // Photos and scans of documents: a model that can see reads their text, here when Privado
        // or the classification asks (`image_reader`).
        if let Some(media_type) = crate::chat::libraries::is_image(&path) {
            let name = path
                .file_name()
                .map_or_else(|| "image".into(), |n| n.to_string_lossy().into_owned());
            let read = crate::chat::image_reader::read_text(dir, &path, media_type, class);
            match crate::chat::egress::only_while(open, read).await {
                Ok(text) => {
                    if let Err(e) = crate::chat::libraries::add_text(dir, id, &name, &text) {
                        errors.push(e.to_string());
                    }
                }
                Err(e) if crate::chat::image_reader::refused(&e.to_string()) => {
                    let reason = e.to_string();
                    match unseen.iter_mut().find(|(said, _)| *said == reason) {
                        Some((_, names)) => names.push(name),
                        None => unseen.push((reason, vec![name])),
                    }
                }
                Err(e) => errors.push(format!("{name}: {e}")),
            }
            continue;
        }
        // A Tika or Docling server reads the file when one is set and the file may go there; the
        // built-in readers otherwise.
        let engine = crate::chat::extraction::load(dir);
        if engine.may_read(class) {
            let name = path
                .file_name()
                .map_or_else(|| "document".into(), |n| n.to_string_lossy().into_owned());
            if let Ok(bytes) = std::fs::read(&path) {
                let read = crate::chat::extraction::convert(&engine, &name, bytes);
                match crate::chat::egress::only_while(open, read).await {
                    Ok(text) => {
                        if let Err(e) = crate::chat::libraries::add_text(dir, id, &name, &text) {
                            errors.push(e.to_string());
                        }
                        continue;
                    }
                    Err(e) => log::warn!("{name}: {e}; using the built-in reader"),
                }
            }
        }
        if let Err(e) = tokio::task::spawn_blocking({
            let dir = dir.to_path_buf();
            let id = id.to_string();
            move || crate::chat::libraries::add(&dir, &id, &path)
        })
        .await
        .map_err(|e| e.to_string())?
        {
            errors.push(e.to_string());
        }
    }
    let unseen = unseen.into_iter();
    let unseen = unseen.flat_map(|(reason, names)| [reason, format!("({})", names.join(", "))]);
    Ok(unseen.chain(errors).collect())
}

#[tauri::command]
pub async fn chat_delete_library_folder(
    app: AppHandle,
    id: String,
    folder: String,
) -> Result<crate::chat::libraries::SyncReport, String> {
    let dir = config_dir(&app)?;
    let _alone = app.state::<ChatState>().syncing(&id).await;
    tokio::task::spawn_blocking(move || crate::chat::libraries::remove_folder(&dir, &id, &folder))
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

#[tauri::command]
pub async fn chat_sync_library(
    app: AppHandle,
    id: String,
) -> Result<crate::chat::libraries::SyncReport, String> {
    let dir = config_dir(&app)?;
    let _alone = app.state::<ChatState>().syncing(&id).await;
    let (d, i) = (dir.clone(), id.clone());
    let mut report = tokio::task::spawn_blocking(move || crate::chat::libraries::sync(&d, &i))
        .await
        .map_err(|e| e.to_string())??;
    if !crate::chat::libraries::load(&dir, &id)?
        .connectors
        .is_empty()
    {
        let more = crate::chat::libraries::sync_connectors(
            &dir,
            &id,
            &crate::chat::tools::registry_connectors(&app),
        )
        .await?;
        report.added += more.added;
        report.updated += more.updated;
        report.removed += more.removed;
        report.errors.extend(more.errors);
    }
    Ok(report)
}

/// The connectors a library can mirror documents from.
#[tauri::command]
pub fn chat_library_connectors(
    app: AppHandle,
    id: String,
) -> Result<Vec<LibraryConnector>, String> {
    use crate::tools::registry::Connector as _;
    let library = crate::chat::libraries::load(&config_dir(&app)?, &id)?;
    let mut list: Vec<LibraryConnector> = app
        .state::<crate::tools::registry::ToolRegistry>()
        .connectors()
        .into_iter()
        .map(|c| LibraryConnector {
            mirrored: library.connectors.contains(&c.id().to_string()),
            id: c.id().to_string(),
            name: c.descriptor().display_name,
        })
        .collect();
    list.sort_by_key(|a| a.name.to_lowercase());
    Ok(list)
}

/// Starts or stops mirroring a connector's documents into a library, then syncs it.
#[tauri::command]
pub async fn chat_set_library_connector(
    app: AppHandle,
    id: String,
    connector_id: String,
    on: bool,
) -> Result<crate::chat::libraries::SyncReport, String> {
    let dir = config_dir(&app)?;
    let _alone = app.state::<ChatState>().syncing(&id).await;
    crate::chat::libraries::set_connector(&dir, &id, &connector_id, on)?;
    let report = crate::chat::libraries::sync_connectors(
        &dir,
        &id,
        &crate::chat::tools::registry_connectors(&app),
    )
    .await?;
    if on
        && report.added == 0
        && report.errors.is_empty()
        && !crate::chat::libraries::load(&dir, &id)?
            .documents
            .iter()
            .any(|d| {
                d.source
                    .as_deref()
                    .is_some_and(|s| s.starts_with(&format!("mcp:{connector_id}:")))
            })
    {
        return Err(
            "This connector offers no documents to index (it has tools but no resources).".into(),
        );
    }
    Ok(report)
}

#[tauri::command]
pub fn chat_delete_document(
    app: AppHandle,
    library_id: String,
    document_id: String,
) -> Result<crate::chat::libraries::Library, String> {
    crate::chat::libraries::remove(&config_dir(&app)?, &library_id, &document_id)
        .map_err(String::from)
}

/// Moves a document to another library.
#[tauri::command]
pub fn chat_move_document(
    app: AppHandle,
    library_id: String,
    document_id: String,
    to: String,
) -> Result<(), String> {
    crate::chat::libraries::move_document(&config_dir(&app)?, &library_id, &document_id, &to)
        .map_err(String::from)
}

/// Saves a web page's text into a library.
#[tauri::command]
pub async fn chat_add_web_page(
    app: AppHandle,
    library_id: String,
    url: String,
) -> Result<crate::chat::libraries::Library, String> {
    crate::chat::libraries::add_web_page(&config_dir(&app)?, &library_id, &url)
        .await
        .map_err(String::from)
}

/// Every file and image sent in a chat, newest first.
#[tauri::command]
pub async fn chat_uploads(app: AppHandle) -> Result<Vec<crate::chat::uploads::Upload>, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::uploads::list(&dir))
        .await
        .map_err(|e| e.to_string())
}

/// Takes a file or an image out of a chat's message.
#[tauri::command]
pub fn chat_delete_upload(
    app: AppHandle,
    conversation_id: String,
    message_index: usize,
    kind: String,
    name: String,
) -> Result<(), String> {
    let dir = config_dir(&app)?;
    let mut c = store::load_conversation(&dir, &conversation_id)?;
    crate::chat::uploads::remove(&mut c, message_index, &kind, &name)?;
    store::save_conversation(&dir, &c).map_err(String::from)
}

/// Puts a large attachment in the "Uploads" library (made when missing), for the assistant to
/// search instead of reading it all; returns the document's id.
#[tauri::command]
pub fn chat_upload_to_library(
    app: AppHandle,
    name: String,
    text: String,
) -> Result<String, String> {
    let dir = config_dir(&app)?;
    let library = match crate::chat::libraries::list(&dir)
        .into_iter()
        .find(|l| l.name == "Uploads")
    {
        Some(l) => l,
        None => crate::chat::libraries::create(
            &dir,
            "Uploads",
            "Large files attached in chats, searched instead of sent in full.",
        )?,
    };
    let library = crate::chat::libraries::add_as_written(&dir, &library.id, &name, &text)?;
    let added = library.documents.last().map(|doc| doc.id.clone());
    Ok(added.unwrap_or_default())
}

/// Sets who may read a library (R5.10): a confidential one goes to models on this computer only
/// and never to a vector store elsewhere.
#[tauri::command]
pub fn chat_set_library_classification(
    app: AppHandle,
    id: String,
    classification: cortex_artifacts::Classification,
) -> Result<crate::chat::libraries::Library, String> {
    crate::chat::libraries::set_classification(&config_dir(&app)?, &id, classification)
        .map_err(String::from)
}

/// The indexed text of a library document, for its preview.
#[tauri::command]
pub fn chat_document_text(
    app: AppHandle,
    library_id: String,
    document_id: String,
) -> Result<String, String> {
    crate::chat::libraries::document_text(&config_dir(&app)?, &library_id, &document_id, 200_000)
        .map_err(String::from)
}

#[tauri::command]
pub fn chat_embedding_settings(
    app: AppHandle,
) -> Result<crate::chat::embeddings::EmbeddingSettings, String> {
    Ok(crate::chat::embeddings::load(&config_dir(&app)?))
}

/// Saves semantic-search settings; a key given is stored in the keychain.
#[tauri::command]
pub async fn chat_save_embedding_settings(
    app: AppHandle,
    settings: crate::chat::embeddings::EmbeddingSettings,
    key: Option<String>,
    clear_key: bool,
    rerank_key: Option<String>,
    qdrant_key: Option<String>,
) -> Result<crate::chat::embeddings::EmbeddingSettings, String> {
    let dir = config_dir(&app)?;
    let mut settings = settings;
    let saved = crate::chat::embeddings::load(&dir);
    let secrets = secrets()?;
    // The built-in models take no key.
    let address = |url: &str| {
        let url = url.trim().to_string();
        (!url.is_empty() && url != crate::chat::embeddings::BUILTIN).then_some(url)
    };
    for (name, was, now, (new, clear)) in [
        (
            crate::chat::embeddings::SECRET,
            (&saved.base_url, saved.has_key),
            (&settings.base_url, &mut settings.has_key),
            (key, clear_key),
        ),
        (
            crate::chat::embeddings::RERANK_SECRET,
            (&saved.rerank_url, saved.has_rerank_key),
            (&settings.rerank_url, &mut settings.has_rerank_key),
            (rerank_key, false),
        ),
        (
            crate::chat::embeddings::QDRANT_SECRET,
            (&saved.qdrant_url, saved.has_qdrant_key),
            (&settings.qdrant_url, &mut settings.has_qdrant_key),
            (qdrant_key, false),
        ),
    ] {
        let (was, had) = (address(was.0), was.1);
        let (to, has) = now;
        *has = crate::chat::egress::Key::settle(
            &secrets,
            name,
            (was.as_deref(), had),
            address(to).as_deref(),
            (new.as_deref(), clear),
        )
        .await?;
    }
    crate::chat::embeddings::save(&dir, &settings)?;
    Ok(crate::chat::embeddings::load(&dir))
}

/// Embeds every library passage not embedded yet, so the first search is quick. Returns how many.
#[tauri::command]
pub async fn chat_index_libraries(app: AppHandle) -> Result<usize, String> {
    let dir = config_dir(&app)?;
    let settings = crate::chat::embeddings::load(&dir);
    if !crate::chat::embeddings::ready(&settings) {
        return Err("Turn on search by meaning and choose its model first.".into());
    }
    crate::chat::embeddings::index(&dir, &settings, &[])
        .await
        .map_err(String::from)
}

/// The project's file library, created on first use.
#[tauri::command]
pub fn chat_project_library(
    app: AppHandle,
    project_id: String,
) -> Result<crate::chat::libraries::Library, String> {
    let dir = config_dir(&app)?;
    let lock = app
        .state::<ChatState>()
        .part::<project_ownership::Ownership>();
    let _guard = lock.lock().map_err(|e| e.to_string())?;
    project_library(&dir, &project_id)
}

/// The library of project `project_id`: the one it has, as it is named, or a new one. The caller
/// holds the projects' lock.
fn project_library(
    dir: &std::path::Path,
    project_id: &str,
) -> Result<crate::chat::libraries::Library, String> {
    let mut projects = store::load_projects(dir);
    let project = projects
        .iter_mut()
        .find(|p| p.id == project_id)
        .ok_or("No such project.")?;
    if let Some(id) = &project.library_id {
        // One that cannot be read is not replaced: its files may be confidential.
        if let Some(library) = crate::chat::libraries::find(dir, id)? {
            return Ok(library);
        }
    }
    let ui_text = crate::chat::ui_language::shown_text(dir);
    let library = crate::chat::libraries::create(
        dir,
        &project_library_name(dir, &project.name),
        &ui_text("Files of the project"),
    )?;
    project.library_id = Some(library.id.clone());
    store::save_projects(dir, &projects)?;
    Ok(library)
}

/// The name of a project's new library, in the interface's language.
fn project_library_name(dir: &std::path::Path, project: &str) -> String {
    let ui_text = crate::chat::ui_language::shown_text(dir);
    // Not "{0} files": the catalog has that as a count, whose translations are plural expressions.
    let name = ui_text("Files of the project {0}");
    if name == "Files of the project {0}" {
        // English, or a language without the translation.
        return format!("{project} files");
    }
    name.replace("{0}", project)
}

/// Whether a library has enough headings for the retrieval self-test, and its last result.
#[tauri::command]
pub(crate) async fn chat_library_self_test_status(
    app: AppHandle,
    id: String,
) -> Result<crate::chat::self_test::Status, String> {
    let dir = config_dir(&app)?;
    tokio::task::spawn_blocking(move || crate::chat::self_test::status(&dir, &id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(String::from)
}

/// Runs the retrieval self-test on a library, on this computer, and keeps its numbers.
#[tauri::command]
pub(crate) async fn chat_library_self_test(
    app: AppHandle,
    id: String,
) -> Result<crate::chat::self_test::SelfTest, String> {
    crate::chat::self_test::run(&config_dir(&app)?, &id)
        .await
        .map_err(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ui_language::{remember_shown, untranslated};

    fn with_project(name: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let projects: Vec<Project> =
            serde_json::from_value(serde_json::json!([{ "id": "p", "name": name }])).unwrap();
        store::save_projects(dir.path(), &projects).unwrap();
        dir
    }

    #[test]
    fn the_document_picker_speaks_the_interface_language() {
        let dir = tempfile::tempdir().unwrap();
        for (code, name) in [
            ("", "Documents"),
            ("pt", "Documentos"),
            ("es", "Documentos"),
            ("fr", "Documents"),
            ("de", "Dokumente"),
            ("ar", "المستندات"),
        ] {
            remember_shown(dir.path(), code);
            let (title, documents) = picker_words(dir.path());
            assert_eq!(documents, name, "{code}");
            assert_eq!(title == "Add documents", code.is_empty(), "{code}: {title}");
        }
        for english in ["Add documents", "Documents"] {
            assert_eq!(untranslated(english), Vec::<&str>::new());
        }
    }

    #[test]
    fn a_project_library_is_named_in_the_interface_language() {
        for (code, name) in [
            ("", "Lisbon files"),
            ("en", "Lisbon files"),
            ("it", "Lisbon files"),
            ("pt", "Ficheiros do projeto Lisbon"),
            ("es", "Archivos del proyecto Lisbon"),
            ("fr", "Fichiers du projet Lisbon"),
            ("de", "Dateien des Projekts Lisbon"),
            ("ar", "ملفات المشروع Lisbon"),
        ] {
            let dir = with_project("Lisbon");
            remember_shown(dir.path(), code);
            let library = project_library(dir.path(), "p").unwrap();
            assert_eq!(library.name, name, "{code}");
            let translated = !matches!(code, "" | "en" | "it");
            assert_eq!(
                library.description != "Files of the project",
                translated,
                "{code}"
            );
        }
        for english in ["Files of the project {0}", "Files of the project"] {
            assert_eq!(untranslated(english), Vec::<&str>::new());
        }
    }

    #[test]
    fn a_project_library_that_exists_keeps_its_name() {
        let dir = with_project("Lisbon");
        let made = project_library(dir.path(), "p").unwrap();
        assert_eq!(made.name, "Lisbon files");
        remember_shown(dir.path(), "pt");
        let again = project_library(dir.path(), "p").unwrap();
        assert_eq!((again.id, again.name), (made.id, made.name));
        assert_eq!(crate::chat::libraries::list(dir.path()).len(), 1);
        assert!(project_library(dir.path(), "other").is_err());
    }
    /// The paths a fake server was asked for: it answers as Tika, and as a model that sees.
    type Asked = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

    async fn server() -> (u16, Asked) {
        let asked = Asked::default();
        let seen = asked.clone();
        let app = axum::Router::new().fallback(move |uri: axum::http::Uri| async move {
            seen.lock().unwrap().push(uri.path().to_string());
            if uri.path() == "/tika" {
                return "Read elsewhere".to_string();
            }
            serde_json::json!({
                "id": "1", "object": "chat.completion", "created": 0, "model": "sees",
                "choices": [{ "index": 0, "finish_reason": "stop",
                    "message": { "role": "assistant", "content": "Read elsewhere" } }],
                "usage": { "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 }
            })
            .to_string()
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (port, asked)
    }

    /// Adds `file` to a new library of `class`: what was not read, and the text it keeps.
    async fn added(
        dir: &std::path::Path,
        class: cortex_artifacts::Classification,
        file: &str,
    ) -> (Vec<String>, Option<String>) {
        use crate::chat::libraries;
        let path = dir.join(file);
        std::fs::write(&path, "Read here").unwrap();
        let library = libraries::create(dir, "Papers", "").unwrap();
        libraries::set_classification(dir, &library.id, class).unwrap();
        let errors = add_files(dir, &library.id, vec![path]).await.unwrap();
        let library = libraries::load(dir, &library.id).unwrap();
        let text = library
            .documents
            .first()
            .map(|d| libraries::document_text(dir, &library.id, &d.id, 100).unwrap());
        (errors, text)
    }

    #[tokio::test]
    async fn a_confidential_librarys_documents_are_read_on_this_computer() {
        use cortex_artifacts::Classification::{Confidential, Internal, Restricted};
        let (port, asked) = server().await;
        let dir = tempfile::tempdir().unwrap();
        let tika = |host: &str| {
            let engine = crate::chat::extraction::Extraction {
                engine: "tika".into(),
                url: format!("http://{host}:{port}"),
            };
            crate::chat::extraction::save(dir.path(), &engine).unwrap();
        };
        // The same server, at an address that counts as another machine.
        tika("0.0.0.0");
        for class in [Confidential, Restricted] {
            let (errors, text) = added(dir.path(), class, "pay.txt").await;
            assert_eq!((errors.len(), text.as_deref()), (0, Some("Read here")));
        }
        // One that the readers here cannot read is said, and not sent.
        let (errors, text) = added(dir.path(), Confidential, "scan.pdf").await;
        assert_eq!((errors.len(), text), (1, None));
        assert_eq!(*asked.lock().unwrap(), Vec::<String>::new());

        // Nothing changes for other libraries, nor for a server on this computer.
        let (_, text) = added(dir.path(), Internal, "pay.txt").await;
        assert_eq!(text.as_deref(), Some("Read elsewhere"));
        tika("127.0.0.1");
        let (_, text) = added(dir.path(), Confidential, "pay.txt").await;
        assert_eq!(text.as_deref(), Some("Read elsewhere"));
        assert_eq!(asked.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_confidential_librarys_photos_are_read_on_this_computer() {
        use cortex_artifacts::Classification::{Confidential, Internal};
        let (port, asked) = server().await;
        let dir = tempfile::tempdir().unwrap();
        let mut file = providers::ProvidersFile::default();
        file.set_provider_address("llamacpp", Some(format!("http://0.0.0.0:{port}/v1")));
        file.providers.get_mut("llamacpp").unwrap().enabled = true;
        file.default_model = Some("llamacpp/sees".into());
        providers::save(dir.path(), &file).unwrap();
        let sent = || {
            let asked = asked.lock().unwrap();
            asked.iter().filter(|p| p.ends_with("completions")).count()
        };
        let (errors, _) = added(dir.path(), Confidential, "scan.png").await;
        let why = crate::chat::image_reader::CONFIDENTIAL_NO_EYES;
        assert_eq!(errors, [why, "(scan.png)"]);
        assert_eq!(sent(), 0);
        let (errors, _) = added(dir.path(), Internal, "scan.png").await;
        assert_eq!((errors, sent()), (Vec::new(), 1));
    }
}
