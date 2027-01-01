//! Commands called as the window calls them: by name, with JSON arguments, over the app's IPC.

use std::path::Path;

use serde_json::Value;
use tauri::ipc::{CallbackFn, Invoke, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime};
use tauri::utils::config::AppDirectoriesOverride;
use tauri::{App, WebviewWindow};

/// A window with no screen, of an app that keeps its settings in `dir` and answers `commands`.
pub(crate) fn window(
    dir: &Path,
    commands: impl Fn(Invoke<MockRuntime>) -> bool + Send + Sync + 'static,
) -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let mut context = mock_context(noop_assets());
    context.config_mut().app.app_directories_override =
        Some(AppDirectoriesOverride::Root(dir.to_path_buf()));
    let app = mock_builder()
        .invoke_handler(commands)
        .build(context)
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    (app, window)
}

/// What the command `name` answers the window.
pub(crate) fn call(
    window: &WebviewWindow<MockRuntime>,
    name: &str,
    arguments: Value,
) -> Result<Value, Value> {
    let origin = if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };
    let request = tauri::webview::InvokeRequest {
        cmd: name.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: origin.parse().unwrap(),
        body: InvokeBody::Json(arguments),
        headers: Default::default(),
        invoke_key: tauri::test::INVOKE_KEY.to_string(),
    };
    get_ipc_response(window, request).map(|answer| answer.deserialize().unwrap())
}
