//! The labelled test set (`decisor/testset.json`, R5.11 D8) and the measurement that compares
//! the local tier's readers on it: Laya on `/v1/systemone` against R5.7's generative reader.
//!
//! The measurement needs real servers, so it is ignored by default. Start `llama-server` with
//! each model, then name them (any subset) and run it single-threaded:
//!
//! ```text
//! CORTEX_MEASURE_LAYA=http://127.0.0.1:18931 \
//! CORTEX_MEASURE_GENERATIVE=http://127.0.0.1:18932/v1 \
//! CORTEX_MEASURE_KEV=http://127.0.0.1:18933 \
//! cargo test -p cortex --lib measure_local_readers -- --ignored --nocapture --test-threads 1
//! ```
//!
//! It asks the model tier alone (no heuristics, no calibration) and prints, per question, each
//! reader's accuracy against the labels, the same for the answers that reach the question's
//! threshold (those the Decisor takes from the tier without asking the next one), the agreement
//! between readers, and the latency.

use std::collections::BTreeMap;
use std::time::Instant;

use serde::Deserialize;

use super::super::heuristics::Effort;
use super::super::local::{Api, LocalEndpoint, LocalTier};
use super::super::routing::{Escalate, Mode, Sensitive};
use super::super::*;
use cortex_kernel::approval::RiskLevel;

#[derive(Deserialize)]
struct Set {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    question: String,
    label: String,
    state: String,
}

fn set() -> Set {
    serde_json::from_str(include_str!("../testset.json")).unwrap()
}

/// The app's questions the set covers, as the app asks them.
fn questions() -> BTreeMap<String, Question> {
    [
        Mode::question(),
        Escalate::question(),
        Sensitive::question(),
        RiskLevel::question(),
        Effort::question(),
    ]
    .into_iter()
    .map(|q| (q.id.clone(), q))
    .collect()
}

#[test]
fn the_test_set_is_well_formed() {
    let questions = questions();
    let set = set();
    assert!(set.cases.len() >= 60);
    for case in &set.cases {
        let q = questions
            .get(&case.question)
            .unwrap_or_else(|| panic!("unknown question {}", case.question));
        assert!(
            q.options.iter().any(|o| o.name == case.label),
            "{}: {} is not an option",
            case.question,
            case.label
        );
        assert!(!case.state.trim().is_empty());
    }
    // Every option of every question in the set is the right answer at least once.
    for (id, q) in &questions {
        let used: Vec<&Case> = set.cases.iter().filter(|c| &c.question == id).collect();
        if used.is_empty() {
            continue;
        }
        for o in &q.options {
            assert!(used.iter().any(|c| c.label == o.name), "{id}: {}", o.name);
        }
    }
}

/// One reader's answers: the chosen option per case (`None` when it gave none), whether it
/// reached the question's threshold, and latencies.
struct Run {
    name: &'static str,
    chosen: Vec<Option<String>>,
    confident: Vec<bool>,
    /// The chosen option's probability; 0 without an answer.
    top: Vec<f64>,
    millis: Vec<f64>,
}

async fn run(name: &'static str, endpoint: LocalEndpoint, set: &Set) -> Run {
    let questions = questions();
    // A long timeout: other work on the computer slows the readers, which the latency shows;
    // it must not turn into missing answers (the app's own limit is 10 s).
    let tier = LocalTier::new(Arc::new(endpoint)).with_timeout(std::time::Duration::from_secs(120));
    // The first request loads caches; it is not counted.
    let first = &set.cases[0];
    let _ = tier
        .guess(&State::text(&first.state), &questions[&first.question])
        .await;
    let mut chosen = Vec::new();
    let mut confident = Vec::new();
    let mut tops = Vec::new();
    let mut millis = Vec::new();
    for case in &set.cases {
        let q = &questions[&case.question];
        let started = Instant::now();
        let guess = tier.guess(&State::text(&case.state), q).await;
        millis.push(started.elapsed().as_secs_f64() * 1000.0);
        let top = guess.as_ref().map(|g| argmax(&g.probabilities));
        confident.push(
            guess
                .as_ref()
                .zip(top)
                .is_some_and(|(g, i)| g.probabilities[i] >= q.threshold),
        );
        tops.push(
            guess
                .as_ref()
                .zip(top)
                .map_or(0.0, |(g, i)| g.probabilities[i]),
        );
        chosen.push(top.map(|i| q.options[i].name.clone()));
        if let Some((g, i)) = guess.as_ref().zip(top) {
            if q.options[i].name != case.label {
                println!(
                    "MISS {name} {}: {} -> {} ({:.2})",
                    case.question, case.label, q.options[i].name, g.probabilities[i]
                );
            }
        }
    }
    Run {
        name,
        chosen,
        confident,
        top: tops,
        millis,
    }
}

/// The cascade (R5.11 D9): Laya alone when its answer reaches `threshold`, else the generative
/// reader (Laya's answer kept when that one gives none, as the Decisor keeps the best seen).
/// Personal-data questions skip Laya, and an unsure or missing answer there counts as "yes".
fn cascade(set: &Set, laya: &Run, generative: &Run, threshold: f64) {
    let mut right = 0;
    let mut none = 0;
    let mut alone = 0;
    let mut millis = Vec::new();
    for (i, case) in set.cases.iter().enumerate() {
        let (chosen, ms) = if case.question == "sensitive" {
            let sure = generative.top[i] >= 0.7;
            let answer = match (&generative.chosen[i], sure) {
                (Some(c), true) => Some(c.clone()),
                _ => Some("yes".to_string()),
            };
            (answer, generative.millis[i])
        } else if laya.top[i] >= threshold {
            alone += 1;
            (laya.chosen[i].clone(), laya.millis[i])
        } else {
            let answer = generative.chosen[i].clone().or(laya.chosen[i].clone());
            (answer, laya.millis[i] + generative.millis[i])
        };
        right += usize::from(chosen.as_deref() == Some(case.label.as_str()));
        none += usize::from(chosen.is_none());
        millis.push(ms);
    }
    println!(
        "CASCADE t={threshold:.2}: right {right}/{} (no answer {none}); Laya alone {alone}; p50 {:.0} ms, p95 {:.0} ms",
        set.cases.len(),
        percentile(&millis, 50.0),
        percentile(&millis, 95.0),
    );
}

fn percentile(values: &[f64], p: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = ((p / 100.0) * (sorted.len() as f64 - 1.0)).round() as usize;
    sorted[rank.min(sorted.len() - 1)]
}

fn endpoint(var: &str, api: Api) -> Option<LocalEndpoint> {
    let base_url = std::env::var(var).ok().filter(|v| !v.is_empty())?;
    Some(LocalEndpoint {
        base_url,
        key: None,
        model: var.trim_start_matches("CORTEX_MEASURE_").to_lowercase(),
        api,
    })
}

#[tokio::test]
#[ignore = "needs llama-server with the models; see the file's header"]
async fn measure_local_readers() {
    let set = set();
    let mut runs = Vec::new();
    for (name, var, api) in [
        ("laya", "CORTEX_MEASURE_LAYA", Api::SystemOne),
        ("generative", "CORTEX_MEASURE_GENERATIVE", Api::Grammar),
        ("kev", "CORTEX_MEASURE_KEV", Api::SystemOne),
    ] {
        if let Some(e) = endpoint(var, api) {
            runs.push(run(name, e, &set).await);
        }
    }
    assert!(!runs.is_empty(), "name at least one server");
    let by_name = |n: &str| runs.iter().find(|r| r.name == n);
    if let (Some(laya), Some(generative)) = (by_name("laya"), by_name("generative")) {
        for threshold in [0.5, 0.6, 0.75, 0.9] {
            cascade(&set, laya, generative, threshold);
        }
    }
    let ids: Vec<String> = {
        let mut ids: Vec<String> = set.cases.iter().map(|c| c.question.clone()).collect();
        ids.dedup();
        ids
    };
    let scope = |id: Option<&str>| -> Vec<usize> {
        (0..set.cases.len())
            .filter(|i| id.is_none_or(|id| set.cases[*i].question == id))
            .collect()
    };
    let mut groups: Vec<Option<&str>> = ids.iter().map(|i| Some(i.as_str())).collect();
    groups.push(None);
    for id in groups {
        let cases = scope(id);
        let label = id.unwrap_or("all");
        for r in &runs {
            let is_right = |i: usize| r.chosen[i].as_deref() == Some(set.cases[i].label.as_str());
            let right = cases.iter().filter(|i| is_right(**i)).count();
            let sure: Vec<usize> = cases.iter().copied().filter(|i| r.confident[*i]).collect();
            let sure_right = sure.iter().filter(|i| is_right(**i)).count();
            let none = cases.iter().filter(|i| r.chosen[**i].is_none()).count();
            let millis: Vec<f64> = cases.iter().map(|i| r.millis[*i]).collect();
            println!(
                "MEASURE {label} {}: right {right}/{} (no answer {none}); confident {}, right {sure_right}; p50 {:.0} ms, p95 {:.0} ms",
                r.name,
                cases.len(),
                sure.len(),
                percentile(&millis, 50.0),
                percentile(&millis, 95.0),
            );
        }
        for (a, b) in runs
            .iter()
            .enumerate()
            .flat_map(|(i, a)| runs[i + 1..].iter().map(move |b| (a, b)))
        {
            let agree = cases
                .iter()
                .filter(|i| r_eq(&a.chosen[**i], &b.chosen[**i]))
                .count();
            println!(
                "MEASURE {label} agreement {}-{}: {agree}/{}",
                a.name,
                b.name,
                cases.len()
            );
        }
    }
}

fn r_eq(a: &Option<String>, b: &Option<String>) -> bool {
    a.is_some() && a == b
}
