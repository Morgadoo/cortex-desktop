//! The opening itself, with WebKitGTK: an offscreen view with a context of its own, in memory
//! only. It loads the page of the app's own window, so the frame's flags and the content policy
//! are the ones the person gets, and what the app saves stays in that page.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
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

use super::Look;

/// Longest one opening may take beyond a second for each step and the time its steps hold a key;
/// past it the page is ended where it is.
const LIMIT: Duration = Duration::from_secs(40);
/// Longest all steps of one opening may hold a key.
const HOLDING: f64 = 40.0;
/// Time a page gets to load and draw.
const LOAD: Duration = Duration::from_millis(3_000);
/// Longest a step may take beyond the time it holds a key, and the time a page gets to react.
const STEP: Duration = Duration::from_secs(3);
const REACT: Duration = Duration::from_millis(350);
/// Longest a key is held.
const HELD: f64 = 8.0;
const WIDTH: i32 = 1_280;
const HEIGHT: i32 = 800;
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

/// Where the bundled libraries are read: the app's embedded files.
type Assets = Rc<dyn Fn(&str) -> Option<Vec<u8>>>;

pub(super) async fn look(
    app: &tauri::AppHandle,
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
            let looking = both(&config_dir, &id, &steps, &assets);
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

/// The app in its frame and, where that hid the text of an error, once more as a page, for the text.
async fn both(config_dir: &Path, id: &str, steps: &[Value], assets: &Assets) -> Look {
    let mut look = open(config_dir, id, steps, As::Framed, assets).await;
    if look.reports.iter().any(|r| r["error"] == HIDDEN) {
        let page = open(config_dir, id, steps, As::Page, assets).await;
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

async fn open(config_dir: &Path, id: &str, steps: &[Value], how: As, assets: &Assets) -> Look {
    let look = Rc::new(RefCell::new(Look::default()));
    let view = view(config_dir, look.clone(), how, assets.clone());
    let window = gtk::OffscreenWindow::new();
    window.add(&view);
    window.show_all();
    let _window = Window(window);
    view.load_uri(&match how {
        As::Framed => format!("{SCHEME}://{WINDOW}/app-window.html?id={id}"),
        As::Page => format!("{SCHEME}://localhost/{id}/"),
    });
    let work = async {
        glib::timeout_future(LOAD).await;
        picture(&view, &look).await;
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
            let before = if used { seen(&view).await } else { None };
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
                share = share.max(differs(&view, &before).await);
            }
            glib::timeout_future(REACT).await;
            if used {
                // What a step does may be over before it ends, or come a little later.
                share = share.max(differs(&view, &before).await);
                look.borrow_mut().changed.push((n, share));
            }
        }
        tell(&view, how, &json!({ "cortex": "read" }));
        glib::timeout_future(REACT).await;
        if !steps.is_empty() {
            picture(&view, &look).await;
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

/// Seconds that `step` holds a key.
fn held(step: &Value) -> f64 {
    let seconds = step["seconds"].as_f64().or(step["wait"].as_f64());
    seconds.unwrap_or(0.0).clamp(0.0, HELD)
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

async fn picture(view: &WebView, look: &Rc<RefCell<Look>>) {
    let shot = view.snapshot_future(SnapshotRegion::Visible, SnapshotOptions::NONE);
    let Ok(surface) = shot.await else { return };
    let Some(whole) = gtk::gdk::pixbuf_get_from_surface(&surface, 0, 0, WIDTH, HEIGHT) else {
        return;
    };
    let whole = pixels(&whole);
    let blank = one_colour(&whole);
    let Some(jpeg) = jpeg(&whole) else { return };
    let mut look = look.borrow_mut();
    look.blank |= look.pictures.is_empty() && blank;
    look.pictures.push(jpeg);
}

/// What the view shows now.
async fn seen(view: &WebView) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let shot = view.snapshot_future(SnapshotRegion::Visible, SnapshotOptions::NONE);
    gtk::gdk::pixbuf_get_from_surface(&shot.await.ok()?, 0, 0, WIDTH, HEIGHT)
}

/// The share of the picture that is no longer as in `before`.
async fn differs(view: &WebView, before: &Option<gtk::gdk_pixbuf::Pixbuf>) -> f64 {
    let Some(before) = before else { return 0.0 };
    match seen(view).await {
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

fn pixels(picture: &gtk::gdk_pixbuf::Pixbuf) -> image::RgbImage {
    let (row, step) = (picture.rowstride() as usize, picture.n_channels() as usize);
    let bytes = picture.read_pixel_bytes();
    let (width, height) = (picture.width() as u32, picture.height() as u32);
    image::RgbImage::from_fn(width, height, |x, y| {
        let at = y as usize * row + x as usize * step;
        let colour = bytes.get(at..at + 3).unwrap_or(&[0; 3]);
        image::Rgb([colour[0], colour[1], colour[2]])
    })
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

fn view(config_dir: &Path, look: Rc<RefCell<Look>>, how: As, assets: Assets) -> WebView {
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
    context.register_uri_scheme(SCHEME, move |request| serve(&dir, &assets, request));

    let noted = look.clone();
    let scripts = UserContentManager::new();
    scripts.register_script_message_handler_in_world(WORLD, WORLD);
    scripts.connect_script_message_received(Some(WORLD), move |_, message| {
        let Some(text) = message.js_value().map(|v| v.to_string()) else {
            return;
        };
        let mut look = look.borrow_mut();
        if look.reports.len() < REPORTS {
            look.reports.extend(serde_json::from_str::<Value>(&text));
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

/// The same answer the app's own protocol gives, headers and all, with nothing saved yet.
fn serve(config_dir: &Path, assets: &Assets, request: &URISchemeRequest) {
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
            super::super::storage::served_empty(config_dir, path, page)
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
        let assets: Assets = Rc::new(|path| {
            if path == "vendor/chart.js" {
                return Some(b"var cortexChart='built in';".to_vec());
            }
            // The built interface, as the app has it (`npm run build:webview`).
            std::fs::read(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("dist")
                    .join(path),
            )
            .ok()
        });
        let look =
            glib::MainContext::default().block_on(both(dir.path(), &app.id, &steps, &assets));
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
            "gave [\"BODY\"]",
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
        let look = glib::MainContext::default().block_on(both(dir.path(), &app.id, &[], &assets));
        let found = super::super::faults(&look);
        assert!(found.iter().any(|f| f.contains("rooms")), "{found:?}");
    }
}
