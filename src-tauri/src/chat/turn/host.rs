//! What a turn needs from whatever runs it: the app's window, a test, later the command line.
//!
//! The engine talks to the user and the machine only through a [`Host`]: where data lives, where
//! events go, which model a reference connects to, and how a call is approved. [`TauriHost`] is
//! the desktop app. A test supplies scripted models and records what the turn emitted, so a whole
//! turn runs without a window.
//!
//! Tools that still need the Tauri app itself (the browser, computer use, agents messaging
//! agents) reach it through [`Host::app`], and say they are not available where there is none.

use crate::chat::error::ChatError;
use std::path::PathBuf;

use async_trait::async_trait;
use rig_core::operation::Completion;
use rig_core::DynModel;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::chat::approval::Why;
use crate::chat::engine::ChatEvent;
use crate::chat::tools::ChatTool;
use crate::chat::ChatState;
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::registry::{ApprovalDecision, ToolRegistry};

// async-trait's generated methods trip this lint on current clippy; the futures are awaited.
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait Host: Send + Sync {
    /// The app's data folder.
    fn config_dir(&self) -> Result<PathBuf, ChatError>;
    /// Shows a turn's progress to the user.
    fn emit(&self, event: ChatEvent);
    /// Running turns, steering and open questions.
    fn chat_state(&self) -> &ChatState;
    /// The connectors and their gate.
    fn registry(&self) -> &ToolRegistry;
    /// The model a reference such as `anthropic/claude-haiku-5-5` names.
    async fn connect_model(&self, reference: &str) -> Result<DynModel<Completion>, ChatError>;
    /// Asks the user whether a call may run; `why` is what the card says.
    async fn approve(&self, tool: &ChatTool, input: &Value, why: &Why) -> ApprovalDecision;
    /// Whether somebody can answer a card this host shows.
    fn can_answer(&self) -> bool {
        true
    }
    /// Whether `chat` is a scheduled run that waits for the person's approval (R6.19). A
    /// `delegate` worker waits when its parent does.
    fn waits_for_approval(&self, chat: &str) -> bool {
        self.chat_state()
            .part::<crate::chat::scheduled_runs::ScheduledRuns>()
            .waits(chat)
    }
    /// `chat` did not do `step`, as nobody could approve it. A scheduled run's result says so.
    fn leaves_out(&self, chat: &str, step: crate::chat::scheduled_runs::StepLeftOut) {
        self.chat_state()
            .part::<crate::chat::scheduled_runs::ScheduledRuns>()
            .leave_out(chat, step);
    }
    /// The agent the turn runs as, once it is known: its approvals name it in the activity log.
    fn act_as(&self, _agent: Option<&str>) {}
    /// The chat whose routine or messenger the turn in `chat` is part of: `chat` itself, unless an
    /// agent there set this one to work.
    fn run_chat(&self, chat: &str) -> String {
        chat.to_owned()
    }
    /// The turn starts (`Some`) or stops (`None`) waiting for the user, for its code task's
    /// status ("Precisa de ti"). [`Host::approve`] calls it around every approval card.
    fn waiting(&self, _why: Option<crate::chat::code::Waiting>) {}
    /// A system notification.
    fn notify(&self, title: &str, body: &str);
    /// The desktop app, for what is not behind this trait yet.
    fn app(&self) -> Option<&AppHandle> {
        None
    }
    /// Whether apps can be tried here ([`Host::try_app`]).
    fn tries_apps(&self) -> bool {
        cfg!(target_os = "linux") && self.app().is_some()
    }
    /// Opens the app `id` out of sight, makes `steps` in it and says what happened. `call` is the
    /// chat and the call whose step shows it; the call is empty where the turn opens it by itself.
    async fn try_app(
        &self,
        call: (&str, &str),
        config_dir: &std::path::Path,
        id: &str,
        steps: &[Value],
    ) -> Option<crate::chat::canvas::trial::Look> {
        crate::chat::canvas::trial::look(self.app(), call, config_dir, id, steps).await
    }
    /// A `delegate` worker's: what its parent turn has left, shared with the other workers of
    /// its batch (change `shared-turn-budget`).
    fn shared_budget(
        &self,
    ) -> Option<std::sync::Arc<crate::chat::turn::shared_budget::SharedBudget>> {
        None
    }
    /// What this turn, or the turn a `delegate` worker belongs to, records for its routine's
    /// webhook; none for any other turn.
    fn webhook_turn(&self) -> Option<&std::sync::Arc<crate::chat::engine::WebhookTurn>> {
        None
    }
    /// A delegated turn is bounded by the scope already resolved for its parent.
    fn parent_scope(&self) -> Option<&crate::tools::session_scope::SessionScope> {
        None
    }
    /// The background commands (`terminal_start`) of the turn's task: one registry for the app,
    /// shared by a `delegate` worker with its parent, so the Terminal panel, the parent and the
    /// task's review all see and stop what a worker started.
    fn terminals(&self) -> std::sync::Arc<crate::chat::terminal::Terminals> {
        self.chat_state().part::<crate::chat::terminal::Terminals>()
    }
    /// Where this turn's waits for a model's service are listed, and under which chat: a
    /// `delegate` worker's under its parent's, so that the chat's "Try now" reaches them.
    fn waits(&self, conversation: &str) -> (std::sync::Arc<crate::chat::engine::Waits>, String) {
        (self.chat_state().part(), conversation.to_owned())
    }
    /// The folders the user approved for Code chats on this computer; none without the app.
    fn code_folders(&self) -> Vec<AllowedFolder> {
        self.app()
            .map(crate::settings::code_folders)
            .unwrap_or_default()
    }
}

/// The desktop app.
pub struct TauriHost {
    app: AppHandle,
    /// The conversation whose turn this host runs, when it runs one: its approvals and events
    /// move its code task's status (`task_slots`).
    turn: Option<String>,
    /// The agent the turn runs as ([`Host::act_as`]), for its approvals' entries.
    agent: std::sync::Mutex<Option<String>>,
    webhook: Option<std::sync::Arc<crate::chat::engine::WebhookTurn>>,
}

impl TauriHost {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            turn: None,
            agent: Default::default(),
            webhook: None,
        }
    }

    /// A host whose approval cards and status belong to `scope`: a chat, for an MCP server's
    /// interface shown in it, or `app:<id>` for a mini app's calls (`app_calls.rs`).
    pub fn scoped(app: AppHandle, scope: &str) -> Self {
        Self {
            app,
            turn: Some(scope.to_string()),
            agent: Default::default(),
            webhook: None,
        }
    }

    /// The host of `request`'s turn.
    pub fn turn(app: AppHandle, request: &crate::chat::engine::TurnRequest) -> Self {
        Self {
            app,
            turn: Some(request.conversation_id.clone()),
            agent: Default::default(),
            webhook: None,
        }
    }

    /// Records the turn for its routine's webhook ([`Host::webhook_turn`]).
    pub(crate) fn for_webhook(
        mut self,
        turn: Option<std::sync::Arc<crate::chat::engine::WebhookTurn>>,
    ) -> Self {
        self.webhook = turn;
        self
    }
}

impl TauriHost {
    /// A scheduled run about to pause for approval (R6.19): a desktop notification, since
    /// nobody may be watching, in the interface's language.
    fn tell_paused(&self) {
        let runs = self
            .chat_state()
            .part::<crate::chat::scheduled_runs::ScheduledRuns>();
        // Who wrote from a messenger is asked there.
        let routine = self.turn.as_deref().filter(|id| runs.attached(id));
        let Some(pause) = routine.and_then(|id| runs.pauses(id)) else {
            return;
        };
        let Ok(dir) = self.config_dir() else {
            return;
        };
        let ui_text = crate::chat::ui_language::shown_text(&dir);
        self.notify(
            &pause.title,
            &ui_text("Your routine needs your approval to continue."),
        );
    }
}

#[async_trait]
impl Host for TauriHost {
    fn config_dir(&self) -> Result<PathBuf, ChatError> {
        crate::settings::get_config_dir(&self.app).map_err(ChatError::Invalid)
    }

    fn emit(&self, event: ChatEvent) {
        crate::chat::task_slots::observe(&self.app, &event);
        crate::chat::engine::emit(&self.app, event);
    }

    fn chat_state(&self) -> &ChatState {
        self.app.state::<ChatState>().inner()
    }

    fn registry(&self) -> &ToolRegistry {
        self.app.state::<ToolRegistry>().inner()
    }

    async fn connect_model(&self, reference: &str) -> Result<DynModel<Completion>, ChatError> {
        let dir = self.config_dir()?;
        crate::chat::engine::connect_model(&dir, reference)
            .await
            .map_err(String::from)
            .map_err(ChatError::Invalid)
    }

    async fn approve(&self, tool: &ChatTool, input: &Value, why: &Why) -> ApprovalDecision {
        // The card names its chat; the task waiting is told here, for its status.
        self.waiting(Some(crate::chat::code::Waiting::Approval));
        self.tell_paused();
        let agent = self.agent.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let why = why.asked_by(agent);
        let decision = crate::chat::approval::request_approval(
            &self.app,
            tool,
            input,
            &why,
            self.turn.as_deref(),
        )
        .await;
        self.waiting(None);
        decision
    }

    fn act_as(&self, agent: Option<&str>) {
        *self.agent.lock().unwrap_or_else(|e| e.into_inner()) = agent.map(str::to_string);
    }

    fn waiting(&self, why: Option<crate::chat::code::Waiting>) {
        if let Some(id) = &self.turn {
            crate::chat::task_slots::waiting(&self.app, id, why);
        }
    }

    fn notify(&self, title: &str, body: &str) {
        crate::chat::engine::notify(&self.app, title, body);
    }

    fn app(&self) -> Option<&AppHandle> {
        Some(&self.app)
    }

    fn webhook_turn(&self) -> Option<&std::sync::Arc<crate::chat::engine::WebhookTurn>> {
        self.webhook.as_ref()
    }
}

/// A host for tests: scripted models by reference, a fixed answer to every approval, and a record
/// of what the turn emitted and asked.
#[cfg(test)]
pub(crate) mod testing {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    type Meanwhile = Box<dyn FnOnce(&TestHost) + Send>;

    pub struct TestHost {
        pub dir: tempfile::TempDir,
        pub state: ChatState,
        pub registry: ToolRegistry,
        pub models: Mutex<HashMap<String, DynModel<Completion>>>,
        pub events: Mutex<Vec<ChatEvent>>,
        pub on_emit: Option<fn(&TestHost, &ChatEvent)>,
        pub approvals: Mutex<Vec<String>>,
        /// When set, exercise the window's approval receipt path for this conversation.
        pub audit_approvals_for: Option<String>,
        /// The reason shown with each approval, as the card carries it.
        pub reasons: Mutex<Vec<String>>,
        /// What each approval card showed.
        pub cards: Mutex<Vec<Value>>,
        /// Each approval as the window gets it ([`crate::chat::approval::shown`]).
        pub shown: Mutex<Vec<Value>>,
        pub answer: Mutex<ApprovalDecision>,
        /// What happens while a card waits for its answer.
        pub meanwhile: Mutex<Option<Meanwhile>>,
        /// When set, a card is shown and never answered.
        pub card_stays: std::sync::atomic::AtomicBool,
        /// How long a card waits for its answer.
        pub card_takes: Mutex<std::time::Duration>,
        /// When set, nobody can answer a card ([`Host::can_answer`]).
        pub nobody: std::sync::atomic::AtomicBool,
        /// What [`Host::code_folders`] answers.
        pub code_folders: Mutex<Vec<AllowedFolder>>,
        /// Each wait the turn reported, in order ([`Host::waiting`]).
        pub waits: Mutex<Vec<Option<crate::chat::code::Waiting>>>,
        /// The steps of each app trial, and what each gives; with none left, apps cannot be tried.
        pub tried: Mutex<Vec<Vec<Value>>>,
        pub looks: Mutex<Vec<crate::chat::canvas::trial::Look>>,
        /// How long each trial takes.
        pub look_takes: Mutex<std::time::Duration>,
        /// What [`Host::webhook_turn`] answers, once set.
        pub(crate) webhook: std::sync::OnceLock<std::sync::Arc<crate::chat::engine::WebhookTurn>>,
    }

    impl TestHost {
        pub fn new() -> Self {
            Self {
                dir: tempfile::tempdir().expect("temp dir"),
                state: ChatState::default(),
                registry: ToolRegistry::new(),
                models: Mutex::new(HashMap::new()),
                events: Mutex::new(Vec::new()),
                tried: Mutex::default(),
                looks: Mutex::default(),
                look_takes: Mutex::default(),
                on_emit: None,
                approvals: Mutex::new(Vec::new()),
                audit_approvals_for: None,
                reasons: Mutex::new(Vec::new()),
                cards: Mutex::new(Vec::new()),
                shown: Mutex::new(Vec::new()),
                answer: Mutex::new(ApprovalDecision::Deny),
                meanwhile: Mutex::default(),
                card_stays: Default::default(),
                card_takes: Default::default(),
                nobody: Default::default(),
                code_folders: Mutex::new(Vec::new()),
                waits: Mutex::new(Vec::new()),
                webhook: Default::default(),
            }
        }

        /// Serves `model` for `reference`.
        pub(crate) fn model(&self, reference: &str, model: DynModel<Completion>) {
            self.models
                .lock()
                .unwrap()
                .insert(reference.to_string(), model);
        }

        pub(crate) fn events(&self) -> Vec<ChatEvent> {
            self.events.lock().unwrap().clone()
        }

        /// Answers a card, and keeps it as the window and a host with no card have it.
        fn answered(&self, tool: &ChatTool, input: &Value, why: &Why) -> ApprovalDecision {
            // As the app's host: the turn waits while the card is up.
            self.waiting(Some(crate::chat::code::Waiting::Approval));
            self.approvals.lock().unwrap().push(tool.name.clone());
            self.cards.lock().unwrap().push(input.clone());
            let shown = crate::chat::approval::shown(tool, input, why);
            self.shown.lock().unwrap().push(shown);
            let said = why.summary().unwrap_or_default();
            self.reasons.lock().unwrap().push(said);
            if let Some(change) = self.meanwhile.lock().unwrap().take() {
                change(self);
            }
            let answer = *self.answer.lock().unwrap();
            self.waiting(None);
            answer
        }

        /// The text the turn streamed, joined.
        pub fn streamed_text(&self) -> String {
            self.events()
                .into_iter()
                .filter_map(|e| match e {
                    ChatEvent::Text { text, .. } => Some(text),
                    _ => None,
                })
                .collect()
        }
    }

    #[async_trait]
    impl Host for TestHost {
        fn config_dir(&self) -> Result<PathBuf, ChatError> {
            Ok(self.dir.path().to_path_buf())
        }

        fn emit(&self, event: ChatEvent) {
            if let Some(check) = self.on_emit {
                check(self, &event);
            }
            self.events.lock().unwrap().push(event);
        }

        fn chat_state(&self) -> &ChatState {
            &self.state
        }

        fn registry(&self) -> &ToolRegistry {
            &self.registry
        }

        fn tries_apps(&self) -> bool {
            !self.looks.lock().unwrap().is_empty()
        }

        async fn try_app(
            &self,
            _call: (&str, &str),
            _config_dir: &std::path::Path,
            _id: &str,
            steps: &[Value],
        ) -> Option<crate::chat::canvas::trial::Look> {
            self.tried.lock().unwrap().push(steps.to_vec());
            let takes = *self.look_takes.lock().unwrap();
            tokio::time::sleep(takes).await;
            let mut looks = self.looks.lock().unwrap();
            (!looks.is_empty()).then(|| looks.remove(0))
        }

        async fn connect_model(&self, reference: &str) -> Result<DynModel<Completion>, ChatError> {
            self.models
                .lock()
                .unwrap()
                .get(reference)
                .cloned()
                .ok_or_else(|| format!("no scripted model for {reference}"))
                .map_err(ChatError::Invalid)
        }

        async fn approve(&self, tool: &ChatTool, input: &Value, why: &Why) -> ApprovalDecision {
            use crate::chat::approval::{Receipt, Who};
            let receipt = self.audit_approvals_for.as_deref().map(|id| {
                Receipt::prepare(Some(self.dir.path()), "test", tool, input, why, Some(id)).1
            });
            let answer = self.answered(tool, input, why);
            if self.card_stays.load(std::sync::atomic::Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            let takes = *self.card_takes.lock().unwrap();
            if !takes.is_zero() {
                tokio::time::sleep(takes).await;
            }
            if let Some(receipt) = receipt {
                let waited = std::time::Duration::ZERO;
                receipt.record(self.dir.path(), answer, Who::Person, waited);
            }
            answer
        }

        fn can_answer(&self) -> bool {
            !self.nobody.load(std::sync::atomic::Ordering::SeqCst)
        }

        fn waiting(&self, why: Option<crate::chat::code::Waiting>) {
            self.waits.lock().unwrap().push(why);
        }

        fn notify(&self, title: &str, _body: &str) {
            self.emit(ChatEvent::Notice {
                conversation_id: String::new(),
                text: format!("notification: {title}"),
            });
        }

        fn webhook_turn(&self) -> Option<&std::sync::Arc<crate::chat::engine::WebhookTurn>> {
            self.webhook.get()
        }

        fn code_folders(&self) -> Vec<AllowedFolder> {
            self.code_folders.lock().unwrap().clone()
        }
    }
}
