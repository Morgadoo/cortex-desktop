//! Nightly evaluations and notifications about regressions.

use super::*;

/// The latest full run of `suite` on `model`: what a new run on that model is compared with. A
/// run on another model, or one that left something out, is no baseline.
pub(in crate::chat) fn last_full_run(
    config_dir: &Path,
    suite: &str,
    model: &str,
) -> Option<SuiteRun> {
    let dir = suite_dir(config_dir, suite).ok()?.join("runs");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files.iter().rev().find_map(|file| {
        let run: SuiteRun =
            serde_json::from_str(&crate::chat::at_rest::read_to_string(file).ok()?).ok()?;
        (run.without.is_empty() && run.model == model).then_some(run)
    })
}

/// One suite's nightly result: its score, and the cases that got worse since the last full run.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Nightly {
    pub suite: String,
    pub score: f64,
    pub before: Option<f64>,
    pub worse: Vec<String>,
}

/// Runs every suite that has cases to check, on `model`, and compares each with its last run.
pub(in crate::chat) async fn nightly(host: &Arc<dyn Host>, model: &str) -> Vec<Nightly> {
    let Ok(config_dir) = host.config_dir() else {
        return Vec::new();
    };
    // Before the copy is taken, so a starter written now is in it.
    let suites = nightly_suites(&config_dir);
    // The cases run on a copy of the data; only their scores come back, as the next baseline.
    let (_folder, copy) = match on_a_copy(host) {
        Ok(copy) => copy,
        Err(e) => {
            log::warn!("nightly evals: could not copy the data to run on: {e}");
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for suite in suites {
        if !cases(&config_dir, &suite)
            .iter()
            .any(|c| !c.needs_expectation)
        {
            continue;
        }
        let previous = last_full_run(&config_dir, &suite, model);
        let run = match run_suite(&copy, &suite, model, &Without::default()).await {
            Ok(run) => run,
            Err(e) => {
                log::warn!("nightly evals: the {suite} suite did not run: {e}");
                continue;
            }
        };
        if let Err(e) = save_run(&config_dir, &run) {
            log::warn!("nightly evals: could not keep the {suite} run: {e}");
        }
        let comparison = previous.as_ref().map(|p| compare(p, &run));
        out.push(Nightly {
            suite,
            score: run.score,
            before: previous.map(|p| p.score),
            worse: comparison.map(|c| c.worse).unwrap_or_default(),
        });
    }
    out
}

/// The suites a nightly run checks. A user who turns the nightly run on before writing any suite
/// gets the starter's three cases, so the run has a baseline to compare against from the first
/// night instead of running nothing.
pub(super) fn nightly_suites(config_dir: &Path) -> Vec<String> {
    if suites(config_dir).is_empty() {
        if let Err(e) = ensure_starter(config_dir) {
            log::warn!("nightly evals: could not write the starter suite: {e}");
        }
    }
    suites(config_dir)
}

/// The nightly run: every suite, and a notification for each whose score dropped.
pub(in crate::chat) async fn nightly_and_notify(host: &Arc<dyn Host>, model: &str) -> Vec<Nightly> {
    let results = nightly(host, model).await;
    let Ok(dir) = host.config_dir() else {
        return results;
    };
    let ui_text = crate::chat::ui_language::shown_text(&dir);
    for result in &results {
        log::info!("nightly evals: {result:?}");
        if let Some((title, body)) = drop_notice(result, &ui_text) {
            host.notify(&title, &body);
        }
    }
    results
}

/// The notice for a nightly result whose score dropped since the last full run, if it did.
pub(in crate::chat::automation) fn drop_notice(
    result: &Nightly,
    ui_text: &impl Fn(&str) -> String,
) -> Option<(String, String)> {
    let before = result.before?;
    (result.score + 1e-9 < before).then(|| {
        (
            ui_text("An eval score dropped"),
            ui_text("{0}: {1} (was {2}). Worse: {3}")
                .replace("{1}", &format!("{:.2}", result.score))
                .replace("{2}", &format!("{before:.2}"))
                .replace("{3}", &result.worse.join(", "))
                .replace("{0}", &result.suite),
        )
    })
}
