//! The labelled test sets and the measurement that compares the local tier's readers on them.
//!
//! Two sets: `decisor/testset.json` (R5.11 D8), which readers may be fitted on, and
//! `decisor/testset-heldout.json` (R5.13), written by another author with matched lengths
//! within each group and never fitted on. Every report shows two trivial readers next to the
//! real ones (`baselines.rs`): length only and words only (TF-IDF). On the R5.11 set they are
//! read by leave-one-out; on the held-out set they are fitted on the whole R5.11 set.
//!
//! The model readers need real servers, so that part is ignored by default. Start
//! `llama-server` with each model, then name them (any subset) and run it single-threaded:
//!
//! ```text
//! CORTEX_MEASURE_LAYA=http://127.0.0.1:18931 \
//! CORTEX_MEASURE_GENERATIVE=http://127.0.0.1:18932/v1 \
//! CORTEX_MEASURE_KEV=http://127.0.0.1:18933 \
//! CORTEX_MEASURE_HARRIER=http://127.0.0.1:18934 \
//! CORTEX_MEASURE_SYSTEMONE=kev-0.8b=http://127.0.0.1:18935,decider-flash=http://127.0.0.1:18936 \
//! cargo test -p cortex --lib measure_local_readers -- --ignored --nocapture --test-threads 1
//! ```
//!
//! `CORTEX_MEASURE_SETS=held-out` (or `r5.11`) measures one set only. With both the generative
//! reader and harrier, `APP-VECTORS` is what "Rápido (vetores)" does in the app.
//!
//! It asks the model tier alone (no heuristics, no calibration) and prints, per set and
//! question, each reader's accuracy against the labels, the same for the answers that reach the
//! question's threshold (those the Decisor takes from the tier without asking the next one),
//! the agreement between readers, and the latency. `HARRIER` is an embedding server: its reader
//! is one centroid per option over harrier's vectors of the R5.11 states (R5.13).

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use serde::Deserialize;
use serde_json::{json, Value};

use super::super::heuristics::Effort;
use super::super::local::{Api, LocalEndpoint, LocalTier};
use super::super::routing::{Escalate, Mode, Sensitive};
use super::super::*;
use super::baselines::{by_length, by_words, Centroids, Training};
use cortex_kernel::approval::RiskLevel;

#[derive(Deserialize)]
pub(super) struct Set {
    pub cases: Vec<Case>,
}

#[derive(Deserialize)]
pub(super) struct Case {
    pub question: String,
    pub label: String,
    pub state: String,
    /// Held-out cases only: the states of one group have matched lengths across options.
    #[serde(default)]
    pub group: Option<String>,
    /// Set by the loader, never by the file.
    #[serde(skip)]
    pub held_out: bool,
}

/// The R5.11 set: readers may be fitted on it.
pub(super) fn set() -> Set {
    serde_json::from_str(include_str!("../testset.json")).unwrap()
}

/// The R5.13 held-out set: only ever read.
pub(super) fn held_out() -> Set {
    let mut set: Set = serde_json::from_str(include_str!("../testset-heldout.json")).unwrap();
    for c in &mut set.cases {
        c.held_out = true;
    }
    set
}

/// The app's questions the sets cover, as the app asks them.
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

fn check_well_formed(set: &Set, at_least: usize) {
    let questions = questions();
    assert!(set.cases.len() >= at_least);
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

#[test]
fn the_test_set_is_well_formed() {
    check_well_formed(&set(), 60);
}

#[test]
fn the_held_out_set_is_well_formed_and_new() {
    let held = held_out();
    check_well_formed(&held, 40);
    // Every case is in a group; a group is one question, each option at most once, and its
    // states' lengths are matched (the longest at most 1.15 times the shortest).
    let mut groups: BTreeMap<&str, Vec<&Case>> = BTreeMap::new();
    for c in &held.cases {
        let g = c.group.as_deref().expect("a held-out case without a group");
        groups.entry(g).or_default().push(c);
    }
    for (g, cases) in &groups {
        assert!(cases.len() >= 2, "{g}");
        assert!(cases.iter().all(|c| c.question == cases[0].question), "{g}");
        let mut labels: Vec<&str> = cases.iter().map(|c| c.label.as_str()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), cases.len(), "{g}: an option twice");
        let lens: Vec<usize> = cases.iter().map(|c| c.state.chars().count()).collect();
        let (lo, hi) = (*lens.iter().min().unwrap(), *lens.iter().max().unwrap());
        assert!(hi as f64 <= lo as f64 * 1.15, "{g}: lengths {lens:?}");
    }
    // Written fresh: no state of the R5.11 set comes back.
    let old = set();
    for c in &held.cases {
        assert!(old.cases.iter().all(|o| o.state != c.state), "{}", c.state);
    }
}

#[test]
#[should_panic(expected = "held-out case reached a fit")]
fn the_held_out_set_is_never_fitted() {
    let held = held_out();
    let _ = Training::new(&held.cases);
}

/// What a fitted reader is trained on for `case`: the R5.11 set without `case` (leave one
/// out) when `case` is from it, the whole R5.11 set when `case` is held out. Never a held-out
/// case: `Training` refuses them.
fn training_for<'a>(reference: &'a Set, case: &Case) -> Training<'a> {
    Training::new(reference.cases.iter().filter(|c| !std::ptr::eq(*c, case)))
}

#[test]
fn training_for_a_held_out_case_is_the_r5_11_set() {
    let (old, held) = (set(), held_out());
    for case in &held.cases {
        let t = training_for(&old, case);
        assert_eq!(t.cases().len(), old.cases.len());
        assert!(t.cases().iter().all(|c| !c.held_out));
    }
    let t = training_for(&old, &old.cases[3]);
    assert_eq!(t.cases().len(), old.cases.len() - 1);
}

/// One reader's answers on one set: the chosen option per case (`None` when it gave none),
/// whether it reached the question's threshold, the chosen option's probability (or, for the
/// centroid reader, the cosine gap to the second option), and latencies.
struct Run {
    name: &'static str,
    chosen: Vec<Option<String>>,
    confident: Vec<bool>,
    top: Vec<f64>,
    /// Every option's probability, for the readers that give them (the calibration column).
    probabilities: Vec<Option<Vec<f64>>>,
    millis: Vec<f64>,
}

/// A fitted trivial reader over `cases`, as `training_for` says.
fn baseline(
    name: &'static str,
    reference: &Set,
    cases: &Set,
    read: fn(&Training, &str, &str) -> Option<String>,
) -> Run {
    let mut run = Run {
        name,
        chosen: Vec::new(),
        confident: Vec::new(),
        top: Vec::new(),
        probabilities: Vec::new(),
        millis: Vec::new(),
    };
    for case in &cases.cases {
        let started = Instant::now();
        let chosen = read(&training_for(reference, case), &case.question, &case.state);
        run.millis.push(started.elapsed().as_secs_f64() * 1000.0);
        run.confident.push(false);
        run.top.push(0.0);
        run.probabilities.push(None);
        run.chosen.push(chosen);
    }
    run
}

fn right_by_question(set: &Set, run: &Run) -> BTreeMap<String, (usize, usize)> {
    let mut out: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (i, c) in set.cases.iter().enumerate() {
        let e = out.entry(c.question.clone()).or_default();
        e.0 += usize::from(run.chosen[i].as_deref() == Some(c.label.as_str()));
        e.1 += 1;
    }
    out
}

#[test]
fn the_baselines_are_computed_and_length_is_at_chance_on_the_held_out_set() {
    let (old, held) = (set(), held_out());
    let mut totals = BTreeMap::new();
    for (set_name, cases) in [("r5.11", &old), ("held-out", &held)] {
        for (name, read) in [
            (
                "length",
                by_length as fn(&Training, &str, &str) -> Option<String>,
            ),
            ("words", by_words),
        ] {
            let run = baseline(name, &old, cases, read);
            assert!(run.chosen.iter().all(Option::is_some), "{set_name} {name}");
            let per = right_by_question(cases, &run);
            assert_eq!(per.len(), 4, "{set_name} {name}: one count per question");
            let total: usize = per.values().map(|(r, _)| r).sum();
            println!(
                "BASELINE {set_name} {name}: {total}/{} {per:?}",
                cases.cases.len()
            );
            totals.insert((set_name, name), total);
        }
    }
    // The flaw R5.13 was written for: on the R5.11 set length alone answers most cases.
    assert!(totals[&("r5.11", "length")] >= 45, "{totals:?}");
    // On the held-out set it is at chance: no more than the expected count of a reader that
    // picks an option at random (26.2 of 68) plus two standard deviations (about 7).
    let chance: f64 = held
        .cases
        .iter()
        .map(|c| 1.0 / questions()[&c.question].options.len() as f64)
        .sum();
    assert!(
        (totals[&("held-out", "length")] as f64) <= chance + 7.0,
        "{totals:?}, chance {chance:.1}"
    );
}

/// Calibration over the answered cases: the multi-class Brier score (0 is perfect, 2 the
/// worst) and the Artificial Analysis Decision Score, 50 × (1 + c − (p − c)²) averaged, where
/// p is the chosen option's probability and c whether it was right (0 to 100).
fn calibration(set: &Set, run: &Run, cases: &[usize]) -> Option<(f64, f64)> {
    let questions = questions();
    let mut brier = 0.0;
    let mut score = 0.0;
    let mut n = 0.0;
    for &i in cases {
        let Some(p) = &run.probabilities[i] else {
            continue;
        };
        let options = &questions[&set.cases[i].question].options;
        let right = options.iter().position(|o| o.name == set.cases[i].label)?;
        brier += p
            .iter()
            .enumerate()
            .map(|(k, x)| (x - f64::from(u8::from(k == right))).powi(2))
            .sum::<f64>();
        let top = argmax(p);
        let c = f64::from(u8::from(top == right));
        score += 50.0 * (1.0 + c - (p[top] - c).powi(2));
        n += 1.0;
    }
    (n > 0.0).then(|| (brier / n, score / n))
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
    let mut probabilities = Vec::new();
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
        probabilities.push(guess.as_ref().map(|g| g.probabilities.clone()));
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
        probabilities,
        millis,
    }
}

/// harrier's vector of each state, plainly (no instruction), with the time each took: one
/// request per state, as a tier would send it.
async fn embed_all(base_url: &str, set: &Set) -> Vec<(Vec<f64>, f64)> {
    let client = (crate::chat::egress::only_here())
        .client(base_url, std::time::Duration::from_secs(120))
        .unwrap();
    let url = format!("{}/v1/embeddings", base_url.trim_end_matches('/'));
    let mut out = Vec::new();
    // The first request loads caches; it is not counted.
    let _ = client
        .post(&url)
        .json(&json!({ "input": ["warm-up"] }))
        .send()
        .await;
    for case in &set.cases {
        let started = Instant::now();
        let reply: Value = client
            .post(&url)
            .json(&json!({ "input": [case.state] }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let v: Vec<f64> = reply["data"][0]["embedding"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect();
        out.push((v, started.elapsed().as_secs_f64() * 1000.0));
    }
    out
}

/// The centroid reader: one centroid per option from the R5.11 states' vectors (leave one out
/// on the R5.11 set itself), read by cosine. `top` holds the gap to the second option.
fn centroid_run(
    reference: &Set,
    reference_vectors: &[(Vec<f64>, f64)],
    cases: &Set,
    vectors: &[(Vec<f64>, f64)],
) -> Run {
    let index: HashMap<*const Case, usize> = reference
        .cases
        .iter()
        .enumerate()
        .map(|(i, c)| (c as *const Case, i))
        .collect();
    let mut run = Run {
        name: "centroids",
        chosen: Vec::new(),
        confident: Vec::new(),
        top: Vec::new(),
        probabilities: Vec::new(),
        millis: Vec::new(),
    };
    for (case, (v, ms)) in cases.cases.iter().zip(vectors) {
        let train = training_for(reference, case);
        let centroids = Centroids::fit(
            train
                .cases()
                .iter()
                .filter(|c| c.question == case.question)
                .map(|c| {
                    let i = index[&(*c as *const Case)];
                    (c.label.clone(), reference_vectors[i].0.clone())
                }),
        );
        let (label, gap) = centroids.nearest(v).unzip();
        if label.as_deref().is_some_and(|l| l != case.label) {
            println!(
                "MISS centroids {}: {} -> {} (gap {:.3})",
                case.question,
                case.label,
                label.as_deref().unwrap_or("-"),
                gap.unwrap_or(0.0)
            );
        }
        run.chosen.push(label);
        run.top.push(gap.unwrap_or(0.0));
        run.probabilities.push(None);
        run.confident.push(false);
        run.millis.push(*ms);
    }
    run
}

/// Laya alone when its answer reaches `threshold`, else the generative reader (R5.11 D9).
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

/// The centroid reader alone when its cosine gap reaches `gap`, else the generative reader,
/// on the questions other than the action's risk (R5.13: the fast first pass it would be).
fn centroid_cascade(set: &Set, centroids: &Run, generative: &Run, gap: f64) {
    let mut right = 0;
    let mut alone = 0;
    let mut n = 0;
    let mut millis = Vec::new();
    for (i, case) in set.cases.iter().enumerate() {
        if case.question == "action_risk" {
            continue;
        }
        n += 1;
        let (chosen, ms) = if centroids.top[i] >= gap {
            alone += 1;
            (&centroids.chosen[i], centroids.millis[i])
        } else {
            (
                &generative.chosen[i],
                centroids.millis[i] + generative.millis[i],
            )
        };
        right += usize::from(chosen.as_deref() == Some(case.label.as_str()));
        millis.push(ms);
    }
    println!(
        "CENTROID-CASCADE gap>={gap:.2}: right {right}/{n} without action_risk; centroids alone {alone}; p50 {:.0} ms, p95 {:.0} ms",
        percentile(&millis, 50.0),
        percentile(&millis, 95.0),
    );
}

/// What "Rápido (vetores)" does in the app (R5.13): the centroids answer the routing questions
/// when their gap reaches `vectors::MIN_GAP`; everything else is the generative reader's.
fn app_vectors(set: &Set, centroids: &Run, generative: &Run) {
    use super::super::vectors::{MIN_GAP, QUESTIONS};
    let mut right = 0;
    let mut alone = 0;
    let mut millis = Vec::new();
    for (i, case) in set.cases.iter().enumerate() {
        let fast = QUESTIONS.contains(&case.question.as_str());
        let (chosen, ms) = if fast && centroids.top[i] >= MIN_GAP {
            alone += 1;
            (&centroids.chosen[i], centroids.millis[i])
        } else if fast {
            (
                &generative.chosen[i],
                centroids.millis[i] + generative.millis[i],
            )
        } else {
            (&generative.chosen[i], generative.millis[i])
        };
        right += usize::from(chosen.as_deref() == Some(case.label.as_str()));
        millis.push(ms);
    }
    println!(
        "APP-VECTORS: right {right}/{}; centroids alone {alone}; p50 {:.0} ms, p95 {:.0} ms",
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

/// `CORTEX_MEASURE_SYSTEMONE=name=url,name=url`: more decision models, named in the report.
fn systemone_servers() -> Vec<(&'static str, String)> {
    std::env::var("CORTEX_MEASURE_SYSTEMONE")
        .unwrap_or_default()
        .split(',')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, url)| {
            (
                &*String::leak(name.trim().to_string()),
                url.trim().to_string(),
            )
        })
        .collect()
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
    let reference = set();
    let harrier = std::env::var("CORTEX_MEASURE_HARRIER")
        .ok()
        .filter(|v| !v.is_empty());
    let reference_vectors = match &harrier {
        Some(url) => Some(embed_all(url, &reference).await),
        None => None,
    };
    // The R5.11 set is read through `reference` itself: leave-one-out matches cases by address.
    let held = held_out();
    // `CORTEX_MEASURE_SETS=held-out` measures one set only.
    let only = std::env::var("CORTEX_MEASURE_SETS").unwrap_or_default();
    for (set_name, set) in [("r5.11", &reference), ("held-out", &held)] {
        if !only.is_empty() && !only.split(',').any(|s| s == set_name) {
            continue;
        }
        let mut runs = vec![
            baseline("length", &reference, set, by_length),
            baseline("words", &reference, set, by_words),
        ];
        for (name, var, api) in [
            ("laya", "CORTEX_MEASURE_LAYA", Api::SystemOne),
            ("generative", "CORTEX_MEASURE_GENERATIVE", Api::Grammar),
            ("kev", "CORTEX_MEASURE_KEV", Api::SystemOne),
        ] {
            if let Some(e) = endpoint(var, api) {
                runs.push(run(name, e, set).await);
            }
        }
        // Any other decision model on `/v1/systemone`: `name=url,name=url`.
        for (name, url) in systemone_servers() {
            let e = LocalEndpoint {
                base_url: url,
                key: None,
                model: name.to_string(),
                api: Api::SystemOne,
            };
            runs.push(run(name, e, set).await);
        }
        if let (Some(url), Some(reference_vectors)) = (&harrier, &reference_vectors) {
            let vectors = if set_name == "r5.11" {
                reference_vectors.clone()
            } else {
                embed_all(url, set).await
            };
            runs.push(centroid_run(&reference, reference_vectors, set, &vectors));
        }
        report(set_name, set, &runs);
    }
}

fn report(set_name: &str, set: &Set, runs: &[Run]) {
    let by_name = |n: &str| runs.iter().find(|r| r.name == n);
    if let (Some(laya), Some(generative)) = (by_name("laya"), by_name("generative")) {
        println!("SET {set_name}");
        for threshold in [0.5, 0.6, 0.75, 0.9] {
            cascade(set, laya, generative, threshold);
        }
    }
    if let (Some(centroids), Some(generative)) = (by_name("centroids"), by_name("generative")) {
        println!("SET {set_name}");
        for gap in [0.0, 0.01, 0.02, 0.03, 0.05, 0.08] {
            centroid_cascade(set, centroids, generative, gap);
        }
        app_vectors(set, centroids, generative);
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
        for r in runs {
            let is_right = |i: usize| r.chosen[i].as_deref() == Some(set.cases[i].label.as_str());
            let right = cases.iter().filter(|i| is_right(**i)).count();
            let sure: Vec<usize> = cases.iter().copied().filter(|i| r.confident[*i]).collect();
            let sure_right = sure.iter().filter(|i| is_right(**i)).count();
            let none = cases.iter().filter(|i| r.chosen[**i].is_none()).count();
            let millis: Vec<f64> = cases.iter().map(|i| r.millis[*i]).collect();
            let calibrated = calibration(set, r, &cases)
                .map_or("brier -, decision score -".into(), |(b, d)| {
                    format!("brier {b:.3}, decision score {d:.1}")
                });
            println!(
                "MEASURE {set_name} {label} {}: right {right}/{} (no answer {none}); confident {}, right {sure_right}; p50 {:.0} ms, p95 {:.0} ms; {calibrated}",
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
                "MEASURE {set_name} {label} agreement {}-{}: {agree}/{}",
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
