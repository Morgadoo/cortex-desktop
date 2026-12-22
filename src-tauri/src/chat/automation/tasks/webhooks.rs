//! A finished run posted to the task's webhook, in a shape Slack and Discord read too.

use super::*;
use crate::chat::{
    agents, egress, engine::Finish, privacy, providers, run_results, store::Conversation,
};
use rig_core::completion::message::{AssistantContent, Message, UserContent};

/// A follow-up may use an existing personal chat. A missing follow-up, a different agent
/// or a different routine's chat cannot establish permission to share even the title.
pub(in crate::chat) fn webhook_allowed(
    dir: &Path,
    task: &Task,
    chat: &Conversation,
    agent: Option<&agents::Agent>,
) -> bool {
    if chat.confidential
        || chat.temporary
        || !valid_id(&chat.id)
        || !valid_id(&task.id)
        || task.agent_id != chat.agent_id
        || task.agent_id.as_ref() != agent.map(|a| &a.id)
        || chat.task_id.as_ref().is_some_and(|id| id != &task.id)
        || match &task.reply_in {
            Some(id) => id != &chat.id,
            None => chat.task_id.as_ref() != Some(&task.id),
        }
    {
        return false;
    }
    // The usual settings loaders recover from damaged files with permissive defaults.
    let Ok(settings) =
        SettingsFile::<privacy::PrivacySettings>::sealed("chat/privacy.json").try_load(dir)
    else {
        return false;
    };
    let class = agent
        .and_then(|a| a.results_classification)
        .unwrap_or(settings.default_classification);
    if class.stays_here() {
        return false;
    }
    if let Some(agent) = agent {
        let mut current = agents::load(dir).into_iter().filter(|a| a.id == agent.id);
        if current.next().as_ref() != Some(agent) || current.next().is_some() {
            return false;
        }
    }
    true
}

/// A later turn, edit or branch selection may reuse both the chat and message index.
pub(in crate::chat) fn same_webhook_chat(chat: &Conversation, latest: &Conversation) -> bool {
    !chat.confidential
        && !chat.temporary
        && !latest.confidential
        && !latest.temporary
        && latest.id == chat.id
        && latest.created_at == chat.created_at
        && latest.task_id == chat.task_id
        && latest.agent_id == chat.agent_id
        && latest.updated_at == chat.updated_at
        && latest.messages == chat.messages
        && latest.times == chat.times
        && latest.branches == chat.branches
        && latest.limit_stop == chat.limit_stop
        && latest.project_id == chat.project_id
        && latest.code_task_id == chat.code_task_id
}

pub(in crate::chat) struct WebhookRun<'a> {
    pub task: &'a Task,
    pub agent: Option<&'a agents::Agent>,
    pub id: &'a str,
    pub report: Option<&'a run_results::Publication>,
    pub chat: &'a Conversation,
    pub before: usize,
    pub status: TaskStatus,
    pub finish: Finish,
    pub complete: bool,
}

impl WebhookRun<'_> {
    fn payload(&self, dir: &Path) -> Option<serde_json::Value> {
        let task = self.task;
        let chat = self.chat;
        if !webhook_allowed(dir, task, chat, self.agent)
            || !valid_id(self.id)
            || crate::chat::store::last_prompt(chat) != Some(self.before)
            || !matches!(
                self.status,
                TaskStatus::Ok | TaskStatus::Failed | TaskStatus::TimedOut
            )
        {
            return None;
        }
        match (self.agent, self.report) {
            (None, None) => {}
            (Some(agent), Some(report))
                if report.allows_webhook(dir, &agent.id, &task.id, &chat.id, self.id) => {}
            _ => return None,
        }
        // record_invocation_end returns a status even if saving failed. Require the exact
        // durable run and the still-configured destination, never a join by chat alone.
        let tasks = TASKS_FILE.try_load(dir).ok()?;
        let mut matching = tasks.iter().filter(|t| t.id == task.id);
        let saved = matching.next()?;
        let run = saved.runs.last()?;
        if matching.next().is_some()
            || saved.created_at != task.created_at
            || saved.webhook != task.webhook
            || saved.title != task.title
            || saved.agent_id != task.agent_id
            || saved.reply_in != task.reply_in
            || saved.last_status != Some(self.status)
            || saved.last_conversation.as_ref() != Some(&chat.id)
            || run.run_id.as_deref() != Some(self.id)
            || run.conversation_id != chat.id
            || run.status != self.status
            || tasks
                .iter()
                .flat_map(|t| &t.runs)
                .filter(|r| r.run_id.as_deref() == Some(self.id))
                .count()
                != 1
        {
            return None;
        }
        let latest = crate::chat::store::load_conversation(dir, &chat.id).ok()?;
        if !same_webhook_chat(chat, &latest) {
            return None;
        }
        let answer = if self.finish == Finish::Verified
            && self.complete
            && self.status == TaskStatus::Ok
            && run.problem.is_none()
            && chat.limit_stop.is_none()
        {
            final_answer(chat.messages.get(self.before..)?)
        } else {
            String::new()
        };
        Some(webhook_payload(task, &chat.id, self.status, &answer))
    }
}

fn final_answer(messages: &[Message]) -> String {
    let Some((Message::Assistant(answer), prior)) = messages.split_last() else {
        return String::new();
    };
    // A tool call with a text preamble is not a final answer. Never fall back to earlier text.
    if answer.tool_calls().next().is_some() || !matches!(prior.first(), Some(Message::User { .. }))
    {
        return String::new();
    }
    for message in prior.iter().skip(1) {
        let Message::User { content } = message else {
            continue;
        };
        if !content
            .iter()
            .all(|p| matches!(p, UserContent::ToolResult(r) if !r.is_error))
        {
            return String::new();
        }
    }
    let text = answer
        .content
        .iter()
        .filter_map(|part| match part {
            AssistantContent::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    // Some local servers put the reasoning block in a plain text part.
    let lower = text.to_ascii_lowercase();
    if ["<think", "</think", "<reasoning", "</reasoning"]
        .iter()
        .any(|tag| lower.contains(tag))
    {
        return String::new();
    }
    text
}

/// What a webhook receives when a run finishes.
pub(in crate::chat::automation) fn webhook_payload(
    task: &Task,
    conversation_id: &str,
    status: TaskStatus,
    answer: &str,
) -> serde_json::Value {
    let answer = if status == TaskStatus::Ok {
        crate::support::text::clip(answer, 20_000)
    } else {
        String::new()
    };
    serde_json::json!({
        "event": "task.finished",
        "task": { "id": task.id, "title": task.title },
        "status": status.as_str(),
        "conversationId": conversation_id,
        "answer": answer,
        // Slack and Discord incoming webhooks read these fields.
        "text": format!("{}: {}", task.title, crate::support::text::clip(&answer, 3_000)),
        "content": format!("**{}**\n{}", task.title, crate::support::text::clip(&answer, 1_900)),
        "finishedAt": chrono::Utc::now(),
    })
}

fn destination(dir: &Path, address: &str) -> Option<url::Url> {
    let address = address.trim();
    if !address.starts_with("https://") && !address.starts_with("http://") {
        return None;
    }
    let url = url::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let profiles = SettingsFile::<providers::ProvidersFile>::sealed("chat/providers.json")
        .try_load(dir)
        .ok()?
        .profiles;
    if let Err(blocked) = egress::decide(
        profiles.private,
        profiles.private_web_search,
        egress::Purpose::Webhook,
        url.as_str(),
    ) {
        log::info!("{blocked}");
        return None;
    }
    Some(url)
}

pub(in crate::chat) async fn notify_webhook(dir: &Path, run: WebhookRun<'_>) {
    let Some(payload) = run.payload(dir) else {
        return;
    };
    let Some(url) = run
        .task
        .webhook
        .as_deref()
        .and_then(|u| destination(dir, u))
    else {
        return;
    };
    // No redirect (including 307/308) may replay this body. Even a local target must
    // stay on this computer when a system proxy is set.
    let timeout = Duration::from_secs(15);
    let client = if egress::on_this_computer(url.as_str()) {
        reqwest::Client::builder()
            .user_agent(crate::support::http::USER_AGENT)
            .timeout(timeout)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .ok()
    } else {
        crate::support::http::direct_client(timeout).ok()
    };
    let Some(client) = client else {
        return;
    };
    // reqwest errors may contain the full URL, including a secret path or query.
    match client.post(url).json(&payload).send().await {
        Ok(r) if r.status().is_success() => {}
        Ok(r) => log::warn!("routine webhook returned HTTP {}", r.status().as_u16()),
        Err(_) => log::warn!("routine webhook request failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{artifacts::ArtifactStore, code::Unverified, store};
    use cortex_artifacts::{Classification, RunTrigger};
    use rig_core::completion::message::{AssistantMessage, ToolResultContent};
    use serde_json::{json, Value};

    fn fixture(dir: &Path, url: &str, agent: Option<&agents::Agent>) -> (Task, Conversation) {
        let task: Task = serde_json::from_value(json!({
            "id":"routine", "title":"Brief", "prompt":"USER-MARKER", "replyIn":"chat",
            "frequency":{"kind":"daily","time":"08:00"}, "createdAt":"2026-12-17T08:00:00Z",
            "webhook":url, "agentId":agent.map(|a| &a.id)
        }))
        .unwrap();
        if let Some(a) = agent {
            agents::save(dir, a.clone()).unwrap();
        }
        let mut chat = Conversation::new("chat".into(), None, None);
        chat.agent_id.clone_from(&task.agent_id);
        chat.messages = vec![
            Message::user("old"),
            Message::assistant("OLD-MARKER"),
            Message::user("USER-MARKER"),
            Message::assistant("NEW-MARKER"),
        ];
        store::save_conversation(dir, &chat).unwrap();
        save(dir, task.clone()).unwrap();
        record_invocation_end(dir, &task.id, &chat.id, Some("attempt"), None);
        (task, chat)
    }

    fn run<'a>(task: &'a Task, chat: &'a Conversation) -> WebhookRun<'a> {
        WebhookRun {
            task,
            chat,
            agent: None,
            report: None,
            id: "attempt",
            before: 2,
            status: TaskStatus::Ok,
            finish: Finish::Verified,
            complete: true,
        }
    }

    #[test]
    fn only_final_assistant_text_can_reach_any_message_field() {
        let call = AssistantContent::tool_call(
            "call",
            "read".try_into().unwrap(),
            json!({"item":"ARG-MARKER"}),
        );
        let AssistantContent::ToolCall(c) = &call else {
            unreachable!()
        };
        let mut result = c.result(vec![ToolResultContent::text("TOOL-MARKER")]);
        let thought = AssistantContent::Reasoning(
            serde_json::from_value(json!({"text":"THOUGHT-MARKER"})).unwrap(),
        );
        let mut messages = vec![
            Message::user("USER-MARKER"),
            Message::Assistant(AssistantMessage::new(vec![
                AssistantContent::text("PREAMBLE-MARKER"),
                call,
            ])),
        ];
        assert!(final_answer(&messages).is_empty());
        messages.push(Message::tool_results(vec![result.clone()]));
        assert!(final_answer(&messages).is_empty());
        messages.push(Message::Assistant(AssistantMessage::new(vec![
            thought.clone()
        ])));
        assert!(final_answer(&messages).is_empty());
        messages.push(Message::Assistant(AssistantMessage::new(vec![
            thought,
            AssistantContent::text("NEW-MARKER"),
        ])));
        assert_eq!(final_answer(&messages), "NEW-MARKER");
        result.is_error = true;
        messages[2] = Message::tool_results(vec![result]);
        assert!(final_answer(&messages).is_empty());
        assert!(final_answer(&messages[..1]).is_empty());
        assert!(final_answer(&[]).is_empty());
        assert!(final_answer(&[
            Message::user("request"),
            Message::assistant("<think>PRIVATE</think>Answer")
        ])
        .is_empty());
    }

    #[test]
    fn status_without_an_answer_for_an_incomplete_or_unsuccessful_attempt() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let (task, chat) = fixture(d, "https://example.org/hook", None);
        for finish in [
            Finish::Cancelled,
            Finish::Stopped,
            Finish::Unverified(Unverified::NoTest),
        ] {
            let payload = WebhookRun {
                finish,
                ..run(&task, &chat)
            }
            .payload(d)
            .unwrap();
            assert_eq!(payload["answer"], "");
            assert!(!payload.to_string().contains("MARKER"));
        }
        for problem in [
            RunProblem::NoAnswer,
            RunProblem::StepsFailed { count: 1 },
            RunProblem::TimedOut,
        ] {
            let status =
                record_invocation_end(d, &task.id, &chat.id, Some("attempt"), Some(problem));
            let payload = WebhookRun {
                status,
                ..run(&task, &chat)
            }
            .payload(d)
            .unwrap();
            assert_eq!(payload["status"], status.as_str());
            assert!(!payload.to_string().contains("MARKER"));
        }
    }

    #[test]
    fn publication_and_its_current_class_are_required_for_the_exact_run() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let agent = agents::Agent {
            id: "agent".into(),
            name: "Test".into(),
            ..Default::default()
        };
        let (task, chat) = fixture(d, "https://example.org/hook", Some(&agent));
        let mut delivery = WebhookRun {
            agent: Some(&agent),
            ..run(&task, &chat)
        };
        let mut attempt = run_results::Run {
            id: "attempt".into(),
            agent: &agent,
            task: &task,
            chat_id: &chat.id,
            start: store::RunStart {
                attribution: None,
                model: "local/mock".into(),
                effort: store::Speed::Fast,
                place: store::RunPlace::Computer,
            },
            trigger: RunTrigger::Schedule,
            started: Utc::now(),
            ended: Utc::now(),
            messages: &chat.messages[2..],
            finished: true,
            problem: None,
            confidential: false,
            skipped_sites: &[],
        };
        assert!(delivery.payload(d).is_none());
        let report = run_results::publish(d, &attempt).unwrap();
        delivery.report = Some(&report);
        assert_eq!(delivery.payload(d).unwrap()["answer"], "NEW-MARKER");
        let artifacts = ArtifactStore::local(d);
        let id = artifacts.list().remove(0).id;
        artifacts
            .set_classification(&id, Classification::Restricted)
            .unwrap();
        assert!(delivery.payload(d).is_none());
        attempt.id = "another".into();
        let other = run_results::publish(d, &attempt).unwrap();
        artifacts
            .set_classification(&id, Classification::Internal)
            .unwrap();
        assert!(!other.allows_webhook(d, &agent.id, &task.id, &chat.id, &attempt.id));
        assert!(!report.allows_webhook(d, &agent.id, &task.id, &chat.id, &attempt.id));
        artifacts.delete(&id).unwrap();
        assert!(delivery.payload(d).is_none());
    }

    #[tokio::test]
    async fn private_or_ambiguous_runs_make_zero_requests_and_redirects_never_replay() {
        let dir = egress::private_folder(true);
        let d = dir.path();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "http://{}/hook?key=URL-MARKER",
            listener.local_addr().unwrap()
        );
        let (tx, mut requests) = tokio::sync::mpsc::unbounded_channel();
        let app = axum::Router::new().fallback(move |axum::Json(body): axum::Json<Value>| {
            let tx = tx.clone();
            async move {
                tx.send(body).unwrap();
                axum::response::Redirect::temporary("/elsewhere")
            }
        });
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let (task, chat) = fixture(d, &url, None);
        let send = || notify_webhook(d, run(&task, &chat));
        send().await;
        let payload = requests.try_recv().unwrap();
        assert_eq!(payload["answer"], "NEW-MARKER");
        assert_eq!(payload["text"], "Brief: NEW-MARKER");
        assert_eq!(payload["content"], "**Brief**\nNEW-MARKER");
        for marker in ["URL-MARKER", "OLD-MARKER", "USER-MARKER"] {
            assert!(!payload.to_string().contains(marker));
        }
        assert!(requests.try_recv().is_err());
        for temporary in [false, true] {
            let mut changed = chat.clone();
            changed.confidential = !temporary;
            changed.temporary = temporary;
            store::save_conversation(d, &changed).unwrap();
            send().await;
            notify_webhook(d, run(&task, &changed)).await;
        }
        let mut changed = chat.clone();
        changed.messages[3] = Message::assistant("OTHER-MARKER");
        store::save_conversation(d, &changed).unwrap();
        send().await;
        store::save_conversation(d, &chat).unwrap();
        notify_webhook(
            d,
            WebhookRun {
                before: 0,
                ..run(&task, &chat)
            },
        )
        .await;
        notify_webhook(
            d,
            WebhookRun {
                id: "another",
                ..run(&task, &chat)
            },
        )
        .await;
        privacy::save(
            d,
            &privacy::PrivacySettings {
                default_classification: Classification::Restricted,
                ..Default::default()
            },
        )
        .unwrap();
        send().await;
        privacy::save(d, &Default::default()).unwrap();
        let mut duplicate = load(d);
        duplicate.push(duplicate[0].clone());
        super::super::store(d, &duplicate).unwrap();
        send().await;
        super::super::store(d, &duplicate[..1]).unwrap();
        let mut replaced = task.clone();
        replaced.webhook = None;
        save(d, replaced).unwrap();
        send().await;
        super::super::store(d, &duplicate[..1]).unwrap();
        store::delete_conversation(d, &chat.id).unwrap();
        send().await;
        store::save_conversation(d, &chat).unwrap();
        std::fs::write(d.join("chat/privacy.json"), "{").unwrap();
        send().await;
        assert!(requests.try_recv().is_err());
        server.abort();
        assert!(destination(d, "https://example.org/hook").is_none());
        assert!(destination(d, "http://user:pass@127.0.0.1/").is_none());
        assert!(destination(d, "file:///test").is_none());
        std::fs::write(d.join("chat/providers.json"), "{").unwrap();
        assert!(destination(d, &url).is_none());
    }
}
