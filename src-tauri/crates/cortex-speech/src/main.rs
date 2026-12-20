//! Standalone speech API.
mod engine;
mod stream;
use axum::{
    extract::{DefaultBodyLimit, Multipart, Request, State, WebSocketUpgrade},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
#[cfg(test)]
use serde_json::Value;
use std::{
    io::{self, Write},
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

type ApiResult<T> = Result<T, StatusCode>;
type Service = Arc<App>;
struct App {
    token: String,
    model: String,
    worker: Mutex<Worker>,
}
struct Worker {
    load: Box<dyn Fn() -> Option<engine::Loaded> + Send>,
    loaded: Option<engine::Loaded>,
    used: Instant,
}
impl Worker {
    fn expire(&mut self, idle: Duration) {
        if !idle.is_zero() && self.used.elapsed() >= idle {
            self.loaded = None;
        }
    }
    fn run(&mut self, audio: &[f32], language: &str, pass: Decode) -> Option<String> {
        if self.loaded.is_none() {
            self.loaded = (self.load)();
        }
        let engine = &mut self.loaded.as_mut()?.engine;
        let result = match pass {
            Decode::Final => engine.finalize(audio, language),
            Decode::Preview => engine.decode(audio, language, true),
            Decode::File => engine.decode(audio, language, false),
        };
        self.used = Instant::now();
        result
    }
}
enum Decode {
    File,
    Preview,
    Final,
}
impl App {
    async fn decode(
        self: &Arc<Self>,
        audio: Vec<f32>,
        language: String,
        pass: Decode,
    ) -> ApiResult<String> {
        let app = self.clone();
        tokio::task::spawn_blocking(move || app.worker.lock().ok()?.run(&audio, &language, pass))
            .await
            .ok()
            .flatten()
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)
    }
}
fn authorized(headers: &axum::http::HeaderMap, token: &str) -> bool {
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let bearer = header("authorization").and_then(|s| s.strip_prefix("Bearer "));
    let protocol = header("sec-websocket-protocol")
        .and_then(|s| s.strip_prefix("speech,"))
        .map(str::trim);
    bearer == Some(token) || protocol == Some(token)
}
async fn auth(State(app): State<Service>, req: Request, next: Next) -> ApiResult<Response> {
    if !authorized(req.headers(), &app.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(req).await)
}
async fn models(State(app): State<Service>) -> Json<serde_json::Value> {
    let service = app.clone();
    let device = tokio::task::spawn_blocking(move || {
        Some(service.worker.lock().ok()?.loaded.as_ref()?.device.clone())
    })
    .await
    .ok()
    .flatten();
    Json(
        json!({"object":"list","data":[{"id":app.model,"object":"model","owned_by":"local","created":0,"device":device}]}),
    )
}
async fn upgrade(State(app): State<Service>, ws: WebSocketUpgrade) -> Response {
    ws.protocols(["speech"])
        .max_message_size(32000)
        .on_upgrade(move |socket| stream::serve(app, socket))
}
fn router(app: Service) -> Router {
    Router::new()
        .route("/v1/models", get(models))
        .route("/v1/audio/transcriptions", post(transcribe))
        .route("/v1/audio/stream", get(upgrade))
        .layer(DefaultBodyLimit::max(26 * 1024 * 1024))
        .route_layer(middleware::from_fn_with_state(app.clone(), auth))
        .route("/healthz", get(|| async { "ok" }))
        .with_state(app)
}
fn wav(bytes: &[u8]) -> Option<Vec<f32>> {
    let mut r = hound::WavReader::new(io::Cursor::new(bytes)).ok()?;
    let spec = r.spec();
    if spec.channels != 1 || spec.sample_rate != 16000 || spec.bits_per_sample != 16 {
        return None;
    }
    r.samples::<i16>()
        .map(|x| x.ok().map(|s| s as f32 / 32768.))
        .collect()
}
async fn transcribe(State(app): State<Service>, mut form: Multipart) -> ApiResult<Response> {
    let bad = StatusCode::BAD_REQUEST;
    let mut audio = None;
    let mut format = "json".to_string();
    let mut language = String::new();
    let mut model = String::new();
    while let Some(field) = form.next_field().await.map_err(|_| bad)? {
        match field.name() {
            Some("file") => audio = wav(&field.bytes().await.map_err(|_| bad)?),
            Some("model") => model = field.text().await.map_err(|_| bad)?,
            Some("language") => language = field.text().await.map_err(|_| bad)?,
            Some("response_format") => format = field.text().await.map_err(|_| bad)?,
            _ => {}
        }
    }
    if model != app.model && model != "whisper-1"
        || !matches!(format.as_str(), "json" | "text" | "verbose_json")
        || language.contains('\0')
    {
        return Err(bad);
    }
    let audio = audio.filter(|v| !v.is_empty()).ok_or(bad)?;
    let duration = audio.len() as f64 / 16000.;
    let text = app.decode(audio, language.clone(), Decode::File).await?;
    Ok(match format.as_str(){
        "text"=>text.into_response(),
        "verbose_json"=>Json(json!({"text":text,"language":language,"duration":duration,"task":"transcribe","segments":[{"id":0,"start":0,"end":duration,"text":text}]})).into_response(),
        _=>Json(json!({"text":text})).into_response()
    })
}
fn credential(path: &Path) -> io::Result<String> {
    use std::fs::OpenOptions;
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.write(true).create_new(true).open(path) {
        Ok(mut f) => write!(
            f,
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        )?,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    validate_credential(path, std::fs::read(path)?)
}
fn validate_credential(path: &Path, bytes: Vec<u8>) -> io::Result<String> {
    String::from_utf8(bytes)
        .ok()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!(
            "Invalid token file '{}': expected exactly 64 hexadecimal characters with no newline. Delete the file to generate a new one on startup.", path.display()
        )))
}
#[tokio::main]
async fn main() -> std::process::ExitCode {
    match run().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let arg = |key: &str| args.windows(2).find(|p| p[0] == key).map(|p| p[1].as_str());
    let host: IpAddr = arg("--host").unwrap_or("127.0.0.1").parse()?;
    if !host.is_loopback() && !args.iter().any(|a| a == "--allow-remote") {
        return Err("non-loopback requires --allow-remote".into());
    }
    let port: u16 = arg("--port").unwrap_or("17839").parse()?;
    let idle = Duration::from_secs(arg("--idle").unwrap_or("10").parse::<u32>()? as u64 * 60);
    let path = PathBuf::from(arg("--model").ok_or("provide --model FILE")?);
    if !path.is_file() {
        return Err("missing model".into());
    }
    let listener = tokio::net::TcpListener::bind((host, port)).await?;
    let token = credential(Path::new(
        arg("--token-file").ok_or("provide --token-file FILE")?,
    ))?;
    let device = arg("--device").unwrap_or("automatic").to_owned();
    let app = Arc::new(App {
        token,
        model: arg("--id").unwrap_or("whisper-1").into(),
        worker: Mutex::new(Worker {
            load: Box::new(move || engine::load(&path, &device)),
            loaded: None,
            used: Instant::now(),
        }),
    });
    let cache = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        if let Ok(mut w) = cache.worker.try_lock() {
            w.expire(idle)
        }
    });
    println!("ready");
    axum::serve(listener, router(app)).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
