//! Who may capture the mouse (a first-person game in a mini app).
//!
//! The frame's sandbox says which pages may ask: only apps made in Cortex (`frame-sandbox.ts`).
//! WebKitGTK grants every such request, and its own rule, that the request comes from a gesture,
//! is not enough to keep the way out open: the Esc that releases the mouse counts as one, so an
//! app could take it back at once, and a page that released it itself may ask again with no
//! gesture at all. So a request is granted only right after a real start by the person in the
//! window (a click, a tap, or Enter or Space, which press the focused button), and Esc forgets
//! it. GTK's events are the person's own: no page can make one up.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::gdk::keys::{constants as keys, Key};
use log::warn;
use tauri::WebviewWindow;

/// How long after a start the mouse may be captured: the time for the page to hear it and ask.
const AFTER_CLICK: Duration = Duration::from_secs(2);

/// The last start not yet cancelled by Esc.
#[derive(Default)]
struct LastClick(Cell<Option<Instant>>);

impl LastClick {
    /// Takes note of a key: Enter and Space start, Esc forgets, no other key counts.
    fn pressed(&self, key: Key, at: Instant) {
        if key == keys::Escape {
            self.escaped();
        } else if key == keys::Return || key == keys::KP_Enter || key == keys::space {
            self.clicked(at);
        }
    }

    fn clicked(&self, at: Instant) {
        self.0.set(Some(at));
    }

    fn escaped(&self) {
        self.0.set(None);
    }

    fn allows(&self, at: Instant) -> bool {
        self.0
            .get()
            .is_some_and(|click| at.saturating_duration_since(click) <= AFTER_CLICK)
    }
}

/// Answers the window's pointer lock requests, and nothing else: every other permission keeps
/// whatever answers it today.
pub(crate) fn install(window: &WebviewWindow) {
    use gtk::prelude::WidgetExt as _;
    use webkit2gtk::glib::prelude::*;
    use webkit2gtk::{PermissionRequestExt, WebViewExt as _};

    if let Err(e) = window.with_webview(|webview| {
        let view = webview.inner();
        let last = Rc::new(LastClick::default());
        let click = last.clone();
        view.connect_button_press_event(move |_, _| {
            click.clicked(Instant::now());
            gtk::glib::Propagation::Proceed
        });
        let key = last.clone();
        let touch = last.clone();
        view.connect_key_press_event(move |_, event| {
            key.pressed(event.keyval(), Instant::now());
            gtk::glib::Propagation::Proceed
        });
        // A touch screen's tap reaches the page as touches, not as a button press.
        view.connect_touch_event(move |_, event| {
            if event.event_type() == gtk::gdk::EventType::TouchEnd {
                touch.clicked(Instant::now());
            }
            gtk::glib::Propagation::Proceed
        });
        view.connect_permission_request(move |_, request| {
            if !request.is::<webkit2gtk::PointerLockPermissionRequest>() {
                return false;
            }
            if last.allows(Instant::now()) {
                request.allow();
            } else {
                request.deny();
            }
            true
        });
    }) {
        warn!("could not hook pointer lock permissions: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_is_captured_only_right_after_a_click() {
        let (last, start) = (LastClick::default(), Instant::now());
        assert!(!last.allows(start), "nothing was clicked");
        last.clicked(start);
        assert!(last.allows(start + Duration::from_millis(100)));
        assert!(!last.allows(start + Duration::from_secs(3)), "long after");
    }

    #[test]
    fn esc_forgets_the_click_until_the_next_one() {
        let (last, start) = (LastClick::default(), Instant::now());
        last.clicked(start);
        last.escaped();
        assert!(!last.allows(start + Duration::from_millis(100)));
        last.clicked(start + Duration::from_secs(1));
        assert!(last.allows(start + Duration::from_secs(1)));
    }

    #[test]
    fn enter_and_space_start_as_a_click_does_and_no_other_key() {
        let start = Instant::now();
        for key in [keys::Return, keys::KP_Enter, keys::space] {
            let last = LastClick::default();
            last.pressed(key, start);
            assert!(last.allows(start));
            last.pressed(keys::Escape, start);
            assert!(!last.allows(start));
        }
        let last = LastClick::default();
        for key in [keys::w, keys::Tab, keys::Up, keys::Shift_L] {
            last.pressed(key, start);
        }
        assert!(!last.allows(start));
    }
}
