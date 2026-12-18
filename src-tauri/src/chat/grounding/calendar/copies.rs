//! A local copy of each linked calendar, so the Hoje screen lists today's events without the
//! network. A link is fetched only when the person or the assistant reads it on purpose (the
//! `calendar_events` tool, saving in Ligações, or "Refresh" on Hoje); each successful read keeps
//! its text here. A calendar that is a file on this computer is read where it is, never copied.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use super::{fetch, load, occurrences, parse_ics, Settings};
use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;

/// The largest calendar kept, so one huge export does not weigh on every start of Hoje.
const LARGEST_COPY: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Copy {
    text: String,
    read_at: DateTime<Utc>,
}

/// The copies by the link they came from.
type Copies = BTreeMap<String, Copy>;

/// Sealed like the list of calendars: it is the person's agenda.
const COPIES_FILE: SettingsFile<Copies> = SettingsFile::sealed("chat/calendar-copies.json");

/// Whether a location is a link (fetched over the network), not a file on this computer.
fn is_link(location: &str) -> bool {
    let l = location.trim();
    ["https://", "http://", "webcal://"]
        .iter()
        .any(|p| l.starts_with(p))
}

/// Reads a calendar source as `fetch` does and, for a link, keeps the text as its copy.
pub(crate) async fn read_and_keep(config_dir: &Path, location: &str) -> Result<String, ChatError> {
    let text = fetch(location).await?;
    if is_link(location) && text.len() <= LARGEST_COPY {
        let mut copies = COPIES_FILE.load(config_dir);
        copies.insert(
            location.trim().to_string(),
            Copy {
                text: text.clone(),
                read_at: Utc::now(),
            },
        );
        // A copy that cannot be saved only means Hoje shows the older one.
        let _ = COPIES_FILE.save(config_dir, &copies);
    }
    Ok(text)
}

/// Drops the copies of links no longer in `settings`, so a removed calendar leaves nothing behind.
pub(crate) fn keep_only(config_dir: &Path, settings: &Settings) {
    let mut copies = COPIES_FILE.load(config_dir);
    let before = copies.len();
    copies.retain(|location, _| {
        settings
            .calendars
            .iter()
            .any(|c| c.location.trim() == location)
    });
    if copies.len() != before {
        let _ = COPIES_FILE.save(config_dir, &copies);
    }
}

/// One of today's events as Hoje shows it: no notes, no place, no attendees.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct TodayEvent {
    pub title: String,
    /// The calendar's name, as the person gave it in Ligações.
    pub calendar: String,
    /// When it starts; for a day-long event, the start of the window.
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub at: DateTime<Utc>,
    pub all_day: bool,
}

/// Today's events from the calendars, read from this computer only.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct TodayCalendar {
    /// Whether any calendar is set up: with none, Hoje shows no calendar at all.
    pub connected: bool,
    pub events: Vec<TodayEvent>,
    /// When the oldest copy of a linked calendar was read; `None` when no link has a copy.
    #[cfg_attr(feature = "typescript", ts(type = "string | null"))]
    pub links_read_at: Option<DateTime<Utc>>,
    /// Linked calendars not read yet, so not shown: "Refresh" reads them.
    pub links_unread: u32,
}

/// The text of one calendar without the network: a file where it is, a link from its copy.
/// `None` for a link with no copy yet, or a file that cannot be read.
fn local_text(location: &str, copies: &Copies, out: &mut TodayCalendar) -> Option<String> {
    if !is_link(location) {
        let path = location.strip_prefix("file://").unwrap_or(location);
        return crate::chat::at_rest::read_to_string(path).ok();
    }
    let Some(copy) = copies.get(location) else {
        out.links_unread += 1;
        return None;
    };
    out.links_read_at = Some(
        out.links_read_at
            .map_or(copy.read_at, |t| t.min(copy.read_at)),
    );
    Some(copy.text.clone())
}

/// The events between `from` and `to` (today, in local time) from the calendar files and the
/// copies of the links, the day-long events of `day` first, then by time. Never fetches.
pub(crate) fn today(
    config_dir: &Path,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    day: NaiveDate,
) -> TodayCalendar {
    let settings = load(config_dir);
    let copies = COPIES_FILE.load(config_dir);
    let mut out = TodayCalendar {
        connected: !settings.calendars.is_empty(),
        ..TodayCalendar::default()
    };
    let day_text = day.format("%Y-%m-%d").to_string();
    for cal in &settings.calendars {
        let Some(text) = local_text(cal.location.trim(), &copies, &mut out) else {
            continue;
        };
        // A day-long event is stored at midnight UTC: look a day either side and keep the
        // ones dated `day`, whatever the computer's zone.
        let found = occurrences(
            &cal.name,
            &parse_ics(&text),
            from - Duration::days(1),
            to + Duration::days(1),
            "",
        );
        for o in found {
            let keep = if o.all_day {
                o.start == day_text
            } else {
                o.at >= from && o.at <= to
            };
            if keep {
                out.events.push(TodayEvent {
                    title: o.title,
                    calendar: o.calendar,
                    at: if o.all_day { from } else { o.at },
                    all_day: o.all_day,
                });
            }
        }
    }
    out.events.sort_by_key(|e| (!e.all_day, e.at));
    out
}

/// Reads every linked calendar again, on the person's request ("Refresh" on Hoje); returns
/// the ones that could not be read.
pub(crate) async fn refresh(config_dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for cal in load(config_dir).calendars {
        if !is_link(&cal.location) {
            continue;
        }
        if let Err(e) = read_and_keep(config_dir, &cal.location).await {
            problems.push(format!("{}: {e}", cal.name));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::calendar::{save, Source};
    use chrono::TimeZone;

    fn window(y: i32, m: u32, d: u32) -> (DateTime<Utc>, DateTime<Utc>, NaiveDate) {
        let from = Utc.with_ymd_and_hms(y, m, d, 0, 0, 0).unwrap();
        (
            from,
            from + Duration::seconds(86_399),
            NaiveDate::from_ymd_opt(y, m, d).unwrap(),
        )
    }

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Dentist\r\nDTSTART:20261217T100000Z\r\nDTEND:20261217T110000Z\r\nDESCRIPTION:Bring the card\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20261217\r\nDTEND;VALUE=DATE:20261218\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSUMMARY:Tomorrow\r\nDTSTART:20261218T100000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    fn sources(dir: &Path, calendars: Vec<Source>) {
        save(
            dir,
            &Settings {
                calendars,
                contacts: vec![],
            },
        )
        .unwrap();
    }

    #[test]
    fn no_calendar_is_not_connected() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to, day) = window(2026, 12, 17);
        assert_eq!(today(dir.path(), from, to, day), TodayCalendar::default());
    }

    #[test]
    fn a_file_is_read_in_place_with_only_titles() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("agenda.ics");
        std::fs::write(&file, ICS).unwrap();
        sources(
            dir.path(),
            vec![Source {
                name: "Casa".into(),
                location: file.to_string_lossy().into(),
            }],
        );
        let (from, to, day) = window(2026, 12, 17);
        let got = today(dir.path(), from, to, day);
        assert!(got.connected);
        let titles: Vec<_> = got
            .events
            .iter()
            .map(|e| (e.title.as_str(), e.all_day))
            .collect();
        // The day-long event first, then the timed one; tomorrow's is not today's.
        assert_eq!(titles, [("Holiday", true), ("Dentist", false)]);
        assert!(!serde_json::to_string(&got)
            .unwrap()
            .contains("Bring the card"));
        assert_eq!(got.links_unread, 0);
    }

    #[test]
    fn a_link_shows_only_its_copy_and_is_never_fetched() {
        let dir = tempfile::tempdir().unwrap();
        // An address that cannot answer: `today` is not async and reaches no client, so an
        // event can only come from the copy.
        let link = "https://calendar.invalid/private.ics";
        sources(
            dir.path(),
            vec![Source {
                name: "Work".into(),
                location: link.into(),
            }],
        );
        let (from, to, day) = window(2026, 12, 17);
        let unread = today(dir.path(), from, to, day);
        assert!(unread.connected && unread.events.is_empty());
        assert_eq!(unread.links_unread, 1);
        let read_at = Utc.with_ymd_and_hms(2026, 12, 17, 7, 0, 0).unwrap();
        let copies = Copies::from([(
            link.to_string(),
            Copy {
                text: ICS.into(),
                read_at,
            },
        )]);
        COPIES_FILE.save(dir.path(), &copies).unwrap();
        let got = today(dir.path(), from, to, day);
        assert_eq!(got.events.len(), 2);
        assert_eq!(got.links_read_at, Some(read_at));
        assert_eq!(got.links_unread, 0);
    }

    #[test]
    fn removing_a_calendar_drops_its_copy() {
        let dir = tempfile::tempdir().unwrap();
        let read_at = Utc::now();
        let copies = Copies::from([
            (
                "https://a.invalid/a.ics".to_string(),
                Copy {
                    text: ICS.into(),
                    read_at,
                },
            ),
            (
                "https://b.invalid/b.ics".to_string(),
                Copy {
                    text: ICS.into(),
                    read_at,
                },
            ),
        ]);
        COPIES_FILE.save(dir.path(), &copies).unwrap();
        let kept = Settings {
            calendars: vec![Source {
                name: "A".into(),
                location: "https://a.invalid/a.ics".into(),
            }],
            contacts: vec![],
        };
        keep_only(dir.path(), &kept);
        assert_eq!(
            COPIES_FILE.load(dir.path()).keys().collect::<Vec<_>>(),
            ["https://a.invalid/a.ics"]
        );
    }
}
