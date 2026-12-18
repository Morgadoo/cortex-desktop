//! The short startup test (report 05 §6.2, "Teste de desempenho no primeiro arranque"): the
//! Rápido profile's local model reads about 512 tokens and writes 64, and the speed decides
//! what each profile can run here.
//!
//! The server is reached through `LocalServer`, an address and a key, so the test does not care
//! who runs the model: the managed `llama-server` (put on each device through the graphics
//! card's manager, so the test waits for an answering chat instead of taking its card), a local
//! server the user runs, or a fake one in tests. Only this computer is ever asked: an address that is
//! not a loopback one is refused before any request. The test runs when the person asks for it
//! or turns "Privado" on for the first time, never at app start.

use super::{automatic, Device, Failed, Hardware, Measurement, TestResult, ThisComputer, CPU_ID};
use crate::chat::error::ChatError;
use crate::chat::profiles::Profile;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Loading a model the first time takes most of this; generating 64 tokens, seconds.
const REQUEST_LIMIT: Duration = Duration::from_secs(120);
/// Tokens to generate: llama-bench's tg64.
const GENERATE: u32 = 64;

/// How to reach a ready OpenAI-compatible server.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ServerEndpoint {
    /// Ends in `/v1`: `http://127.0.0.1:8080/v1`.
    pub base_url: String,
    pub key: Option<String>,
    pub model: String,
}

/// A local server the test can run the model on.
pub(crate) trait LocalServer {
    /// Whether `endpoint` can be told which device to use.
    fn picks_device(&self) -> bool;
    /// A ready server, on `device` when it picks devices.
    async fn endpoint(&self, device: &Device) -> Result<ServerEndpoint, ChatError>;
}

/// About 512 tokens of plain prose for the model to read (llama-bench's pp512).
fn prompt() -> String {
    let sentence =
        "The quick brown fox jumps over the lazy dog while the river runs past the old mill. ";
    format!(
        "{}\nSay in one short sentence what this text is about.",
        sentence.repeat(28)
    )
}

fn is_loopback(base_url: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(base_url) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    host.eq_ignore_ascii_case("localhost")
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// Generation and reading speed of one short request: llama-server's own `timings` when it
/// sends them, else the tokens it wrote over the time it took.
pub(crate) async fn measure(endpoint: &ServerEndpoint) -> Result<(f64, Option<f64>), ChatError> {
    if !is_loopback(&endpoint.base_url) {
        return Err(ChatError::Invalid(
            "The startup test only talks to a server on this computer.".into(),
        ));
    }
    let client = crate::support::http::client(REQUEST_LIMIT).map_err(ChatError::Invalid)?;
    let mut request = client
        .post(format!(
            "{}/chat/completions",
            endpoint.base_url.trim_end_matches('/')
        ))
        .json(&serde_json::json!({
            "model": endpoint.model,
            "messages": [{ "role": "user", "content": prompt() }],
            "max_tokens": GENERATE,
            "temperature": 0,
            "stream": false,
        }));
    if let Some(key) = endpoint.key.as_deref().filter(|k| !k.is_empty()) {
        request = request.bearer_auth(key);
    }
    let started = Instant::now();
    let response = request
        .send()
        .await
        .map_err(|e| ChatError::Invalid(format!("The local server did not answer: {e}")))?;
    let status = response.status();
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|e| ChatError::Invalid(format!("The local server's answer was not JSON: {e}")))?;
    let elapsed = started.elapsed().as_secs_f64();
    if !status.is_success() {
        let message = body["error"]["message"]
            .as_str()
            .unwrap_or("no reason given");
        return Err(ChatError::Invalid(format!(
            "The local server refused the test ({status}): {message}"
        )));
    }
    let timings = &body["timings"];
    if let Some(speed) = timings["predicted_per_second"]
        .as_f64()
        .filter(|s| *s > 0.0)
    {
        return Ok((speed, timings["prompt_per_second"].as_f64()));
    }
    let tokens = body["usage"]["completion_tokens"].as_f64().unwrap_or(0.0);
    if tokens <= 0.0 || elapsed <= 0.0 {
        return Err(ChatError::Invalid("The local model wrote nothing.".into()));
    }
    Ok((tokens / elapsed, None))
}

/// What one run of the test found.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Outcome {
    pub measured: Vec<Measurement>,
    pub failed: Vec<Failed>,
}

fn measurement(device: &Device, (speed, prompt): (f64, Option<f64>)) -> Measurement {
    Measurement {
        device_id: device.id.clone(),
        device_name: device.name.clone(),
        driver: device.driver.clone(),
        tokens_per_second: speed,
        prompt_per_second: prompt,
    }
}

/// Runs the test along the chain (design D5): the first device that loads is measured; an
/// integrated card is measured with the processor, so "Automático" can see the gain; a device
/// that fails is recorded and the next one tried. A server that cannot pick a device is measured
/// once, on the device "Automático" would pick.
pub(crate) async fn run<S: LocalServer>(
    server: &S,
    chain: &[Device],
    failed: &[Failed],
) -> Result<Outcome, ChatError> {
    let mut outcome = Outcome::default();
    if !server.picks_device() {
        let device = automatic(chain, failed, None)
            .ok_or_else(|| ChatError::internal("the chain has no processor"))?;
        let speed = measure(&server.endpoint(device).await?).await?;
        outcome.measured.push(measurement(device, speed));
        return Ok(outcome);
    }
    let mut last_error = None;
    for device in chain {
        let known_bad = failed
            .iter()
            .any(|f| f.id == device.id && f.driver == device.driver);
        if known_bad && device.id != CPU_ID {
            continue;
        }
        let measured = async {
            let endpoint = server.endpoint(device).await?;
            measure(&endpoint).await
        }
        .await;
        match measured {
            Ok(speed) => {
                outcome.measured.push(measurement(device, speed));
                if !device.needs_gain {
                    return Ok(outcome);
                }
            }
            Err(e) => {
                log::warn!("startup test on {}: {e}", device.name);
                outcome.failed.push(Failed {
                    id: device.id.clone(),
                    driver: device.driver.clone(),
                });
                last_error = Some(e);
            }
        }
    }
    match (outcome.measured.is_empty(), last_error) {
        (true, Some(e)) => Err(e),
        _ => Ok(outcome),
    }
}

/// The managed `llama-server` (R5.2) with a built-in model: can be put on any device. Each one
/// is a load request to the graphics card's manager (R5.5) in the chat model's slot.
pub(crate) struct SidecarServer<'a> {
    pub gpu: &'a crate::chat::local_models::gpu::GpuMemory,
    pub sidecar: &'static crate::chat::local_models::sidecar::Sidecar,
    pub hardware: &'a Hardware,
    pub binary: PathBuf,
    pub model_dir: PathBuf,
    pub model: String,
}

impl LocalServer for SidecarServer<'_> {
    fn picks_device(&self) -> bool {
        true
    }

    async fn endpoint(&self, device: &Device) -> Result<ServerEndpoint, ChatError> {
        use crate::chat::local_models::gpu::{Placement, Wanted};
        let wanted = super::card(self.hardware, device).map_or(Wanted::Processor, Wanted::Card);
        let on_card = wanted != Wanted::Processor;
        let sidecar = self.sidecar;
        let loaded = crate::chat::local_models::server::serve(
            self.gpu,
            sidecar,
            move || sidecar.shutdown(),
            &self.binary,
            &self.model_dir,
            &self.model,
            wanted,
            crate::chat::local_models::chat_context(
                self.model_dir.parent().unwrap_or(&self.model_dir),
            ),
        )
        .await?;
        if on_card && loaded.placement == Placement::Cpu {
            // Measuring the processor here would be put down to the card.
            return Err(ChatError::Invalid(
                "The graphics card had no room for the test model.".into(),
            ));
        }
        let served = loaded.value;
        Ok(ServerEndpoint {
            base_url: format!("http://127.0.0.1:{}/v1", served.port),
            key: Some(served.key),
            model: self.model.clone(),
        })
    }
}

/// A server already set up: a local provider (Ollama, llama.cpp, LM Studio) or, with
/// `local-models`, the candle endpoint. It chooses its own device.
pub(crate) struct ConfiguredServer(pub ServerEndpoint);

impl LocalServer for ConfiguredServer {
    fn picks_device(&self) -> bool {
        false
    }

    async fn endpoint(&self, _device: &Device) -> Result<ServerEndpoint, ChatError> {
        Ok(self.0.clone())
    }
}

/// candle's endpoint for built-in `model`, where no llama-server is on this computer.
#[cfg(feature = "local-models")]
async fn candle_server(model: &str) -> Result<ConfiguredServer, ChatError> {
    let port = crate::chat::local_models::endpoint().await?;
    Ok(ConfiguredServer(ServerEndpoint {
        base_url: format!("http://127.0.0.1:{port}/v1"),
        key: None,
        model: model.to_string(),
    }))
}

/// Without `local-models` a built-in model runs only on llama-server, which is not here.
#[cfg(not(feature = "local-models"))]
async fn candle_server(model: &str) -> Result<ConfiguredServer, ChatError> {
    Err(super::super::server::only_on_llama_server(
        model,
        "no llama-server binary is on this computer",
    ))
}

/// The server for the model `reference` (`vendor/model`), as a chat on it would reach it.
async fn configured(config_dir: &Path, reference: &str) -> Result<ConfiguredServer, ChatError> {
    use crate::chat::providers;
    let (vendor, model) = providers::split_reference(reference)
        .ok_or_else(|| ChatError::Invalid(format!("`{reference}` is not a model reference")))?;
    if vendor == crate::chat::local_models::VENDOR {
        return candle_server(model).await;
    }
    let settings = providers::load(config_dir)
        .providers
        .get(vendor)
        .cloned()
        .unwrap_or_default();
    let base = settings
        .base_url
        .filter(|u| !u.trim().is_empty())
        .or_else(|| providers::default_base_url(vendor))
        .unwrap_or_default();
    let base = base.trim().trim_end_matches('/');
    let key = if settings.has_key {
        providers::api_key(vendor).await?
    } else {
        None
    };
    Ok(ConfiguredServer(ServerEndpoint {
        base_url: if base.ends_with("/v1") {
            base.to_string()
        } else {
            format!("{base}/v1")
        },
        key,
        model: model.to_string(),
    }))
}

/// Detects the hardware and builds the screen's view from it and what is stored, remembering
/// the device in use for the next `llama-server` start.
pub(crate) async fn this_computer(
    config_dir: &Path,
    models_root: &Path,
) -> Result<ThisComputer, ChatError> {
    let binary = crate::chat::local_models::runtime::locate(models_root);
    let hardware = super::detect::detect(binary.as_deref()).await;
    let cuda = super::detect::is_cuda(&hardware);
    let stored = remember(models_root, &hardware)?;
    let can_test = crate::chat::profiles::local_choice(config_dir, Profile::Fast)
        .await
        .is_some();
    let mut view = super::view(hardware, cuda, &stored, can_test);
    for p in &mut view.profiles {
        p.installed = p
            .model_id
            .as_deref()
            .is_some_and(|id| crate::chat::local_models::installed_for(models_root, id, p.vision));
    }
    // The model the choice needs: Laya for Laya, harrier for "Rápido (vetores)" (R5.13).
    view.decisor_installed = crate::chat::local_models::installed(
        models_root,
        match view.decisor {
            super::DecisorModel::Vectors => crate::chat::local_models::HARRIER,
            _ => crate::chat::local_models::LAYA,
        },
    );
    Ok(view)
}

/// Keeps the detection for the hardware table, which reads it on every turn with Privado.
fn remember(models_root: &Path, hardware: &Hardware) -> Result<super::Stored, ChatError> {
    let mut stored = super::load(models_root);
    if stored.hardware.as_ref() != Some(hardware) {
        stored.hardware = Some(hardware.clone());
        super::save(models_root, &stored)?;
    }
    Ok(stored)
}

/// What is stored, with a detection: the last one, or a new one when none was ever made (the
/// first use of Privado, or of a profile's download; never at app start).
pub(crate) async fn stored_with_hardware(models_root: &Path) -> super::Stored {
    let stored = super::load(models_root);
    if stored.hardware.is_some() {
        return stored;
    }
    let binary = crate::chat::local_models::runtime::locate(models_root);
    let hardware = super::detect::detect(binary.as_deref()).await;
    remember(models_root, &hardware).unwrap_or_else(|e| {
        log::warn!("the detected hardware could not be saved: {e}");
        super::Stored {
            hardware: Some(hardware),
            ..stored
        }
    })
}

/// Chooses one of the table's models for `profile` on this computer (the advanced setting), or
/// `None` for the recommended one.
pub(crate) async fn set_choice(
    config_dir: &Path,
    models_root: &Path,
    profile: Profile,
    id: Option<String>,
) -> Result<ThisComputer, ChatError> {
    let mut stored = super::load(models_root);
    match id.filter(|i| !i.is_empty()) {
        Some(id) => stored.choices.insert(profile, id),
        None => stored.choices.remove(&profile),
    };
    super::save(models_root, &stored)?;
    this_computer(config_dir, models_root).await
}

/// Saves "Modelo do Decisor" for this computer (R5.11). The next decision follows it.
pub(crate) async fn set_decisor(
    config_dir: &Path,
    models_root: &Path,
    choice: super::DecisorModel,
) -> Result<ThisComputer, ChatError> {
    let mut stored = super::load(models_root);
    stored.decisor = choice;
    super::save(models_root, &stored)?;
    this_computer(config_dir, models_root).await
}

/// Runs the startup test and stores its result; with `only_if_never_run`, does nothing when a
/// result is stored (the first use of "Privado"). `Ok(None)` when nothing ran.
pub(crate) async fn run_test(
    config_dir: &Path,
    models_root: &Path,
    only_if_never_run: bool,
) -> Result<Option<ThisComputer>, ChatError> {
    if only_if_never_run && super::load(models_root).test.is_some() {
        return Ok(None);
    }
    let Some(reference) = crate::chat::profiles::local_choice(config_dir, Profile::Fast).await
    else {
        return Err(ChatError::Invalid(
            "Download a model to run on this computer first, then run the test.".into(),
        ));
    };
    let Some(_running) = crate::chat::local_models::LOCAL_MODELS
        .device_test
        .try_lock()
        .ok()
    else {
        return Err(ChatError::Invalid("The test is already running.".into()));
    };
    let binary = crate::chat::local_models::runtime::locate(models_root);
    let hardware = super::detect::detect(binary.as_deref()).await;
    let chain = super::chain(&hardware, super::detect::is_cuda(&hardware));
    let mut stored = super::load(models_root);
    stored.hardware = Some(hardware.clone());
    let builtin = reference
        .strip_prefix(&format!("{}/", crate::chat::local_models::VENDOR))
        .map(str::to_string);
    let outcome = match (builtin, binary) {
        (Some(id), Some(binary)) => {
            let server = SidecarServer {
                gpu: crate::chat::local_models::gpu(),
                sidecar: &crate::chat::local_models::LOCAL_MODELS.sidecar,
                hardware: &hardware,
                binary,
                model_dir: models_root.join(&id),
                model: id,
            };
            run(&server, &chain, &stored.failed).await
        }
        _ => {
            run(
                &configured(config_dir, &reference).await?,
                &chain,
                &stored.failed,
            )
            .await
        }
    };
    let outcome = match outcome {
        Ok(o) => o,
        Err(e) => {
            // Every device failed: remember it, so "Automático" stops trying them.
            stored
                .failed
                .extend(chain.iter().filter(|d| d.id != CPU_ID).map(|d| Failed {
                    id: d.id.clone(),
                    driver: d.driver.clone(),
                }));
            super::save(models_root, &stored)?;
            return Err(e);
        }
    };
    stored
        .failed
        .retain(|f| !outcome.measured.iter().any(|m| m.device_id == f.id));
    for f in outcome.failed {
        if !stored.failed.contains(&f) {
            stored.failed.push(f);
        }
    }
    let id =
        crate::chat::providers::split_reference(&reference).map_or(reference.as_str(), |r| r.1);
    stored.test = Some(TestResult {
        billions: crate::chat::profiles::size(id),
        model: reference.clone(),
        measured: outcome.measured,
        at: chrono::Utc::now().to_rfc3339(),
    });
    super::save(models_root, &stored)?;
    drop(_running);
    this_computer(config_dir, models_root).await.map(Some)
}

/// Sets the device by hand (`Some(id)`) or back to "Automático" (`None`).
pub(crate) async fn set_device(
    config_dir: &Path,
    models_root: &Path,
    id: Option<String>,
) -> Result<ThisComputer, ChatError> {
    let mut stored = super::load(models_root);
    stored.manual = id.filter(|i| !i.is_empty());
    super::save(models_root, &stored)?;
    this_computer(config_dir, models_root).await
}

#[cfg(test)]
mod tests;
