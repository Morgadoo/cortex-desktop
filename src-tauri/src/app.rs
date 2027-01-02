//! Startup: the command-line modes that run without a window, then the Tauri app, its plugins
//! and state, the main window, shortcuts and background services, and what happens at exit.
//!
//! The order of the steps in [`setup`] matters where a comment says so.

use log::{error, info, warn};
use tauri::webview::PageLoadEvent;
use tauri::{App, AppHandle, Emitter, Manager};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::settings::{self, load_device_settings, DeviceSettings};
use crate::tools::{self, registry::ToolRegistry};
use crate::{account, chat, data_folder, main_window, quick_ask, reset, tray, updater, webview};
use cortex_store::data_folder::Prepared;

pub fn run(#[cfg(target_os = "linux")] appimage_dark: Option<bool>) {
    let startup = before_any_window();
    tauri::Builder::default()
        .invoke_handler(|invoke| {
            if crate::app_pages::refuses(invoke.message.webview_ref(), invoke.message.command()) {
                invoke
                    .resolver
                    .reject("Cortex does not answer commands from this page");
                return true;
            }
            let app = invoke.message.webview().app_handle().clone();
            if updater::is_required(&app) {
                invoke.resolver.reject("Update Cortex to continue");
                return true;
            }
            crate::handlers::handler(invoke)
        })
        .manage(crate::app_pages::TopPages::default())
        .manage(crate::app_windows::Closing::default())
        .manage(crate::tray::Asking::default())
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started {
                crate::app_pages::page_started(webview, payload.url());
            }
        })
        // Must be registered before any other plugin: it intercepts a second launch and
        // forwards its arguments to the running instance, which is how Linux and Windows
        // deliver deep links.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Err(e) = main_window::show(app) {
                warn!("failed to show main window on second launch: {e}");
            }
        }))
        .plugin(log_plugin())
        // Mini apps the assistant builds run from here, in a sandboxed frame with their own CSP.
        .register_uri_scheme_protocol("cortexapp", |ctx, request| {
            serve_app_uri(ctx.app_handle(), &request)
        })
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            #[cfg(target_os = "linux")]
            if let Some(dark) = appimage_dark {
                setup_appimage_theme(app, dark)?;
            }
            setup(app, &startup)
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(on_event);
}

/// Keep AppRun's bundled theme, but let Tao change its variant through GtkSettings.
/// With a portal, Tao already reads and watches the desktop preference. Without
/// one, its `set_theme(None)` means light, and WebKit reports the *app's* current
/// variant. Keep the launch preference independent of both for a return to System.
#[cfg(target_os = "linux")]
fn setup_appimage_theme(app: &App, dark: bool) -> tauri::Result<()> {
    use gtk::prelude::GtkSettingsExt;

    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_theme_name(Some("Adwaita"));
        settings.set_gtk_application_prefer_dark_theme(dark);
    }
    if tray::portal_color_scheme().is_none() {
        app.handle().plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("appimage-theme")
                .js_init_script(format!("window.cortexSystemDark = {dark};"))
                .build(),
        )?;
    }
    Ok(())
}

/// What runs before Tauri: the data folder's format, unlocking data, and the command-line
/// modes, which exit. When the app cannot start on its data, nothing after the check runs and
/// `setup` says why.
fn before_any_window() -> data_folder::Startup {
    // Started to calculate a sheet: it opens nothing.
    if let Some(code) = crate::chat::sheets::maybe_run() {
        std::process::exit(code);
    }
    let config_dir = crate::reporting::early_config_dir();
    // First of all: a folder from before v1 is set aside, and newer data is refused before
    // anything opens a file in it. Encrypted data is then unlocked with the keychain's key before
    // anything reads it, and migration steps, which may read it, run last.
    let mut startup = match &config_dir {
        Some(dir) => data_folder::start(dir, crate::chat::at_rest::unlock_at_start),
        None => data_folder::finish(std::path::Path::new(""), Prepared::New, Vec::new()),
    };
    startup.close_folders([&config_dir, &crate::reporting::early_local_data_dir()]);
    if !startup.is_open() {
        return startup;
    }
    // The key that signs the tools the assistant wrote, when there are any.
    if let Some(config_dir) = config_dir {
        crate::chat::script_tools::unlock_signing(&config_dir);
        // Trial copies of the data that a crash or a quit left behind.
        crate::chat::evals::sweep_trials(&config_dir);
        // And the plain copies of files that a program was given.
        crate::chat::sandbox::clear_what_was_left(&config_dir);
    }
    // Command-line modes can run built-in models without ever reaching window setup.
    if let Some(dir) = crate::reporting::early_local_data_dir() {
        chat::local_models::init(&dir);
    }
    let modes: [fn() -> Option<i32>; 5] = [
        // `-p "question"`: answer on standard output and exit, without a window.
        crate::chat::headless::maybe_run,
        // `chat`: a conversation in the terminal, saved to the app's history.
        crate::chat::terminal_chat::maybe_run,
        // `eval <suite>`: run an evaluation suite and print its score.
        crate::chat::evals::maybe_run,
        // `config schema | check | path`.
        crate::chat::config_cli::maybe_run,
        crate::chat::config_cli::startup_check,
    ];
    for mode in modes {
        if let Some(code) = mode() {
            std::process::exit(code);
        }
    }
    startup
}

fn log_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_log::Builder::new()
        .max_file_size(5_000_000)
        .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(3))
        .level(if cfg!(debug_assertions) {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Info
        })
        // Web search parses whole result pages; their parser's debug output is noise.
        .level_for("html5ever", log::LevelFilter::Warn)
        .level_for("selectors", log::LevelFilter::Warn)
        // It logs a service's message as it came; the turn logs it cleaned.
        .level_for(
            "rig_core::providers::openai::wire::chat::finish",
            log::LevelFilter::Off,
        )
        .build()
}

/// `cortexapp://`: files from code runs, and canvases and mini apps.
fn serve_app_uri(
    app: &AppHandle,
    request: &tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let failed = || {
        tauri::http::Response::builder()
            .status(500)
            .body(Vec::new())
            .unwrap_or_default()
    };
    // Mermaid and Marp for the diagram frame, from the app's own embedded files.
    if let Some(name) = request.uri().path().strip_prefix(chat::canvas::LIB_PREFIX) {
        return chat::canvas::serve_library(name, |path| {
            app.asset_resolver()
                .get(path.to_string())
                .map(|asset| asset.bytes)
        });
    }
    // An MCP server's interface (R6.10), kept for the session under its token.
    if let Some(rest) = request.uri().path().strip_prefix(chat::mcp_views::PREFIX) {
        let views = app
            .state::<chat::ChatState>()
            .part::<chat::mcp_views::McpViews>();
        return chat::mcp_views::serve(&views, rest);
    }
    match crate::settings::get_config_dir(app) {
        Ok(dir) => match request.uri().path().strip_prefix("/sandbox/") {
            Some(rest) => chat::sandbox::serve_range(
                &dir,
                rest,
                request.headers().get("range").and_then(|v| v.to_str().ok()),
            ),
            None => {
                let path = request.uri().path();
                let memory = app
                    .state::<chat::ChatState>()
                    .part::<chat::canvas::storage::Memory>();
                chat::canvas::storage::served(&dir, &memory, path, chat::canvas::serve(&dir, path))
            }
        },
        Err(_) => failed(),
    }
}

fn setup(app: &mut App, startup: &data_folder::Startup) -> Result<(), Box<dyn std::error::Error>> {
    app.manage(updater::UpdateState::default());
    app.manage(crate::dictation::Dictation::default());
    app.manage(crate::speech_service::Process::default());
    app.manage(chat::recorder::Recorder::default());
    // First line of every launch: the log appends across sessions, and a bug report is only
    // useful with the version and platform it came from.
    info!(
        "Cortex {} starting on {} {} ({})",
        app.package_info().version,
        std::env::consts::OS,
        std::env::consts::ARCH,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );

    startup.log();
    // Before anything else reads or writes the data folder.
    if !startup.is_open() {
        data_folder::show_blocked(app, startup);
        return Ok(());
    }

    if let Err(message) = reset::apply_pending_reset(app.handle()) {
        report_failed_reset(app, message);
        return Ok(());
    }

    manage_window_state(app);
    // Before anything reads the keychain: chat setup starts the local API in the background, and
    // its key cannot load until the keychain knows where withdrawn credentials are kept.
    match settings::get_config_dir(app.handle()) {
        Ok(config_dir) => tools::auth::set_pending_deletes_dir(config_dir),
        Err(e) => error!("connector secrets will not load: {e}"),
    }
    chat::commands::setup(app);
    handle_deep_links(app);
    set_up_tools(app);

    let settings = load_device_settings(app.handle()).unwrap_or_else(|e| {
        warn!("could not load settings, using defaults: {e}");
        DeviceSettings::default()
    });
    set_launch_at_startup(app, &settings)?;

    main_window::build(app)?;
    confirm_code_folder(app);
    handle_shortcuts(app)?;
    #[cfg(target_os = "macos")]
    {
        crate::unhandled_keys::install();
        app.set_activation_policy(tauri::ActivationPolicy::Regular);
    }
    register_quick_ask_shortcut(app, &settings);
    start_background_services(app.handle())?;
    Ok(())
}

fn confirm_code_folder(app: &App) {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let Some(folder) = chat::code::requested_folder(&args) else {
        return;
    };
    let Ok(config) = settings::get_config_dir(app.handle()) else {
        return;
    };
    let ui_text = chat::ui_language::shown_text(&config);
    let handle = app.handle().clone();
    let account = app.state::<account::ActiveAccount>().get();
    app.dialog()
        .message(format!(
            "{}\n\n{}",
            ui_text("Allow Code chats in this folder to read and change files and run commands?"),
            named(&folder, &ui_text)
        ))
        .buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel)
        .show(move |yes| {
            // The folder that was shown, whatever is there by now: a use of it checks that.
            if yes && account == handle.state::<account::ActiveAccount>().get() {
                if let Err(message) = settings::approve_code_folder(&handle, folder) {
                    handle.dialog().message(message).show(|_| {});
                }
            }
        });
}

/// Where `folder` really is, and what was asked for when that is another path.
fn named(
    folder: &tools::allowed_folder::AllowedFolder,
    ui_text: &dyn Fn(&str) -> String,
) -> String {
    let path = folder.path.display();
    match &folder.chosen {
        None => path.to_string(),
        Some(chosen) => {
            let leads = ui_text("It leads to this folder:");
            format!("{}\n\n{leads}\n{path}", chosen.display())
        }
    }
}

/// A reset asked for at the last quit could not be done: retry at the next launch, or give up.
fn report_failed_reset(app: &App, message: String) {
    error!("local configuration reset failed: {message}");
    let handle = app.handle().clone();
    let config = settings::get_config_dir(&handle).unwrap_or_default();
    let ui_text = chat::ui_language::shown_text(&config);
    // One line: `scripts/ui-strings.mjs` reads the literal for the translation catalog.
    #[rustfmt::skip]
    let what = ui_text("Cortex could not finish the reset. “Retry later” closes Cortex and tries again at the next start. “Cancel reset” opens Cortex without trying again; what was already removed stays removed.");
    let not_cancelled = ui_text("Could not cancel the reset");
    // The reason itself is technical and in English.
    let details = ui_text("Details");
    app.dialog()
        .message(format!("{what}\n\n{details}: {message}"))
        .title(ui_text("Reset failed"))
        .kind(tauri_plugin_dialog::MessageDialogKind::Error)
        .buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancelCustom(
            ui_text("Retry later"),
            ui_text("Cancel reset"),
        ))
        .show(move |retry_later| {
            if retry_later {
                handle.exit(1);
                return;
            }
            match reset::cancel_pending_reset(&handle) {
                Ok(()) => handle.restart(),
                Err(message) => {
                    error!("could not cancel local configuration reset: {message}");
                    let exit_handle = handle.clone();
                    handle
                        .dialog()
                        .message(message)
                        .title(not_cancelled)
                        .kind(tauri_plugin_dialog::MessageDialogKind::Error)
                        .show(move |_| exit_handle.exit(1));
                }
            }
        });
}

/// The state the windows and the account share, and which account the app acts as.
fn manage_window_state(app: &App) {
    app.manage(account::ActiveAccount::default());
    app.manage(tools::approvals::PendingApprovals::default());
    app.manage(tools::ConnectorsChanged::default());
    app.manage(webview::LinkPrompt::default());
    account::seed_local_account(&app.state::<account::ActiveAccount>());
}

/// Links into the app (`cortex://new?prompt=…`): kept until the page takes them, and announced in
/// case it is already open. Other links are ignored.
fn handle_deep_links(app: &App) {
    use tauri_plugin_deep_link::DeepLinkExt;
    app.manage(chat::links::PendingLink::default());
    let open_link = |handle: &AppHandle, link: chat::links::Link| {
        handle.state::<chat::links::PendingLink>().put(link);
        if let Err(e) = main_window::show(handle) {
            warn!("could not show the window for a link: {e}");
        }
        let _ = handle.emit("chat://link", ());
    };
    let handle = app.handle().clone();
    app.deep_link().on_open_url(move |event| {
        for url in event.urls() {
            if let Some(link) = chat::links::parse(&url) {
                open_link(&handle, link);
            } else {
                info!("ignored a link the app does not handle: {}", url.scheme());
            }
        }
    });
    // A link that launched the app.
    if let Ok(Some(urls)) = app.deep_link().get_current() {
        for url in urls {
            if let Some(link) = chat::links::parse(&url) {
                app.state::<chat::links::PendingLink>().put(link);
            }
        }
    }
}

/// The connector registry, its approval gate, and the active account's connectors.
fn set_up_tools(app: &App) {
    let registry = ToolRegistry::new();
    registry.report_failures_to(crate::reporting::approval_failure);
    registry.set_approval_gate(std::sync::Arc::new(
        tools::approvals::InteractiveApprovalGate::new(app.handle().clone()),
    ));
    registry.set_host(std::sync::Arc::new(tools::AccountStateFile::new(
        app.handle().clone(),
    )));
    app.manage(registry);
    app.manage(tools::auth::SecureStorageStatus {
        available: tauri::async_runtime::block_on(tools::auth::secure_storage_available()),
    });
    // Blocks so the registry is populated before any command can read it.
    let account = app.state::<account::ActiveAccount>().get();
    let handle = app.handle().clone();
    tauri::async_runtime::block_on(tools::swap_account(&handle, account));
}

fn set_launch_at_startup(
    app: &App,
    settings: &DeviceSettings,
) -> Result<(), Box<dyn std::error::Error>> {
    app.handle().plugin(tauri_plugin_autostart::init(
        MacosLauncher::LaunchAgent,
        None,
    ))?;
    let autostart = app.autolaunch();
    let speech_login = crate::speech_service::login(app.handle());
    let _ = if settings.launch_at_startup || speech_login {
        autostart.enable()
    } else {
        autostart.disable()
    };
    Ok(())
}

/// What the global shortcuts do: hold-to-dictate, and the one that opens Quick Ask.
fn handle_shortcuts(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let app_handle = app.handle().clone();
    app.handle().plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(move |_app, shortcut, event| {
                let dictation = crate::dictation::is_shortcut(&app_handle, shortcut);
                match event.state() {
                    ShortcutState::Pressed if dictation => crate::dictation::pressed(&app_handle),
                    ShortcutState::Released if dictation => crate::dictation::released(&app_handle),
                    ShortcutState::Pressed => {
                        if let Err(e) = quick_ask::window::show(&app_handle) {
                            error!("could not show search window: {e}");
                        }
                    }
                    ShortcutState::Released => {}
                }
            })
            .build(),
    )?;
    Ok(())
}

/// A shortcut another program already holds only costs the quick-ask key, so it is logged
/// rather than stopping the app from starting.
fn register_quick_ask_shortcut(app: &App, settings: &DeviceSettings) {
    // An empty field means quick ask is off; an unreadable one falls back to the default.
    let shortcut = match crate::settings::quick_ask_shortcut(&settings.search_shortcut) {
        Ok(None) => return,
        Ok(Some(shortcut)) => shortcut,
        Err(_) => Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space),
    };
    if let Err(e) = app.handle().global_shortcut().register(shortcut) {
        warn!("could not register the quick-ask shortcut {shortcut}: {e}");
    }
}

/// What runs alongside the window: dictation, sync, share links, chat platforms, the tray and
/// the update check.
fn start_background_services(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if crate::speech_service::login(app) {
        crate::speech_service::start_background(app.clone());
    }
    crate::dictation::startup(app);
    chat::sync::start(app.clone(), chat::live_runs::live_conversations);
    chat::share::start(app);
    chat::telegram::start(app);
    chat::slack::start(app);
    chat::discord::start(app);
    if let Ok(cache) = app.path().app_cache_dir() {
        let config = crate::settings::get_config_dir(app);
        std::thread::spawn(move || {
            // First: it tells a new profile by its empty cache folder.
            tools::connectors::bash::tidy_caches(&cache);
            tools::connectors::bash::remove_left(&cache);
            if let Ok(config) = config {
                tools::connectors::bash::remove_built(&cache, &config);
            }
        });
    }
    tray::create(app)?;
    updater::startup(app);
    Ok(())
}

fn on_event(app: &AppHandle, event: tauri::RunEvent) {
    #[cfg(target_os = "macos")]
    if matches!(event, tauri::RunEvent::Reopen { .. }) {
        if let Err(e) = main_window::show(app) {
            warn!("failed to show main window on reopen: {e}");
        }
    }
    match &event {
        tauri::RunEvent::ExitRequested {
            code: Some(code),
            api,
            ..
        } => crate::app_windows::before_exit(app, *code, api),
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::Destroyed,
            ..
        } => crate::app_windows::destroyed(app, label),
        _ => {}
    }
    if matches!(event, tauri::RunEvent::Exit) {
        // Background commands from coding sessions end with the app.
        if let Some(state) = app.try_state::<chat::ChatState>() {
            state.part::<chat::terminal::Terminals>().stop_all();
        }
        // So does the local model server.
        chat::local_models::shutdown();
        crate::speech_service::stop(app);
    }
}
