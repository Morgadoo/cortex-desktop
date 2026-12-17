use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use super::super::cloud::CloudModel;
use super::super::log;
use super::super::tests::{fake_llama, Fake};
use super::*;

// ---- fakes -------------------------------------------------------------------------------

/// A cloud decision model that answers each question with its own JSON, and counts the calls
/// per question.
struct Cloud {
    replies: Vec<(&'static str, &'static str)>,
    asked: Mutex<Vec<&'static str>>,
    calls: AtomicUsize,
}

impl Cloud {
    fn new(replies: &[(&'static str, &'static str)]) -> Arc<Self> {
        Arc::new(Cloud {
            replies: replies.to_vec(),
            asked: Mutex::new(Vec::new()),
            calls: AtomicUsize::new(0),
        })
    }
    fn asked(&self) -> Vec<&'static str> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl CloudModel for Cloud {
    async fn ask(&self, prompt: String) -> Result<String, ChatError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        for (question, reply) in &self.replies {
            if prompt.contains(question) {
                self.asked.lock().unwrap().push(question);
                return Ok((*reply).into());
            }
        }
        Err(ChatError::Invalid("not asked that".into()))
    }
}

/// Automático's rungs: a model per profile, and those on this computer.
struct Ladder {
    private: bool,
    models: HashMap<Profile, &'static str>,
    here: HashMap<Profile, &'static str>,
}

const LOCAL_FAST: &str = "ollama/qwen3.5:4b";
const LOCAL_SMART: &str = "ollama/gemma4:26b";
const CLOUD_FAST: &str = "anthropic/claude-haiku-5-5";
const CLOUD_BALANCED: &str = "anthropic/claude-sonnet-5-5";
const CLOUD_SMART: &str = "anthropic/claude-opus-5-5";

impl Ladder {
    /// Privado off, every profile in the cloud.
    fn cloud() -> Self {
        Ladder {
            private: false,
            models: HashMap::from([
                (Profile::Fast, CLOUD_FAST),
                (Profile::Balanced, CLOUD_BALANCED),
                (Profile::Smart, CLOUD_SMART),
            ]),
            here: HashMap::new(),
        }
    }

    /// Local mode: Automático starts on a model here (the fast pin), the strong rung is in the
    /// cloud, and there is a stronger model here too.
    fn local_first() -> Self {
        Ladder {
            private: false,
            models: HashMap::from([
                (Profile::Fast, LOCAL_FAST),
                (Profile::Balanced, CLOUD_BALANCED),
                (Profile::Smart, CLOUD_SMART),
            ]),
            here: HashMap::from([(Profile::Fast, LOCAL_FAST), (Profile::Smart, LOCAL_SMART)]),
        }
    }
}

#[async_trait]
impl Rungs for Ladder {
    fn private(&self) -> bool {
        self.private
    }
    async fn model(&self, profile: Profile) -> Option<String> {
        self.models.get(&profile).map(|m| m.to_string())
    }
    async fn local(&self, profile: Profile) -> Option<String> {
        self.here.get(&profile).map(|m| m.to_string())
    }
    fn runs_here(&self, model: &str) -> bool {
        model.starts_with("ollama/")
    }
}

fn plain() -> Deciders {
    Deciders {
        router: Decisor::new(),
        guard: Decisor::new(),
    }
}

fn with_cloud(cloud: Arc<Cloud>) -> Deciders {
    Deciders {
        router: Decisor::new().with_cloud(cloud),
        guard: Decisor::new(),
    }
}

/// The cloud is certain the local model cannot answer, and that Rápido should.
fn certain_escalation() -> Arc<Cloud> {
    Cloud::new(&[
        (Mode::QUESTION, r#"{"0": 0.95, "1": 0.03, "2": 0.02}"#),
        (Escalate::QUESTION, r#"{"0": 0.0, "1": 1.0}"#),
    ])
}

// ---- mode ----------------------------------------------------------------------------------

#[tokio::test]
async fn a_simple_question_goes_to_rapido_and_a_hard_one_to_inteligente() {
    let rungs = Ladder::cloud();
    let simple = route(
        &plain(),
        &rungs,
        &State::text("Qual é a capital de Portugal?"),
    )
    .await
    .unwrap();
    assert_eq!(
        (simple.profile, simple.model.as_str(), simple.reason),
        (Profile::Fast, CLOUD_FAST, RouteReason::Simple)
    );

    let hard = route(
        &plain(),
        &rungs,
        &State::text("Faz uma análise do mercado da energia solar em Portugal"),
    )
    .await
    .unwrap();
    assert_eq!(
        (hard.profile, hard.model.as_str(), hard.reason),
        (Profile::Smart, CLOUD_SMART, RouteReason::Analysis)
    );

    let code = route(
        &plain(),
        &rungs,
        &State::text("Corrige isto:\n```rust\nfn main() {}\n```"),
    )
    .await
    .unwrap();
    assert_eq!(
        (code.profile, code.reason),
        (Profile::Smart, RouteReason::Code)
    );
}

#[tokio::test]
async fn a_decision_model_s_choice_gives_that_profile_s_reason_and_is_logged() {
    let dir = tempfile::tempdir().unwrap();
    let cloud = Cloud::new(&[(Mode::QUESTION, r#"{"0": 0.05, "1": 0.9, "2": 0.05}"#)]);
    let deciders = Deciders {
        router: Decisor::new()
            .with_cloud(cloud.clone())
            .recording_to(dir.path()),
        guard: Decisor::new(),
    };
    let routed = route(
        &deciders,
        &Ladder::cloud(),
        &State::text("Resume-me este parágrafo sobre a história de Lisboa."),
    )
    .await
    .unwrap();
    assert_eq!(
        (routed.profile, routed.model.as_str(), routed.reason),
        (Profile::Balanced, CLOUD_BALANCED, RouteReason::Everyday)
    );
    let saved = log::load(dir.path());
    assert_eq!(saved.entries.len(), 1);
    assert_eq!(saved.entries[0].question, "mode");
    assert_eq!(saved.entries[0].chosen, "balanced");
    assert_eq!(
        routed.decision.as_deref(),
        Some(saved.entries[0].id.as_str())
    );
}

#[tokio::test]
async fn a_profile_with_no_model_falls_to_the_nearest() {
    let mut rungs = Ladder::cloud();
    rungs.models.remove(&Profile::Fast);
    let routed = route(&plain(), &rungs, &State::text("Olá!")).await.unwrap();
    assert_eq!(routed.model, CLOUD_BALANCED);
}

// ---- answer or escalate --------------------------------------------------------------------

#[tokio::test]
async fn a_local_answer_escalates_when_the_decisor_says_so() {
    // Without personal data, the cloud strong rung is allowed.
    let cloud = certain_escalation();
    let routed = route(
        &with_cloud(cloud.clone()),
        &Ladder::local_first(),
        &State::text("Que tempo faz hoje em Braga?"),
    )
    .await
    .unwrap();
    assert_eq!(
        (routed.profile, routed.model.as_str(), routed.reason),
        (Profile::Smart, CLOUD_SMART, RouteReason::Escalated)
    );
    assert_eq!(cloud.asked(), [Mode::QUESTION, Escalate::QUESTION]);

    // Sure enough the local model answers: it keeps the message.
    let cloud = Cloud::new(&[
        (Mode::QUESTION, r#"{"0": 0.95, "1": 0.03, "2": 0.02}"#),
        (Escalate::QUESTION, r#"{"0": 0.9, "1": 0.1}"#),
    ]);
    let routed = route(
        &with_cloud(cloud),
        &Ladder::local_first(),
        &State::text("Que tempo faz hoje em Braga?"),
    )
    .await
    .unwrap();
    assert_eq!(routed.model, LOCAL_FAST);
}

#[tokio::test]
async fn with_no_decision_model_nothing_escalates() {
    let routed = route(
        &plain(),
        &Ladder::local_first(),
        &State::text("Que tempo faz hoje em Braga?"),
    )
    .await
    .unwrap();
    assert_eq!(
        (routed.model.as_str(), routed.reason),
        (LOCAL_FAST, RouteReason::Simple)
    );
}

// ---- the privacy block ---------------------------------------------------------------------

/// Report 05 §4.5 and the plan's R5.8 test: text with personal data does not go to the cloud.
#[tokio::test]
async fn texto_com_dados_pessoais_nao_vai_para_a_cloud() {
    let personal = [
        "O meu NIF é 245 678 912, ajuda-me a preencher a declaração de IRS.",
        "Faz a transferência para o IBAN PT50 0002 0123 1234 5678 9015 4 amanhã.",
        "Liga à minha médica para o 912 345 678 e marca uma consulta.",
        "Responde à Rita em rita.silva@exemplo.pt sobre o contrato.",
        "A minha palavra-passe é Lisboa2026, guarda-a num sítio seguro.",
    ];
    for text in personal {
        assert!(filter_finds(text), "the filter finds it in {text:?}");
        // The Decisor is certain it should escalate; the rule does not read that.
        let cloud = certain_escalation();
        let routed = route(
            &with_cloud(cloud),
            &Ladder::local_first(),
            &State::text(text),
        )
        .await
        .unwrap();
        // Escalating stays here: Inteligente on this computer (report 05 §8.1).
        assert_eq!(
            (routed.model.as_str(), routed.reason),
            (LOCAL_SMART, RouteReason::Sensitive),
            "{text:?} stays on this computer"
        );
    }

    // A hard message with personal data: Inteligente here, not in the cloud.
    let hard = "Analisa o meu histórico: NIF 245678912, salário 2400 euros, e faz um plano.";
    let routed = route(&plain(), &Ladder::local_first(), &State::text(hard))
        .await
        .unwrap();
    assert_eq!(
        (routed.profile, routed.model.as_str(), routed.reason),
        (Profile::Smart, LOCAL_SMART, RouteReason::Sensitive)
    );
}

#[tokio::test]
async fn health_data_stays_here_when_the_local_decision_model_flags_it() {
    let text = "A minha mãe tem diabetes tipo 2 e toma insulina; que dieta lhe recomendas?";
    assert!(!filter_finds(text), "no pattern finds health data");
    let (endpoint, requests) = fake_llama(Fake {
        // p(no) = 0.2, p(yes) = 0.8.
        top: vec![(500, "0", 0.2), (501, "1", 0.8)],
        ..Fake::default()
    })
    .await;
    let cloud = certain_escalation();
    let deciders = Deciders {
        router: Decisor::new().with_cloud(cloud.clone()),
        guard: Decisor::new().with_local(Arc::new(endpoint)),
    };
    let routed = route(&deciders, &Ladder::local_first(), &State::text(text))
        .await
        .unwrap();
    assert_eq!(
        (routed.model.as_str(), routed.reason),
        (LOCAL_SMART, RouteReason::Sensitive)
    );
    // The sensitivity question went to the local model only.
    assert!(!cloud.asked().contains(&Sensitive::QUESTION));
    assert!(requests
        .lock()
        .unwrap()
        .iter()
        .any(|(path, body, _)| path == "/v1/chat/completions"
            && body.to_string().contains("personal data")));

    // At p(yes) = 0.25, under report 05's 0.3, it may go out.
    let (endpoint, _) = fake_llama(Fake {
        top: vec![(500, "0", 0.75), (501, "1", 0.25)],
        ..Fake::default()
    })
    .await;
    let deciders = Deciders {
        router: Decisor::new().with_cloud(certain_escalation()),
        guard: Decisor::new().with_local(Arc::new(endpoint)),
    };
    let routed = route(&deciders, &Ladder::local_first(), &State::text(text))
        .await
        .unwrap();
    assert_eq!(routed.model, CLOUD_SMART);
}

#[tokio::test]
async fn privado_never_uses_a_cloud_model_and_says_why_when_it_cannot_answer() {
    // A cloud pin left over for Inteligente: Privado replaces it with the model here.
    let rungs = Ladder {
        private: true,
        models: HashMap::from([(Profile::Fast, LOCAL_FAST), (Profile::Smart, CLOUD_SMART)]),
        here: HashMap::from([(Profile::Fast, LOCAL_FAST), (Profile::Smart, LOCAL_SMART)]),
    };
    let routed = route(
        &plain(),
        &rungs,
        &State::text("Compare Postgres and SQLite for a desktop app"),
    )
    .await
    .unwrap();
    assert_eq!(
        (routed.model.as_str(), routed.reason),
        (LOCAL_SMART, RouteReason::Private)
    );

    // No model here at all: a NIF is refused with a sentence that says why.
    let empty = Ladder {
        private: true,
        models: HashMap::new(),
        here: HashMap::new(),
    };
    let err = route(&plain(), &empty, &State::text("O meu NIF é 245678912."))
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), SENSITIVE_PRIVATE);
    let err = route(&plain(), &empty, &State::text("Olá"))
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), profiles::NO_LOCAL);
}

#[tokio::test]
async fn in_the_cloud_with_privado_off_personal_data_is_left_to_the_filter() {
    // Not a private or local setup: the rule does not apply (the redaction filter does).
    let routed = route(
        &plain(),
        &Ladder::cloud(),
        &State::text("O meu NIF é 245678912, faz uma análise do IRS."),
    )
    .await
    .unwrap();
    assert_eq!(routed.model, CLOUD_SMART);
}

#[test]
fn the_app_s_guard_has_no_cloud_tier() {
    let dir = tempfile::tempdir().unwrap();
    let cloud: Arc<dyn CloudModel> = certain_escalation();
    let deciders = deciders(dir.path(), Some(cloud), false);
    assert!(deciders.guard.cloud.is_none());
    assert!(deciders.router.cloud.is_some());
    // With no provider set up, nothing may go to a cloud decision model.
    assert_eq!(cloud_reference(dir.path(), &State::text("Olá")), None);
}

// ---- corrections ---------------------------------------------------------------------------

#[tokio::test]
async fn a_correction_is_logged_and_refits() {
    use crate::chat::store::{Conversation, RouteNote};
    use rig_core::completion::message::Message;
    let dir = tempfile::tempdir().unwrap();
    let deciders = Deciders {
        router: Decisor::new().recording_to(dir.path()),
        guard: Decisor::new(),
    };
    let routed = route(&deciders, &Ladder::cloud(), &State::text("Olá!"))
        .await
        .unwrap();
    let decision = routed.decision.clone().expect("logged");

    let mut c = Conversation::new("c".into(), None, None);
    c.messages = vec![
        Message::user("Olá!"),
        Message::assistant("Olá! Em que posso ajudar?"),
        Message::user("E amanhã?"),
        Message::assistant("Amanhã também."),
    ];
    c.routes = vec![(
        1,
        RouteNote {
            profile: "fast".into(),
            model: routed.model.clone(),
            reason: routed.reason,
            decision: Some(decision.clone()),
            corrected: None,
        },
    )];

    // "Devia ter usado Inteligente."
    let kind = correct(dir.path(), &mut c, 1, "smart").unwrap();
    assert_eq!(kind, Some(log::LabelKind::Corrected));
    assert_eq!(c.routes[0].1.corrected.as_deref(), Some("smart"));
    let entry = log::load(dir.path())
        .entries
        .into_iter()
        .find(|e| e.id == decision)
        .unwrap();
    let label = entry.label.unwrap();
    assert_eq!(
        (label.option.as_str(), label.kind),
        ("smart", log::LabelKind::Corrected)
    );

    // Keeping the choice is a confirmation.
    assert_eq!(
        correct(dir.path(), &mut c, 1, "fast").unwrap(),
        Some(log::LabelKind::Confirmed)
    );
    // The next reply was not routed, and a profile must be one.
    assert!(correct(dir.path(), &mut c, 3, "smart").is_err());
    assert!(correct(dir.path(), &mut c, 1, "opus").is_err());
}
