//! The interface in other languages (LibreChat's multilingual UI).
//!
//! `i18n/catalog.json` lists the interface's English strings (built from the page's source by
//! `scripts/ui-strings.mjs`). Portuguese, Spanish, French and German translations of the whole
//! catalog ship with the app (`i18n/<code>.json`, made with `scripts/translate_ui.py`). For the
//! other languages, or strings added since, the user's own model can translate what is missing;
//! that is kept per language in `chat/ui-translations/<code>.json`, so it is asked only once.
//!
//! Only catalog strings are ever sent: no messages, titles, names or anything the user typed.

use crate::chat::error::ChatError;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rig_core::completion::message::Message;
use rig_core::completion::CompletionRequest;

/// Languages the interface can be shown in, by code, with their own names.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("pt", "Português"),
    ("es", "Español"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("it", "Italiano"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("ja", "日本語"),
    ("zh", "中文"),
    ("ar", "العربية"),
    ("he", "עברית"),
];

/// Strings per request: enough to be quick, small enough for any model.
const BATCH: usize = 120;

const CATALOG: &str = include_str!("../../../i18n/catalog.json");

/// The languages whose translations ship with the app.
const SHIPPED: [&str; 5] = ["pt", "es", "fr", "de", "ar"];

/// The translations that ship with the app.
fn bundled(code: &str) -> Option<&'static str> {
    match code {
        "pt" => Some(include_str!("../../../i18n/pt.json")),
        "es" => Some(include_str!("../../../i18n/es.json")),
        "fr" => Some(include_str!("../../../i18n/fr.json")),
        "de" => Some(include_str!("../../../i18n/de.json")),
        "ar" => Some(include_str!("../../../i18n/ar.json")),
        _ => None,
    }
}

pub(in crate::chat::ui) fn catalog() -> Vec<String> {
    serde_json::from_str(CATALOG).unwrap_or_default()
}

/// What a person reads of the catalog. It also lists names and search words of the page that no
/// shipped language translates ("Enter", "page:{0}"): nothing is missing where they are.
fn texts() -> Vec<String> {
    let shipped: Vec<BTreeMap<String, serde::de::IgnoredAny>> = SHIPPED
        .iter()
        .filter_map(|code| serde_json::from_str(bundled(code)?).ok())
        .collect();
    let mut texts = catalog();
    texts.retain(|s| shipped.iter().any(|map| map.contains_key(s)));
    texts
}

/// How much of the interface's text a language covers.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub known: usize,
    pub total: usize,
}

pub(in crate::chat) fn coverage(config_dir: &Path, code: &str) -> Coverage {
    let all = translations(config_dir, code);
    let texts = texts();
    Coverage {
        known: texts.iter().filter(|s| all.contains_key(*s)).count(),
        total: texts.len(),
    }
}

/// Everything known for `code`: the bundled translations, then the model's for the rest.
pub(in crate::chat) fn translations(config_dir: &Path, code: &str) -> BTreeMap<String, String> {
    let mut all = load(config_dir, code);
    if let Some(text) = bundled(code) {
        let shipped: BTreeMap<String, String> = serde_json::from_str(text).unwrap_or_default();
        all.extend(shipped);
    }
    all
}

fn path(config_dir: &Path, code: &str) -> Option<PathBuf> {
    LANGUAGES.iter().any(|(c, _)| *c == code).then(|| {
        config_dir
            .join("chat")
            .join("ui-translations")
            .join(format!("{code}.json"))
    })
}

/// The language the app's window is shown in, as it last asked for its translations ('' is
/// English): what the backend writes in when no window is there to say, such as the report of a
/// scheduled agent run (R6.8).
#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Shown {
    code: String,
}

const SHOWN: crate::support::settings_file::SettingsFile<Shown> =
    crate::support::settings_file::SettingsFile::sealed("chat/ui-language.json");

/// Keeps `code` as the language the window is shown in, when it changed.
pub(in crate::chat) fn remember_shown(config_dir: &Path, code: &str) {
    let shown = Shown { code: code.into() };
    if SHOWN.load(config_dir) != shown {
        if let Err(e) = SHOWN.save(config_dir, &shown) {
            log::warn!("the interface's language not kept: {e}");
        }
    }
}

/// The code of the language the window was last shown in (`pt`, `en`…); empty before it was.
pub(crate) fn shown_code(config_dir: &Path) -> String {
    SHOWN.load(config_dir).code
}

/// Interface text in the language the window was last shown in: `ui_text("Result")` gives its
/// translation, or the English when there is none. Its literals are catalog strings
/// (`scripts/ui-strings.mjs` collects the literal of every `ui_text` call in the backend).
pub(crate) fn shown_text(config_dir: &Path) -> impl Fn(&str) -> String {
    let all = translations(config_dir, &SHOWN.load(config_dir).code);
    move |english| all.get(english).cloned().unwrap_or_else(|| english.into())
}

/// [`shown_text`] for a start that stops before the data is opened: where the language cannot be
/// read, or was never kept, it is the system's.
pub(crate) fn text_before_data(config_dir: &Path) -> impl Fn(&str) -> String {
    let kept = SHOWN.path(config_dir).is_file();
    let code = match SHOWN.try_load(config_dir) {
        Ok(shown) if kept => shown.code,
        _ => ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|locale| !locale.is_empty())
            .map_or_else(String::new, |locale| language_of(&locale)),
    };
    let all = translations(config_dir, &code);
    move |english| all.get(english).cloned().unwrap_or_else(|| english.into())
}

/// The language in a locale such as `pt_PT.UTF-8`.
fn language_of(locale: &str) -> String {
    let end = locale.find(['_', '.', '@']).unwrap_or(locale.len());
    locale[..end].into()
}

/// `english`, then its translation in each language that has one, for finding what the app named
/// while the window was in another language.
pub(in crate::chat) fn in_every_language(config_dir: &Path, english: &str) -> Vec<String> {
    let translated = LANGUAGES
        .iter()
        .filter_map(|(code, _)| translations(config_dir, code).remove(english));
    std::iter::once(english.to_string())
        .chain(translated)
        .collect()
}

/// What to do about the keychain, in the window's language.
pub(in crate::chat) fn keychain_help(
    dir: &Path,
    reason: crate::chat::at_rest::LockReason,
) -> String {
    use crate::chat::at_rest::LockReason;
    let ui_text = shown_text(dir);
    // One line each: `scripts/ui-strings.mjs` reads the literal for the translation catalog.
    #[rustfmt::skip]
    let text = match reason {
        LockReason::DefaultMissing => ui_text("Cortex could not find a default keychain. In your system’s password manager, create or choose a keychain, set it as the default, unlock it and try again."),
        LockReason::Unavailable => ui_text("Cortex cannot access your system’s keychain. Make sure it is running and unlocked, then try again."),
        LockReason::KeyMissing => ui_text("The key that opens your encrypted data is not in your system’s keychain. Unlock your password manager, or restore the keychain from a backup, then try again."),
        LockReason::WrongKey => ui_text("The key in your system’s keychain does not open your encrypted data. Restore the keychain you used before, then try again."),
    };
    text
}

/// What has been translated for `code` so far.
pub(in crate::chat::ui) fn load(config_dir: &Path, code: &str) -> BTreeMap<String, String> {
    path(config_dir, code)
        .and_then(|p| crate::chat::at_rest::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save(config_dir: &Path, code: &str, map: &BTreeMap<String, String>) -> Result<(), ChatError> {
    let p = path(config_dir, code).ok_or_else(not_offered)?;
    Ok(crate::chat::store::write_json(&p, map)?)
}

fn not_offered() -> ChatError {
    ChatError::Invalid("That language is not offered.".into())
}

/// The `{n}` placeholders of `s`, a plural expression's `{n, plural, …}` counted as `{n}`.
fn placeholders(s: &str) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for (start, _) in s.match_indices('{') {
        let rest = &s[start + 1..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && matches!(rest[digits..].chars().next(), Some('}' | ',')) {
            out.insert(format!("{{{}}}", &rest[..digits]));
        }
    }
    out
}

/// The slot a plural expression (`{0, plural, one {…} other {…}}`) counts with, if it is one.
fn plural_slot(s: &str) -> Option<String> {
    let rest = s.trim_start().strip_prefix('{')?;
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let after = rest[digits..].trim_start().strip_prefix(',')?;
    (digits > 0 && after.trim_start().starts_with("plural"))
        .then(|| format!("{{{}}}", &rest[..digits]))
}

/// A translation keeps every `{n}` placeholder of the original, and no others. A plural
/// expression may name a count the English sentence leaves out ("Opened once").
pub(in crate::chat::ui) fn keeps_placeholders(original: &str, translated: &str) -> bool {
    let wanted = placeholders(original);
    let mut got = placeholders(translated);
    if let Some(slot) = plural_slot(translated) {
        if !wanted.contains(&slot) {
            got.remove(&slot);
        }
    }
    wanted == got
}

/// Reads the model's reply: a JSON object from each original to its translation. Entries that
/// are missing, empty or lose a placeholder are dropped.
pub(in crate::chat::ui) fn parse_reply(reply: &str, asked: &[String]) -> BTreeMap<String, String> {
    let Some(start) = reply.find('{') else {
        return BTreeMap::new();
    };
    let Some(end) = reply.rfind('}') else {
        return BTreeMap::new();
    };
    let Ok(map) = serde_json::from_str::<BTreeMap<String, String>>(&reply[start..=end]) else {
        return BTreeMap::new();
    };
    map.into_iter()
        .filter(|(k, v)| asked.contains(k) && !v.trim().is_empty() && keeps_placeholders(k, v))
        .collect()
}

/// Translates the catalog strings not yet known for `code` with `model`.
pub(in crate::chat) async fn translate(
    config_dir: &Path,
    model: &str,
    code: &str,
) -> Result<Coverage, ChatError> {
    let (_, name) = LANGUAGES
        .iter()
        .find(|(c, _)| *c == code)
        .ok_or_else(not_offered)?;
    let mut known = load(config_dir, code);
    let all = translations(config_dir, code);
    let mut wanted: Vec<String> = texts()
        .into_iter()
        .filter(|s| !all.contains_key(s))
        .collect();
    wanted.sort();
    wanted.dedup();
    for batch in wanted.chunks(BATCH) {
        let list = serde_json::to_string_pretty(batch).unwrap_or_default();
        let prompt = format!(
            "Translate these user-interface strings of a desktop AI assistant app called Cortex from English into {name} ({code}). \
             Use the usual words of desktop software in that language, the same tone (short, plain, friendly), and keep \
             each string's capitalisation style, punctuation and length close to the original. Keep `{{0}}`-style \
             placeholders, product names (Cortex, Markdown, MCP, OpenAPI, GitHub, Python…), keyboard keys and code \
             exactly as they are. Reply with one JSON object mapping each original string to its translation, and \
             nothing else.\n\n{list}"
        );
        let request = CompletionRequest::new(Message::user(prompt)).max_tokens(16_000u64);
        let reply = crate::chat::engine::ask_text(config_dir, model, request, 180).await?;
        let got = parse_reply(&reply, batch);
        if got.is_empty() {
            return Err(ChatError::Model(
                "its translation could not be read; try another model.".into(),
            ));
        }
        known.extend(got);
        save(config_dir, code, &known)?;
    }
    Ok(coverage(config_dir, code))
}

/// Where a sentence the backend sends is missing: the page's catalog (`en`) or a shipped
/// language. Tests use it so that such a sentence and the page's list cannot drift apart.
#[cfg(test)]
pub(in crate::chat) fn untranslated(english: &str) -> Vec<&'static str> {
    let listed = catalog().iter().any(|s| s == english);
    let shipped = |code: &str| -> BTreeMap<String, String> {
        serde_json::from_str(bundled(code).unwrap()).unwrap()
    };
    let missing = SHIPPED
        .into_iter()
        .filter(|code| !shipped(code).contains_key(english));
    (!listed)
        .then_some("en")
        .into_iter()
        .chain(missing)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keychain_help_names_the_cause_without_the_diagnostic() {
        use crate::chat::at_rest::LockReason;
        let dir = tempfile::tempdir().unwrap();
        let missing = keychain_help(dir.path(), LockReason::DefaultMissing);
        let unavailable = keychain_help(dir.path(), LockReason::Unavailable);
        assert!(missing.contains("default keychain"), "{missing}");
        assert!(
            unavailable.contains("running and unlocked"),
            "{unavailable}"
        );
        assert!(!missing.contains("no result") && !unavailable.contains("no result"));
        for (reason, says) in [
            (LockReason::KeyMissing, "is not in your system’s keychain"),
            (LockReason::WrongKey, "does not open your encrypted data"),
        ] {
            let help = keychain_help(dir.path(), reason);
            assert!(help.contains(says), "{help}");
        }
    }

    /// The card shows a service's error as the app's own sentence: the page must list the
    /// kernel's sentences, and every language must have them.
    #[test]
    fn provider_error_sentences_are_listed_and_translated() {
        let page = include_str!("../../../../webview/pages/app/chat/error-text.ts");
        for sentence in cortex_kernel::provider_error::SENTENCES {
            assert!(page.contains(&format!("'{sentence}'")), "{sentence}");
            assert_eq!(untranslated(sentence), Vec::<&str>::new(), "{sentence}");
        }
        let quiet = cortex_kernel::provider_error::HERE_QUIET;
        for shown in ["{0} The reply is continuing with {1}.", quiet] {
            assert_eq!(untranslated(shown), Vec::<&str>::new(), "{shown}");
        }
    }

    #[test]
    fn placeholders_must_survive() {
        assert!(keeps_placeholders(
            "{0} conversations, {1} MB",
            "{0} conversas, {1} MB"
        ));
        assert!(!keeps_placeholders("{0} conversations", "conversas"));
        assert!(!keeps_placeholders("Save", "Guardar {0}"));
        assert!(
            keeps_placeholders("Use {name}", "Usar {nome}"),
            "only numbered placeholders count"
        );
    }

    #[test]
    fn plural_expressions_keep_their_count() {
        let pt = "{0, plural, one {# ferramenta} many {# de ferramentas} other {# ferramentas}}";
        assert!(keeps_placeholders("{0} tools", pt));
        assert!(keeps_placeholders("{0} tool", pt));
        assert!(keeps_placeholders(
            "Opened once",
            "{0, plural, one {Aberto uma vez} other {Aberto # vezes}}"
        ));
        assert!(keeps_placeholders(
            "{0} files in {1}",
            "{0, plural, one {# ficheiro em {1}} other {# ficheiros em {1}}}"
        ));
        assert!(!keeps_placeholders(
            "{0} files in {1}",
            "{0, plural, one {# ficheiro} other {# ficheiros}}"
        ));
    }

    #[test]
    fn replies_are_read_strictly() {
        let asked = vec![
            "Save".to_string(),
            "{0} sent".to_string(),
            "Cancel".to_string(),
        ];
        let reply = "Here you go:\n```json\n{\"Save\": \"Guardar\", \"{0} sent\": \"enviados\", \"Cancel\": \"\", \"Other\": \"Outro\"}\n```";
        let got = parse_reply(reply, &asked);
        assert_eq!(got.len(), 1);
        assert_eq!(got["Save"], "Guardar");
        assert!(parse_reply("no json", &asked).is_empty());
    }

    #[test]
    fn the_bundled_languages_cover_the_catalog() {
        let catalog = catalog();
        assert!(catalog.len() > 1000);
        for code in SHIPPED {
            let map: BTreeMap<String, String> =
                serde_json::from_str(bundled(code).unwrap()).unwrap();
            let covered = catalog.iter().filter(|s| map.contains_key(*s)).count();
            assert!(
                covered * 100 >= catalog.len() * 97,
                "{code}: {covered} of {}",
                catalog.len()
            );
            for (en, tr) in &map {
                assert!(keeps_placeholders(en, tr), "{code}: {en} → {tr}");
            }
        }
    }

    #[test]
    fn a_shipped_language_has_nothing_left_to_translate() {
        let dir = tempfile::tempdir().unwrap();
        for code in SHIPPED {
            let Coverage { known, total } = coverage(dir.path(), code);
            assert_eq!(known, total, "{code} lacks a text another language has");
        }
        let other = coverage(dir.path(), "it");
        assert!(other.known == 0 && other.total > 1000, "{other:?}");
    }

    #[test]
    fn only_offered_languages_are_stored() {
        let dir = tempfile::tempdir().unwrap();
        assert!(save(dir.path(), "../x", &BTreeMap::new()).is_err());
        let mut m = BTreeMap::new();
        m.insert("Save".to_string(), "Guardar".to_string());
        save(dir.path(), "pt", &m).unwrap();
        assert_eq!(load(dir.path(), "pt")["Save"], "Guardar");
    }

    #[test]
    fn a_start_that_stops_speaks_the_language_of_the_system() {
        let name = "a_start_that_stops_speaks_the_language_of_the_system";
        let locale = [("LC_ALL", "pt_PT.UTF-8")];
        if !crate::chat::audit::isolated_with_env(name, &locale) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let close = || text_before_data(dir.path())("Close");
        assert_eq!(close(), "Fechar", "a first start");
        remember_shown(dir.path(), "de");
        assert_eq!(close(), "Schließen");
        remember_shown(dir.path(), "");
        assert_eq!(close(), "Close", "English was chosen");
        // It is encrypted, and the folder was not opened.
        let sealed = [crate::chat::at_rest::MAGIC, &[0; 40][..]].concat();
        std::fs::write(dir.path().join("chat/ui-language.json"), sealed).unwrap();
        assert_eq!(close(), "Fechar");
    }
}
