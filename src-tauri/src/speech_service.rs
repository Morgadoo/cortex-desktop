//! Own the local speech sidecar. Never send credentials to an existing listener on a busy port.
use crate::chat::{
    audio::{self, SttSettings},
    local_models,
};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::Mutex,
};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

#[derive(Default)]
pub(crate) struct Process(Mutex<Option<Child>>);
fn enabled(s: &SttSettings) -> bool {
    s.engine == "builtin" && s.service
}
pub fn login(app: &AppHandle) -> bool {
    crate::settings::get_config_dir(app).is_ok_and(|dir| {
        let s = audio::load(&dir).stt;
        enabled(&s) && s.service_login
    })
}
pub fn configure(app: &AppHandle, old: &SttSettings, new: &SttSettings) -> Result<(), String> {
    if !enabled(old) && !enabled(new) {
        return Ok(());
    }
    stop(app);
    let login = enabled(new) && new.service_login;
    if login != (enabled(old) && old.service_login) {
        let manager = app.autolaunch();
        if login || crate::settings::load_device_settings(app)?.launch_at_startup {
            manager.enable()
        } else {
            manager.disable()
        }
        .map_err(|e| e.to_string())?;
    }
    if login {
        start_background(app.clone())
    }
    Ok(())
}
pub fn start_background(app: AppHandle) {
    std::thread::spawn(move || {
        let _ = start(&app);
    });
}
pub fn stop(app: &AppHandle) {
    if let Some(state) = app.try_state::<Process>() {
        if let Ok(mut guard) = state.0.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}
pub fn start(app: &AppHandle) -> Result<(u16, String), String> {
    let state = app.state::<Process>();
    let mut slot = state.0.lock().map_err(|_| "speech")?;
    let dir = crate::settings::get_config_dir(app)?;
    let s = audio::load(&dir).stt;
    if !enabled(&s) || s.service_port == 0 {
        return Err("speech".into());
    }
    let token = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("speech.token");
    if !slot
        .as_mut()
        .is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    {
        let root = local_models::root().map_err(String::from)?;
        let (id, model) = local_models::list(&root)
            .into_iter()
            .filter(|m| {
                m.kind == local_models::Kind::Speech && (s.model.is_empty() || m.id == s.model)
            })
            .find_map(|m| {
                let path = root
                    .join(&m.id)
                    .join(format!("ggml-{}.bin", m.id.strip_prefix("whisper-")?));
                (path.is_file() || m.installed).then_some((m.id, path))
            })
            .ok_or("ggml")?;
        local_models::speech_weights::prepare(&model).map_err(|e| e.to_string())?;
        let exe = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name(format!("cortex-speech{}", std::env::consts::EXE_SUFFIX));
        std::fs::create_dir_all(token.parent().ok_or("speech")?).map_err(|e| e.to_string())?;
        let mut child = Command::new(exe)
            .arg("--model")
            .arg(model)
            .arg("--id")
            .arg(id)
            .arg("--port")
            .arg(s.service_port.to_string())
            .arg("--idle")
            .arg(s.service_idle.to_string())
            .arg("--token-file")
            .arg(&token)
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut line = String::new();
        if BufReader::new(child.stdout.take().ok_or("speech")?)
            .read_line(&mut line)
            .is_err()
            || line.trim() != "ready"
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("speech".into());
        }
        *slot = Some(child);
    }
    Ok((
        s.service_port,
        std::fs::read_to_string(token).map_err(|e| e.to_string())?,
    ))
}
