//! The code packages that the repositories of Código use, compared on this computer (V1.8).

use super::*;
use crate::chat::packages::{self, PackagesReport};

/// The list of reports that a release carries among its resources. A build from source has none.
const INCLUDED_LIST: &str = "package-list.gz";

/// What is known of the packages of every repository. Reads files only: nothing is asked of any
/// service, and the names of the packages leave nowhere.
#[tauri::command]
pub(crate) async fn chat_packages_report(app: AppHandle) -> Result<PackagesReport, String> {
    let config = config_dir(&app)?;
    let included = app
        .path()
        .resource_dir()
        .ok()
        .map(|dir| dir.join(INCLUDED_LIST))
        .filter(|list| list.is_file());
    // It reads many files, so not on the window's thread.
    tokio::task::spawn_blocking(move || {
        packages::report(&config, included.as_deref(), chrono::Utc::now())
    })
    .await
    .map_err(|e| e.to_string())
}
