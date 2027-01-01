//! The opening itself, with WebKitGTK: an offscreen view with a context of its own, in memory
//! only. It loads the page of the app's own window, so the frame's flags and the content policy
//! are the ones the person gets, and what the app saves stays in that page.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use serde::Deserialize as _;
use serde_json::{json, Value};
use webkit2gtk::glib;
use webkit2gtk::{
    HardwareAccelerationPolicy, NavigationPolicyDecision, NavigationPolicyDecisionExt,
    NetworkProxyMode, NetworkProxySettings, PolicyDecisionExt, SecurityManagerExt, SettingsExt,
    SnapshotOptions, SnapshotRegion, URIRequestExt, URISchemeRequest, URISchemeRequestExt,
    URISchemeResponse, URISchemeResponseExt, UserContentInjectedFrames, UserContentManager,
    UserContentManagerExt, UserScript, UserScriptInjectionTime, WebContext, WebContextExt, WebView,
    WebViewExt, WebsiteDataManagerExt,
};

use super::watch::Stage;
use super::{held, Look, HELD, HOLDING};

/// Longest one opening may take beyond a second for each step and the time its steps hold a key;
/// past it the page is ended where it is.
const LIMIT: Duration = Duration::from_secs(40);
/// Time a page gets to load and draw.
const LOAD: Duration = Duration::from_millis(3_000);
/// Longest a step may take beyond the time it holds a key, and the time a page gets to react.
const STEP: Duration = Duration::from_secs(3);
const REACT: Duration = Duration::from_millis(350);
/// Between the pictures of an app that loads, while somebody watches.
const LOADING: Duration = Duration::from_millis(700);
/// How long after a step that takes no pictures its one for who watches is taken.
const AFTER: Duration = Duration::from_millis(150);
const WIDTH: i32 = 1_280;
const HEIGHT: i32 = 800;
/// The app's frame in a chat, where the person first has it: the column and the card of
/// `app-side-panel.css`.
const CARD: (i32, i32) = (818, 480);
/// Width of the pictures the model gets.
const PICTURE: u32 = 1_024;
const SCHEME: &str = "cortexapp";
/// Where the page of an app's own window is served to this view; the app itself is at `localhost`.
const WINDOW: &str = "window";
const WORLD: &str = "cortex";
/// Reports kept of one opening.
const REPORTS: usize = 120;
/// What WebKit says of an error in a frame with no origin of its own, instead of its text.
const HIDDEN: &str = "Script error.";

const PROBE: &str = include_str!("probe.js");
const PAGE: &str = include_str!("page.js");

/// How the app is opened: in its frame, as the person has it, or as a page of its own, which is
/// the only way to read the text of its errors.
#[derive(Clone, Copy, PartialEq)]
enum As {
    Framed,
    Page,
}

/// What an app saved in its `localStorage` since it was opened.
type Kept = std::collections::BTreeMap<String, String>;

/// Where the bundled libraries are read: the app's embedded files.
type Assets = Rc<dyn Fn(&str) -> Option<Vec<u8>>>;

pub(super) async fn look(
    app: &tauri::AppHandle,
    stage: Stage,
    config_dir: &Path,
    id: &str,
    steps: &[Value],
) -> Option<Look> {
    let (done, wait) = tokio::sync::oneshot::channel();
    let longest = (limit(steps) + Duration::from_secs(3)) * 2;
    let (config_dir, id, steps) = (config_dir.to_path_buf(), id.to_string(), steps.to_vec());
    let resolver = app.asset_resolver();
    app.run_on_main_thread(move || {
        glib::MainContext::default().spawn_local(async move {
            let mut done = done;
            let assets: Assets =
                Rc::new(move |path| resolver.get(path.to_string()).map(|asset| asset.bytes));
            let looking = both(&config_dir, &id, &steps, &assets, Some(Rc::new(stage)));
            // The person stopped the turn: nobody waits, and the view goes with the future.
            tokio::select! {
                look = looking => { let _ = done.send(look); }
                () = done.closed() => {}
            }
        });
    })
    .ok()?;
    tokio::time::timeout(longest, wait).await.ok()?.ok()
}

/// The app in its frame and, where that hid the text of an error, once more as a page, for the
/// text. Only the first is shown.
async fn both(
    config_dir: &Path,
    id: &str,
    steps: &[Value],
    assets: &Assets,
    stage: Option<Rc<Stage>>,
) -> Look {
    let mut look = open(config_dir, id, steps, As::Framed, assets, stage.as_ref()).await;
    if look.reports.iter().any(|r| r["error"] == HIDDEN) {
        let page = open(config_dir, id, steps, As::Page, assets, None).await;
        let texts: Vec<Value> = page
            .reports
            .into_iter()
            .filter(|r| r["error"].is_string())
            .collect();
        if !texts.is_empty() {
            look.reports.retain(|r| r["error"] != HIDDEN);
            look.reports.extend(texts);
        }
    }
    look
}

/// The view's window, gone with it whatever ends the look.
struct Window(gtk::OffscreenWindow);

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the window is this module's own, and nothing else holds it.
        unsafe { self.0.destroy() };
    }
}

async fn open(
    config_dir: &Path,
    id: &str,
    steps: &[Value],
    how: As,
    assets: &Assets,
    stage: Option<&Rc<Stage>>,
) -> Look {
    let look = Rc::new(RefCell::new(Look::default()));
    let view = view(
        config_dir,
        look.clone(),
        how,
        assets.clone(),
        stage.map(Rc::downgrade),
    );
    let stage = stage.map(Rc::as_ref);
    let window = gtk::OffscreenWindow::new();
    window.add(&view);
    window.show_all();
    let _window = Window(window);
    view.load_uri(&match how {
        As::Framed => format!("{SCHEME}://{WINDOW}/app-window.html?id={id}"),
        As::Page => format!("{SCHEME}://localhost/{id}/"),
    });
    let work = async {
        during(LOAD, async {
            loop {
                glib::timeout_future(LOADING).await;
                show(&view, stage).await;
            }
        })
        .await;
        picture(&view, &look, stage).await;
        if !steps.is_empty() {
            tell(&view, how, &json!({ "cortex": "faint" }));
        }
        for (n, step) in steps.iter().enumerate() {
            let kind = if step.get("run").is_some() {
                "run"
            } else {
                "step"
            };
            // `run` reads, and `type` writes in a field, whose value the model can read.
            let used = kind == "step" && step.get("type").is_none();
            if let Some(stage) = stage {
                stage.step(n);
            }
            let before = if used { seen(&view, stage).await } else { None };
            let mut share = 0.0_f64;
            look.borrow_mut().reports.push(json!({ "begun": n }));
            tell(
                &view,
                how,
                &json!({ "cortex": kind, "n": n, "step": step, "code": step["run"] }),
            );
            let until = Instant::now() + STEP + Duration::from_secs_f64(held(step));
            let answered = |look: &Look| {
                look.reports
                    .iter()
                    .any(|r| r["step"].as_u64() == Some(n as u64))
            };
            while !answered(&look.borrow()) && Instant::now() < until {
                glib::timeout_future(Duration::from_millis(if used { 150 } else { 50 })).await;
                share = share.max(differs(&view, &before, stage).await);
            }
            if used {
                glib::timeout_future(REACT).await;
                // What a step does may be over before it ends, or come a little later.
                share = share.max(differs(&view, &before, stage).await);
                look.borrow_mut().changed.push((n, share));
            } else {
                during(REACT, async {
                    glib::timeout_future(AFTER).await;
                    show(&view, stage).await;
                    std::future::pending::<()>().await;
                })
                .await;
            }
            if let Some(stage) = stage {
                stage.went(n, super::how(&look.borrow(), n));
            }
        }
        tell(&view, how, &json!({ "cortex": "read" }));
        glib::timeout_future(REACT).await;
        if !steps.is_empty() {
            picture(&view, &look, stage).await;
        }
        // Last, since it changes the page: the next trial opens it anew.
        if how == As::Framed {
            in_card(&view).await;
        }
        // A page that does not end never answered `read`.
        look.borrow().reports.iter().any(|r| r["text"].is_string())
    };
    let answered = tokio::select! {
        answered = work => answered,
        () = glib::timeout_future(limit(steps)) => false,
    };
    if !answered {
        look.borrow_mut().timed_out = true;
        view.terminate_web_process();
    }
    look.take()
}

/// Makes the app's frame as small as it is in a chat, and has the page say what is left out.
async fn in_card(view: &WebView) {
    let (width, height) = CARD;
    let script = format!(
        "document.querySelector('iframe')?.style.setProperty('flex', 'none'); \
         Object.assign(document.querySelector('iframe')?.style ?? {{}}, {{ width: '{width}px', height: '{height}px' }})"
    );
    view.evaluate_javascript(&script, None, None, None::<&gtk::gio::Cancellable>, |_| ());
    glib::timeout_future(REACT).await;
    tell(
        view,
        As::Framed,
        &json!({ "cortex": "fit", "width": width }),
    );
    glib::timeout_future(AFTER).await;
}

/// Waits for `time`, no longer and no less, with `beside` as far as it comes.
async fn during(time: Duration, beside: impl std::future::Future<Output = ()>) {
    tokio::select! {
        () = glib::timeout_future(time) => {}
        () = beside => {}
    }
}

/// A picture only for who watches.
async fn show(view: &WebView, stage: Option<&Stage>) {
    if stage.is_some_and(Stage::watched) {
        seen(view, stage).await;
    }
}

/// Longest one opening with `steps` may take.
fn limit(steps: &[Value]) -> Duration {
    let holding: f64 = steps.iter().map(held).sum();
    LIMIT + Duration::from_secs_f64(steps.len() as f64 + holding.min(HOLDING))
}

fn tell(view: &WebView, how: As, message: &Value) {
    let to = match how {
        As::Framed => "frames[0]",
        As::Page => "window",
    };
    let script = format!("{to}.postMessage({message}, '*')");
    view.evaluate_javascript(&script, None, None, None::<&gtk::gio::Cancellable>, |_| ());
}

async fn picture(view: &WebView, look: &Rc<RefCell<Look>>, stage: Option<&Stage>) {
    let Some(whole) = seen(view, stage).await else {
        return;
    };
    let whole = Points::of(&whole).image();
    let blank = one_colour(&whole);
    let Some(jpeg) = jpeg(&whole) else { return };
    let mut look = look.borrow_mut();
    look.blank |= look.pictures.is_empty() && blank;
    look.pictures.push(jpeg);
}

/// What the view shows now, which who watches sees too.
async fn seen(view: &WebView, stage: Option<&Stage>) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let shot = view.snapshot_future(SnapshotRegion::Visible, SnapshotOptions::NONE);
    let now = gtk::gdk::pixbuf_get_from_surface(&shot.await.ok()?, 0, 0, WIDTH, HEIGHT)?;
    if let Some(stage) = stage {
        stage.picture(|| {
            let points = Points::of(&now);
            move || jpeg(&points.image())
        });
    }
    Some(now)
}

/// The share of the picture that is no longer as in `before`.
async fn differs(
    view: &WebView,
    before: &Option<gtk::gdk_pixbuf::Pixbuf>,
    stage: Option<&Stage>,
) -> f64 {
    let Some(before) = before else { return 0.0 };
    match seen(view, stage).await {
        Some(now) => changed(before, &now),
        None => 0.0,
    }
}

/// The share of the points that have another colour in `after`, of every second one in every second
/// row: this runs often, beside the interface.
fn changed(before: &gtk::gdk_pixbuf::Pixbuf, after: &gtk::gdk_pixbuf::Pixbuf) -> f64 {
    let (row, step) = (before.rowstride() as usize, before.n_channels() as usize);
    let (was, is) = (before.read_pixel_bytes(), after.read_pixel_bytes());
    if (row, step) != (after.rowstride() as usize, after.n_channels() as usize) {
        return 1.0;
    }
    let (mut points, mut other) = (0_usize, 0_usize);
    for (was, is) in was.chunks(row).zip(is.chunks(row)).step_by(2) {
        points += was.len() / (2 * step);
        if was == is {
            continue;
        }
        let pairs = was.chunks(step).zip(is.chunks(step)).step_by(2);
        let differ = |(a, b): &(&[u8], &[u8])| {
            let mut colours = a.iter().zip(*b).take(3);
            colours.any(|(a, b)| a.abs_diff(*b) > 8)
        };
        other += pairs.filter(differ).count();
    }
    other as f64 / points.max(1) as f64
}

/// The points of a picture, which another thread can have.
struct Points {
    bytes: glib::Bytes,
    row: usize,
    step: usize,
    width: u32,
    height: u32,
}

impl Points {
    fn of(picture: &gtk::gdk_pixbuf::Pixbuf) -> Self {
        Self {
            bytes: picture.read_pixel_bytes(),
            row: picture.rowstride() as usize,
            step: picture.n_channels() as usize,
            width: picture.width() as u32,
            height: picture.height() as u32,
        }
    }

    fn image(&self) -> image::RgbImage {
        image::RgbImage::from_fn(self.width, self.height, |x, y| {
            let at = y as usize * self.row + x as usize * self.step;
            let colour = self.bytes.get(at..at + 3).unwrap_or(&[0; 3]);
            image::Rgb([colour[0], colour[1], colour[2]])
        })
    }
}

/// A smaller JPEG. Not the system's writer, which gave grey pictures.
fn jpeg(whole: &image::RgbImage) -> Option<Vec<u8>> {
    let height = PICTURE * whole.height() / whole.width().max(1);
    let filter = image::imageops::FilterType::Triangle;
    let small = image::imageops::resize(whole, PICTURE, height, filter);
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80);
    small.write_with_encoder(encoder).ok()?;
    Some(out)
}

/// Whether a grid of points over `picture` finds one colour.
fn one_colour(picture: &image::RgbImage) -> bool {
    let first = picture.get_pixel(0, 0);
    let rows = (0..picture.height()).step_by(7);
    rows.flat_map(|y| (0..picture.width()).step_by(7).map(move |x| (x, y)))
        .all(|(x, y)| picture.get_pixel(x, y) == first)
}

/// Tells who watches where a step lands. The probe gives shares of the app's own frame, and
/// `frame` is the place of that frame in the page around it: left, top, width and height.
fn landed(stage: &Stage, report: &Value, frame: [f64; 4]) {
    let place = |at: &Value| {
        let [x, y] = [at[0].as_f64()?, at[1].as_f64()?];
        let [left, top, width, height] = frame;
        let inside = |v: f64| v.clamp(0.0, 1.0);
        Some([inside(left + x * width), inside(top + y * height)])
    };
    if let Some(n) = report["lands"].as_u64() {
        stage.lands(n as usize, place(&report["at"]), place(&report["to"]));
    }
}

fn view(
    config_dir: &Path,
    look: Rc<RefCell<Look>>,
    how: As,
    assets: Assets,
    stage: Option<std::rc::Weak<Stage>>,
) -> WebView {
    let context = WebContext::new_ephemeral();
    // The app's policy allows no address. This is for what a policy does not cover.
    if let Some(data) = context.website_data_manager() {
        let mut nowhere = NetworkProxySettings::new(Some("http://127.0.0.1:1"), &[]);
        data.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut nowhere));
    }
    if let Some(security) = context.security_manager() {
        security.register_uri_scheme_as_secure(SCHEME);
    }
    let dir: PathBuf = config_dir.to_path_buf();
    // What the app saved in this opening: it loads itself again with it, as it does for the person.
    let kept = Rc::new(RefCell::new(Kept::new()));
    let saved = kept.clone();
    context.register_uri_scheme(SCHEME, move |request| {
        serve(&dir, &assets, &saved.borrow(), request);
    });

    let noted = look.clone();
    let scripts = UserContentManager::new();
    scripts.register_script_message_handler_in_world(WORLD, WORLD);
    let frame = std::cell::Cell::new([0.0, 0.0, 1.0, 1.0]);
    scripts.connect_script_message_received(Some(WORLD), move |_, message| {
        let text = message.js_value().map(|v| v.to_string());
        let Some(report) = text.and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            return;
        };
        // For who watches, and no part of what the model reads.
        if let Ok(place) = <[f64; 4]>::deserialize(&report["frame"]) {
            return frame.set(place);
        }
        if report.get("lands").is_some() {
            if let Some(stage) = stage.as_ref().and_then(|stage| stage.upgrade()) {
                landed(&stage, &report, frame.get());
            }
            return;
        }
        if let Ok(values) = Kept::deserialize(&report["kept"]) {
            *kept.borrow_mut() = values;
            return;
        }
        let mut look = look.borrow_mut();
        if look.reports.len() < REPORTS {
            look.reports.push(report);
        }
    });
    let framed = if how == As::Framed { "true" } else { "false" };
    let (all, start) = (
        UserContentInjectedFrames::AllFrames,
        UserScriptInjectionTime::Start,
    );
    scripts.add_script(&UserScript::new(
        &PAGE.replace("__FRAMED__", framed),
        all,
        start,
        &[],
        &[],
    ));
    scripts.add_script(&UserScript::for_world(
        &PROBE
            .replace("__FRAMED__", framed)
            .replace("__HELD__", &HELD.to_string()),
        all,
        start,
        WORLD,
        &[],
        &[],
    ));
    let view = WebView::builder()
        .web_context(&context)
        .user_content_manager(&scripts)
        .is_muted(true)
        .build();
    view.set_size_request(WIDTH, HEIGHT);
    if let Some(settings) = WebViewExt::settings(&view) {
        settings.set_enable_webgl(true);
        settings.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Never);
        settings.set_javascript_can_open_windows_automatically(false);
    }
    // Only the app's own pages, and a yes to a question it asks.
    view.connect_decide_policy(|_, decision, _| {
        let outside = decision
            .downcast_ref::<NavigationPolicyDecision>()
            .and_then(|d| d.navigation_action())
            .and_then(|action| action.request())
            .and_then(|request| request.uri())
            .is_some_and(|uri| {
                !["cortexapp:", "about:", "blob:", "data:"]
                    .iter()
                    .any(|s| uri.starts_with(s))
            });
        if outside {
            decision.ignore();
        }
        outside
    });
    view.connect_script_dialog(|_, dialog| {
        dialog.confirm_set_confirmed(true);
        true
    });
    view.connect_permission_request(|_, request| {
        use webkit2gtk::PermissionRequestExt;
        request.deny();
        true
    });
    no_dialogs(&view, noted);
    view
}

/// What the app would open on the person's screen does not open: they asked for nothing, and a
/// dialog holds the trial until somebody closes it. What a page may ask of them is noted.
fn no_dialogs(view: &WebView, look: Rc<RefCell<Look>>) {
    use webkit2gtk::{ColorChooserRequestExt, FileChooserRequestExt};
    let asked = Rc::new(move |what: &str| {
        let mut look = look.borrow_mut();
        if look.reports.len() < REPORTS {
            look.reports.push(json!({ "dialog": what }));
        }
    });
    let print = asked.clone();
    view.connect_print(move |_, _| {
        print("print");
        true
    });
    view.connect_run_file_chooser(move |_, request| {
        asked("choose a file");
        request.cancel();
        true
    });
    view.connect_run_color_chooser(|_, request| {
        request.cancel();
        true
    });
    view.connect_context_menu(|_, _, _, _| true);
    view.connect_show_option_menu(|_, _, _, _| true);
    view.connect_show_notification(|_, _| true);
}

/// A file of the page of an app's own window.
fn window_file(path: &str, assets: &Assets) -> tauri::http::Response<Vec<u8>> {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let kind = match path.rsplit('.').next() {
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        _ => "text/html",
    };
    let file = assets(path.trim_start_matches('/'));
    let status = if file.is_some() { 200 } else { 404 };
    let mut answer = tauri::http::Response::new(file.unwrap_or_default());
    *answer.status_mut() = tauri::http::StatusCode::from_u16(status).unwrap_or_default();
    let kind = tauri::http::HeaderValue::from_static(kind);
    answer.headers_mut().insert("Content-Type", kind);
    answer
}

/// The same answer the app's own protocol gives, headers and all, with what it `kept`.
fn serve(config_dir: &Path, assets: &Assets, kept: &Kept, request: &URISchemeRequest) {
    let uri = request.uri().unwrap_or_default();
    let (host, path) = uri
        .strip_prefix(&format!("{SCHEME}://"))
        .and_then(|rest| rest.split_at_checked(rest.find('/')?))
        .unwrap_or_default();
    let answer = match path.strip_prefix(super::super::LIB_PREFIX) {
        _ if host == WINDOW => window_file(path, assets),
        Some(name) => super::super::serve_library(name, |file| assets(file)),
        None => {
            let page = super::super::serve(config_dir, path);
            super::super::storage::served_with(config_dir, path, page, kept.clone())
        }
    };
    let headers = soup::MessageHeaders::new(soup::MessageHeadersType::Response);
    for (name, value) in answer.headers() {
        headers.append(name.as_str(), value.to_str().unwrap_or_default());
    }
    let kind = answer
        .headers()
        .get("Content-Type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/plain")
        .to_string();
    let status = u32::from(answer.status().as_u16());
    let body = glib::Bytes::from_owned(answer.into_body());
    let length = body.len() as i64;
    let stream = gtk::gio::MemoryInputStream::from_bytes(&body);
    let response = URISchemeResponse::new(&stream, length);
    response.set_status(status, None);
    response.set_content_type(&kind);
    response.set_http_headers(headers);
    request.finish_with_response(&response);
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE_WITH_FAULTS: &str = r#"<!doctype html><html><head><title>Counter</title></head>
<body style="margin:0;background:#fff"><script src="/_vendor/chart.js"></script><h1>Counter</h1><p id="n">0</p><p id="held"></p>
<button style="background:#fff;color:#fafafa">Pale</button>
<label>Level <select style="background:#111;color:#eee"><option>Easy<option>Hard</select></label>
<div id="box" style="background:#d00;width:300px;height:200px"></div>
<div style="position:fixed;left:50%;top:50%;width:9px;height:9px;margin:-5px;background:#000"></div>
<button onclick="n.textContent = ++count; notThere()">Add</button><button onclick="give()">Export</button><button onclick="print()">Print</button>
<script>
let count = 0, pressed = '';
localStorage.setItem('a', 'kept');
function give() {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob(['Date;Amount\n1;2']));
  link.download = 'list.csv';
  link.click();
}
addEventListener('keydown', (e) => { if (e.code === 'KeyW') count += 10; if (e.key === 'h') held.textContent = 'Holding 1 of 5' });
addEventListener('keyup', () => held.textContent = '');
const hits = [];
addEventListener('mousedown', (e) => hits.push(e.target.tagName));
addEventListener('keydown', (e) => { pressed += `${e.key}/${e.code}/${e.shiftKey} `; if (e.key === ' ') setTimeout(() => held.textContent = 'Landed', 700) });
addEventListener('keydown', (e) => { if (e.key === 'j') { box.style.marginTop = '40px'; setTimeout(() => box.style.marginTop = 0, 400) } });
</script></body></html>"#;

    /// The built interface, as the app has it (`npm run build:webview`), and a chart library.
    fn built() -> Assets {
        Rc::new(|path| {
            if path == "vendor/chart.js" {
                return Some(b"var cortexChart='built in';".to_vec());
            }
            let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist");
            std::fs::read(dist.join(path)).ok()
        })
    }

    #[test]
    fn where_a_step_lands_is_a_place_of_the_picture() {
        use crate::chat::canvas::trial::watch::Trials;
        let trials = std::sync::Arc::new(Trials::default());
        let call = || ("chat".to_string(), "call".to_string());
        let stage = Stage::open(trials.clone(), call(), 1, std::sync::Arc::new(|_| ()));
        stage.step(0);
        let shown = || {
            let shown = trials.watch(call(), "v".into(), Some(0)).unwrap();
            serde_json::to_value(shown).unwrap()
        };
        // The frame begins a tenth lower than the page, and has the rest of it.
        let frame = [0.0, 0.1, 1.0, 0.9];
        let report = json!({ "lands": 0, "at": [0.5, 0.5], "to": [0.75, 3.0] });
        landed(&stage, &report, frame);
        assert_eq!(shown()["lands"], json!([0.5, 0.55]));
        assert_eq!(shown()["to"], json!([0.75, 1.0]), "kept inside the picture");
        landed(
            &stage,
            &json!({ "lands": 0, "at": null, "to": null }),
            frame,
        );
        assert!(shown()["away"] == true && shown()["lands"].is_null());
    }

    const PAGE_TO_WATCH: &str = r#"<!doctype html><html><body style="margin:0;background:#fff">
<button id="go" style="position:absolute;left:900px;top:560px;width:160px;height:80px;border:0;background:#00c">Go</button>
<button style="position:absolute;left:20px;top:3000px">Below</button>
<div style="position:absolute;left:0;top:0;width:200px;height:100px;overflow:auto"><button style="margin-top:400px">Inside</button></div>
<input aria-label="Name" style="position:absolute;left:400px;top:20px">
<script>go.onclick = () => { go.style.background = '#0a0'; notThere(); }</script></body></html>"#;

    /// The same trial watched and not, in turns; `CORTEX_TRIALS` says how many of each.
    /// `xvfb-run -a cargo test -p cortex --features cortex/test-utils --lib -- --ignored --nocapture a_trial_that_is_watched`
    #[test]
    #[ignore = "opens a real page, which needs a display"]
    fn a_trial_that_is_watched_is_the_same_and_shows_where_each_step_lands() {
        use crate::chat::canvas::trial::watch::{TrialShown, Trials};
        use std::sync::{Arc, Mutex};
        gtk::init().expect("a display");
        let dir = tempfile::tempdir().unwrap();
        let app = crate::chat::canvas::write_kind(
            dir.path(),
            "chat-1",
            None,
            Some("Watched"),
            PAGE_TO_WATCH,
            "assistant",
            Some("app"),
        )
        .unwrap();
        let steps = [
            json!({ "click": "Go" }),
            json!({ "click": "Below" }),
            json!({ "click": "Inside" }),
            json!({ "type": "Ana", "into": "Name" }),
            json!({ "run": "return go.style.background" }),
            json!({ "press": "left" }),
            json!({ "move": [320, 0] }),
            json!({ "key": "w", "seconds": 1 }),
            json!({ "wait": 1 }),
        ];
        let assets = built();
        let call = || ("chat-1".to_string(), "call".to_string());
        let trial = |watched: bool| {
            let trials = Arc::new(Trials::default());
            let told: Arc<Mutex<Vec<Value>>> = Arc::default();
            let (kept, views) = (told.clone(), trials.clone());
            let tell = move |shown: TrialShown| {
                let shown = serde_json::to_value(shown).unwrap();
                let have = shown["pictured"].as_u64().unwrap() as u32;
                views.watch(call(), "view".into(), Some(have));
                kept.lock().unwrap().push(shown);
            };
            if watched {
                trials.watch(call(), "view".into(), Some(0));
            }
            let stage = Rc::new(Stage::open(trials, call(), steps.len(), Arc::new(tell)));
            let began = Instant::now();
            let trying = both(dir.path(), &app.id, &steps, &assets, Some(stage));
            let look = glib::MainContext::default().block_on(trying);
            let took = began.elapsed();
            let told = std::mem::take(&mut *told.lock().unwrap());
            (super::super::report(&look, &steps), told, took)
        };
        let times = std::env::var("CORTEX_TRIALS").ok();
        let times = times.and_then(|n| n.parse().ok()).unwrap_or(1);
        let mut took = [Vec::new(), Vec::new()];
        for _ in 0..times {
            let (alone, nothing, time) = trial(false);
            assert!(nothing.is_empty(), "nobody watched");
            took[0].push(time.as_secs_f64());
            let (seen, told, time) = trial(true);
            took[1].push(time.as_secs_f64());
            assert_eq!(alone, seen, "what the model reads");
            let pictures = told.iter().filter(|s| s["picture"].is_string()).count();
            println!(
                "watched: {} messages, {pictures} with a picture",
                told.len()
            );
            assert!(pictures > steps.len(), "{pictures}");
            check_places(&told);
        }
        for (name, mut took) in ["not watched", "watched"].into_iter().zip(took) {
            took.sort_by(f64::total_cmp);
            println!("{name}: median {:.2} s of {took:.2?}", took[took.len() / 2]);
        }
    }

    /// Each step's place, and that the first is on the button in the picture itself.
    fn check_places(told: &[Value]) {
        use base64::Engine as _;
        let of = |n: usize| {
            let mut placed = told.iter().rev();
            placed.find(|s| s["step"] == n && (s["lands"].is_array() || s["away"] == true))
        };
        let first = of(0).expect("the click says where it lands");
        let [x, y] = [0, 1].map(|i| first["lands"][i].as_f64().unwrap());
        assert!((x - 980.0 / 1280.0).abs() < 0.002, "{x}");
        assert!((y - 600.0 / 800.0).abs() < 0.002, "{y}");
        let opened = told.iter().find_map(|s| s["picture"].as_str());
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(
                told.iter()
                    .rev()
                    .find_map(|s| s["picture"].as_str())
                    .unwrap(),
            )
            .unwrap();
        assert!(opened.is_some());
        let picture = image::load_from_memory(&bytes).unwrap().to_rgb8();
        let (width, height) = picture.dimensions();
        // Beside the words of the button, with nothing drawn over it.
        let at = |dx: f64| {
            picture.get_pixel(((x + dx) * width as f64) as u32, (y * height as f64) as u32)
        };
        for beside in [-0.04, 0.04] {
            let [r, g, b] = at(beside).0;
            assert!(
                g > 140 && r < 60 && b < 60,
                "the button turned green: {r} {g} {b}"
            );
        }
        assert!(
            of(1).unwrap()["away"] == true,
            "it is below the visible part"
        );
        assert!(
            of(2).unwrap()["away"] == true,
            "it is scrolled out of its box"
        );
        assert!(of(3).is_none() && of(4).is_none() && of(7).is_none());
        // The mouse is still where the first click left it, and stops at the edge of the page.
        let near = |at: &Value, x: f64, y: f64| {
            let [atx, aty] = [0, 1].map(|i| at[i].as_f64().unwrap());
            assert!((atx - x).abs() < 0.002 && (aty - y).abs() < 0.002, "{at}");
        };
        near(&of(5).unwrap()["lands"], x, y);
        near(&of(6).unwrap()["lands"], x, y);
        near(&of(6).unwrap()["to"], 1.0, y);
        let last = told.last().unwrap();
        assert!(last["step"].is_null() && last["before"][0] == 8, "{last}");
    }

    const PAGE_FOR_THE_MOUSE: &str = r#"<!doctype html><html><body style="margin:0"><canvas id="map" width="1000" height="600"></canvas><script>
const hits = [], down = new Set(); let most = 0;
map.onclick = (e) => hits.push([e.clientX, e.clientY]);
addEventListener('keydown', (e) => { down.add(e.key); most = Math.max(most, down.size); });
addEventListener('keyup', (e) => down.delete(e.key));
</script></body></html>"#;

    /// `xvfb-run -a cargo test -p cortex --features cortex/test-utils --lib -- --ignored the_mouse_presses`
    #[test]
    #[ignore = "opens a real page, which needs a display"]
    fn the_mouse_presses_where_it_is_and_keys_are_held_together() {
        gtk::init().expect("a display");
        let dir = tempfile::tempdir().unwrap();
        let app = crate::chat::canvas::write_kind(
            dir.path(),
            "chat-1",
            None,
            Some("Map"),
            PAGE_FOR_THE_MOUSE,
            "assistant",
            Some("app"),
        )
        .unwrap();
        let steps = [
            json!({ "press": "left", "at": [120, 80] }),
            json!({ "move": [200, 40] }),
            json!({ "press": "left" }),
            json!({ "press": "left", "at": [5000, 80] }),
            json!({ "run": "return hits" }),
            json!({ "keys": ["w", "Space"], "seconds": 0.3 }),
            json!({ "run": "return [most, down.size]" }),
        ];
        let assets = built();
        let trying = both(dir.path(), &app.id, &steps, &assets, None);
        let look = glib::MainContext::default().block_on(trying);
        let text = super::super::report(&look, &steps);
        assert!(text.contains("gave [[120,80],[320,120]]"), "{text}");
        assert!(
            text.contains("failed: the point is outside the app"),
            "{text}"
        );
        assert!(text.contains("gave [2,0]"), "{text}");
    }

    /// A panel drawn again ten times a second, as in an app that shows a changing amount, a name box
    /// that the app draws again at each letter, and one of each that stays.
    const PAGE_DRAWN_AGAIN: &str = r#"<!doctype html><html><body><div id="panel"></div><div id="box"></div>
<button onclick="stayed++">Pause</button><button onmousedown="this.remove(); went++">Close</button>
<label>City <input id="city" value="Faro" onkeydown="keys.push(event.key)"></label><label>Day <input id="day" type="date"></label>
<label>Seats <input id="seats" type="number" value="4"></label>
<div style="position:relative;width:200px;height:40px"><button onclick="hid++">Under</button><p style="position:absolute;inset:0;margin:0;background:#eee">Wait</p></div>
<script>let sold = 0, stayed = 0, went = 0, hid = 0, name = ''; const keys = [];
const draw = () => { panel.innerHTML = '<button>Sell</button>'; panel.firstChild.onclick = () => sold++; };
draw(); addEventListener('mousedown', () => setTimeout(draw, 30), true);
const names = () => { box.innerHTML = `<label>Name <input value="${name}"></label>`; box.querySelector('input').oninput = (e) => { name = e.target.value; names(); }; };
names();</script></body></html>"#;

    /// `xvfb-run -a cargo test -p cortex --features cortex/test-utils --lib -- --ignored a_trial_presses_and_writes`
    #[test]
    #[ignore = "opens a real page, which needs a display"]
    fn a_trial_presses_and_writes_as_a_person_does() {
        gtk::init().expect("a display");
        let dir = tempfile::tempdir().unwrap();
        let app = crate::chat::canvas::write_kind(
            dir.path(),
            "chat-1",
            None,
            Some("Panel"),
            PAGE_DRAWN_AGAIN,
            "assistant",
            Some("app"),
        )
        .unwrap();
        let steps = [
            json!({ "click": "Sell" }),
            json!({ "click": "Pause" }),
            json!({ "click": "Close" }),
            json!({ "click": "Under" }),
            json!({ "type": "Ana Sousa", "into": "Name" }),
            json!({ "type": "Évora", "into": "City" }),
            json!({ "type": "2027-01-11", "into": "Day" }),
            json!({ "type": 12.5, "into": "Seats" }),
            json!({ "run": "return [sold, stayed, went, hid, name, city.value, day.value, seats.value, keys.join('')]" }),
        ];
        let assets = built();
        let trying = both(dir.path(), &app.id, &steps, &assets, None);
        let look = glib::MainContext::default().block_on(trying);
        let text = super::super::report(&look, &steps);
        for part in [
            "Step 1: {\"click\":\"Sell\"}: failed: the click was lost",
            "Step 2: {\"click\":\"Pause\"}: done",
            "Step 3: {\"click\":\"Close\"}: done",
            "Step 4: {\"click\":\"Under\"}: failed: <p> is drawn over",
            "failed: the field lost the focus after \"A\"",
            "gave [0,1,1,0,\"A\",\"Évora\",\"2027-01-11\",\"12.5\",\"Évora\"]",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
    }

    /// The text of each is written again in every frame, but of the last only when it changes.
    const PAGE_WRITTEN_AGAIN: &str = r#"<!doctype html><html><body style="margin:0"><div id="area" style="height:200px" onclick="heard[0]++"></div>
<button id="save" onclick="heard[1]++"></button><button id="keep" onclick="heard[2]++"></button>
<script>const heard = [0, 0, 0];
const draw = () => { area.textContent = 'Total 12'; save.textContent = 'Save'; if (keep.textContent !== 'Keep') keep.textContent = 'Keep'; requestAnimationFrame(draw); };
draw();</script></body></html>"#;

    /// `xvfb-run -a cargo test -p cortex --features cortex/test-utils --lib -- --ignored a_click_on_a_text`
    #[test]
    #[ignore = "opens a real page, which needs a display"]
    fn a_click_on_a_text_that_is_written_again_is_lost_as_it_is_for_a_person() {
        gtk::init().expect("a display");
        let dir = tempfile::tempdir().unwrap();
        let app = crate::chat::canvas::write_kind(
            dir.path(),
            "chat-1",
            None,
            Some("Panel"),
            PAGE_WRITTEN_AGAIN,
            "assistant",
            Some("app"),
        )
        .unwrap();
        let steps = [
            json!({ "click": "Save" }),
            json!({ "click": "Keep" }),
            json!({ "press": "left", "at": [20, 10] }),
            json!({ "press": "left", "at": [300, 150] }),
            json!({ "run": "return heard" }),
        ];
        let assets = built();
        let trying = both(dir.path(), &app.id, &steps, &assets, None);
        let look = glib::MainContext::default().block_on(trying);
        let text = super::super::report(&look, &steps);
        let lost = "failed: the click was lost, as it is for the user: the app writes the text of";
        for part in [
            &format!("Step 1: {{\"click\":\"Save\"}}: {lost} \"Save\" again"),
            "Step 2: {\"click\":\"Keep\"}: done",
            &format!("\"press\":\"left\"}}: {lost} <div> again"),
            "gave [1,0,1]",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
    }

    /// It loads itself again with what it saved, in its frame and as a page, and the next trial finds nothing of it.
    #[test]
    #[ignore = "opens a real page, which needs a display"]
    fn an_app_that_loads_itself_again_keeps_what_it_saved() {
        gtk::init().expect("a display");
        let dir = tempfile::tempdir().unwrap();
        let page = "<!doctype html><html><body><button onclick=\"localStorage.best = '12 </b>'; location.reload()\">Again</button>\
             <p id='p'></p><script>p.textContent = 'Best: ' + (localStorage.best ?? 'none')</script></body></html>";
        let app = crate::chat::canvas::write_kind(
            dir.path(),
            "chat-1",
            None,
            Some("Best"),
            page,
            "assistant",
            Some("app"),
        )
        .unwrap();
        let steps = [
            json!({ "run": "return localStorage.best ?? 'none'" }),
            json!({ "click": "Again" }),
            json!({ "wait": 1 }),
            json!({ "run": "return localStorage.best" }),
        ];
        let assets = built();
        for how in [As::Framed, As::Page, As::Framed] {
            let opening = open(dir.path(), &app.id, &steps, how, &assets, None);
            let look = glib::MainContext::default().block_on(opening);
            let text = super::super::report(&look, &steps);
            assert!(text.contains("gave \"none\""), "{text}");
            assert!(text.contains("gave \"12 </b>\""), "{text}");
        }
    }

    /// Both fit the trial's own window. Only the first is wider than its card in the chat.
    #[test]
    #[ignore = "opens a real page, which needs a display"]
    fn what_does_not_fit_the_card_of_the_chat_is_named() {
        gtk::init().expect("a display");
        let dir = tempfile::tempdir().unwrap();
        let assets = built();
        let said = |title: &str, style: &str| {
            let page = format!(
                "<!doctype html><html><body style='margin:0'><h1>Plan</h1>\
                 <table class='plan' style='{style}'><tr><td>Mon</td><td>Tue</td></tr></table></body></html>"
            );
            let app = crate::chat::canvas::write_kind(
                dir.path(),
                "chat-1",
                None,
                Some(title),
                &page,
                "assistant",
                Some("app"),
            )
            .unwrap();
            let trying = both(dir.path(), &app.id, &[], &assets, None);
            let look = glib::MainContext::default().block_on(trying);
            assert_eq!(look.pictures.len(), 1);
            let measured = look.reports.iter().any(|r| r["fit"] == CARD.0);
            assert!(
                measured,
                "the frame took the card's width: {:?}",
                look.reports
            );
            super::super::report(&look, &[])
        };
        let wide = said("Wide", "width:1000px");
        assert!(
            wide.contains("182 pixels wider than its frame: <table>.plan (1000 px)"),
            "{wide}"
        );
        assert!(!wide.contains("wider than the window"), "{wide}");
        let fits = said("Fits", "width:100%;max-width:1000px");
        assert!(!fits.contains("wider than"), "{fits}");
    }

    /// `xvfb-run -a cargo test -p cortex --features cortex/test-utils --lib -- --ignored an_app_is_opened`
    #[test]
    #[ignore = "opens a real page, which needs a display"]
    fn an_app_is_opened_and_used_as_the_person_would() {
        gtk::init().expect("a display");
        let dir = tempfile::tempdir().unwrap();
        let app = crate::chat::canvas::write_kind(
            dir.path(),
            "chat-1",
            None,
            Some("Counter"),
            PAGE_WITH_FAULTS,
            "assistant",
            Some("app"),
        )
        .unwrap();
        let steps = [
            json!({ "click": "Add" }),
            json!({ "key": "w" }),
            json!({ "key": "h", "seconds": 0.5 }),
            json!({ "run": "return count" }),
            json!({ "run": "return cortexChart" }),
            json!({ "click": "Nowhere" }),
            json!({ "type": "Hard", "into": "Level" }),
            json!({ "run": "return document.querySelector('select').value" }),
            json!({ "key": "KeyK" }),
            json!({ "key": "shiftleft" }),
            json!({ "press": "Space" }),
            json!({ "wait": 1 }),
            json!({ "run": "return pressed" }),
            json!({ "run": "await document.body.requestPointerLock(); return document.pointerLockElement.tagName" }),
            json!({ "click": "Add" }),
            json!({ "press": "left" }),
            json!({ "run": "return hits" }),
            json!({ "key": "escape" }),
            json!({ "run": "return document.pointerLockElement" }),
            json!({ "key": "m" }),
            json!({ "key": "j" }),
            json!({ "click": "Export" }),
            json!({ "run": "return localStorage.a" }),
            json!({ "click": "Print" }),
        ];
        let assets = built();
        let look =
            glib::MainContext::default().block_on(both(dir.path(), &app.id, &steps, &assets, None));
        let text = super::super::report(&look, &steps);
        for part in [
            "notThere",
            "gave 11",
            "gave \"built in\"",
            "came onto the page: \"Holding 1 of 5\"",
            "nothing on the page is called",
            "gave \"Hard\"",
            // Nobody can click while the page has the mouse, and Esc gives it back.
            "gave \"BODY\"",
            "Step 15: {\"click\":\"Add\"}: failed: the app has the mouse captured",
            // What is drawn in the middle takes no press from the element that has the mouse.
            "gave [\"BUTTON\",\"BODY\"]",
            "gave null",
            "the app gave the file \"list.csv\" (15 bytes), which the user saves where they choose; it begins \"Date;Amount 1;2\"",
            "gave \"kept\"",
            "; the user is asked to print, in a dialog that does not open here",
            // A key by either of its names, and what comes on its own while nothing is done.
            "k/KeyK/false Shift/ShiftLeft/true  /Space/false",
            "Step 12: {\"wait\":1}: done, and this came onto the page: \"Landed\"",
            "behind it: [\"Pale\",\"Level (a select keeps the system's light background",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        // Only the number of a line changed.
        assert!(
            text.contains("Step 1: {\"click\":\"Add\"}: done, and the picture hardly changed (0."),
            "{text}"
        );
        // A key the page does not know, and one whose effect is over at once.
        let nothing = "Step 20: {\"key\":\"m\"}: done, and nothing in the picture changed\n";
        assert!(text.contains(nothing), "{text}");
        assert!(text.contains("Step 21: {\"key\":\"j\"}: done; "), "{text}");
        assert!(!look.blank && !look.timed_out, "{text}");
        assert_eq!(look.pictures.len(), 2);
        let first = image::load_from_memory(&look.pictures[0])
            .unwrap()
            .to_rgb8();
        assert!(
            first.pixels().any(|p| p[0] > 150 && p[1] < 90 && p[2] < 90),
            "the picture keeps its colours"
        );
        // One name declared twice: nothing of the script runs, and the page looks almost right.
        let twice = r#"<!doctype html><html><body><h1>Ready</h1><button id="go">Go</button>
<script>const rooms = 4; const rooms = 5; go.onclick = () => go.textContent = rooms;</script></body></html>"#;
        let app = crate::chat::canvas::write_kind(
            dir.path(),
            "chat-1",
            None,
            Some("Twice"),
            twice,
            "assistant",
            Some("app"),
        )
        .unwrap();
        let look =
            glib::MainContext::default().block_on(both(dir.path(), &app.id, &[], &assets, None));
        let found = super::super::faults(&look);
        assert!(found.iter().any(|f| f.contains("rooms")), "{found:?}");
    }
}
