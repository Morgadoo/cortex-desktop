//! What this computer says about writing times: the region of its clock and whether that clock
//! counts 12 or 24 hours. The interface writes times in its own language (`core/locale.ts`) and
//! uses these for what the language cannot say.

/// The computer's own way of writing times, as far as it can be known.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct SystemClock {
    /// The region its times follow, as a language tag (`pt-PT`); none when it names no region.
    pub region: Option<String>,
    /// 24 hours (true) or 12, when the person chose one in the desktop's settings.
    pub hours24: Option<bool>,
}

/// Reads the clock's region from the environment and its hours from the desktop. GTK's settings
/// belong to the main thread, where Tauri runs the command that asks.
pub fn read() -> SystemClock {
    SystemClock {
        region: region_of(|name| std::env::var(name).ok()),
        hours24: desktop_format().as_deref().and_then(hours24_of),
    }
}

/// The first of the variables that decide how times are written which is set, as a language tag:
/// `pt_PT.UTF-8` is `pt-PT`. `C` and `POSIX` name no region.
fn region_of(variable: impl Fn(&str) -> Option<String>) -> Option<String> {
    let set = ["LC_ALL", "LC_TIME", "LANG"]
        .into_iter()
        .find_map(|name| variable(name).filter(|value| !value.is_empty()))?;
    let name = set.split(['.', '@']).next().unwrap_or_default();
    let (language, region) = name.split_once('_')?;
    let letters = |part: &str| (2..=3).contains(&part.len()) && part.is_ascii();
    (letters(language) && letters(region)).then(|| format!("{language}-{region}"))
}

fn hours24_of(format: &str) -> Option<bool> {
    match format {
        "24h" => Some(true),
        "12h" => Some(false),
        _ => None,
    }
}

/// The desktop's clock format, only when the person chose it: its default says nothing about
/// them. GNOME's setting, which other desktops keep too when they use its settings.
#[cfg(target_os = "linux")]
fn desktop_format() -> Option<String> {
    use gtk::gio::{prelude::SettingsExt, Settings, SettingsSchemaSource};

    const SCHEMA: &str = "org.gnome.desktop.interface";
    const KEY: &str = "clock-format";
    // Asking for a schema or a key that is not installed would end the program.
    let schema = SettingsSchemaSource::default()?.lookup(SCHEMA, true)?;
    if !schema.has_key(KEY) {
        return None;
    }
    Settings::new(SCHEMA)
        .user_value(KEY)?
        .str()
        .map(str::to_string)
}

#[cfg(not(target_os = "linux"))]
fn desktop_format() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(set: &[(&str, &str)]) -> Option<String> {
        region_of(|name| {
            set.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn the_region_is_the_one_times_follow() {
        let mixed = [("LANG", "en_US.UTF-8"), ("LC_TIME", "pt_PT.UTF-8")];
        assert_eq!(region(&mixed).as_deref(), Some("pt-PT"));
        assert_eq!(region(&mixed[..1]).as_deref(), Some("en-US"));
        let all = [("LC_ALL", "de_AT@euro"), ("LC_TIME", "pt_PT.UTF-8")];
        assert_eq!(region(&all).as_deref(), Some("de-AT"));
        // An empty variable is as good as none.
        let empty = [("LC_ALL", ""), ("LANG", "pt_BR")];
        assert_eq!(region(&empty).as_deref(), Some("pt-BR"));
    }

    #[test]
    fn a_computer_that_names_no_region_says_nothing() {
        for value in ["C", "C.UTF-8", "POSIX", "pt", "x_y", "language_region"] {
            assert_eq!(region(&[("LANG", value)]), None, "{value}");
        }
        assert_eq!(region(&[]), None);
    }

    #[test]
    fn only_a_choice_of_hours_counts() {
        assert_eq!(hours24_of("24h"), Some(true));
        assert_eq!(hours24_of("12h"), Some(false));
        assert_eq!(hours24_of(""), None);
    }
}
