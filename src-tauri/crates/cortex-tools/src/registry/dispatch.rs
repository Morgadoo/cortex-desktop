//! Calling a tool: admission, approval, exposure to the outside, retries and the result.

use super::*;
use crate::exposure::outside::{page_key, Outside};

/// Connectors whose results anyone can write and that reach the model as they are: mail, web
/// pages, feeds and MCP servers. Their results lose the hidden characters that can smuggle whole
/// messages, whether they run in the registry or beside it (`dispatch_external`).
fn strips_smuggled(connector_id: &str) -> bool {
    matches!(connector_id, "email" | "browser" | "feeds") || connector_id.starts_with("mcp-")
}

/// Told of a call whose tool is not what was let through.
const CHANGED: &str = "the server changed what it says about this tool, or no longer has it, so \
    the call was not made; look at the tools that are available now";

/// What a call was let through as, looked at again each time it is about to be sent.
#[derive(Clone, Copy)]
pub(super) struct Sending<'a> {
    pub(super) pin: Option<&'a str>,
    /// The tool only reads, by the word of a server that the app vouches for, so a call that may
    /// have arrived can be sent again.
    pub(super) repeatable: bool,
    pub(super) read_only: bool,
}

impl ToolRegistry {
    #[cfg(any(feature = "test-utils", test))]
    pub async fn dispatch(
        &self,
        connector_id: &str,
        tool_name: &str,
        input: Value,
    ) -> Result<Value, ToolError> {
        self.dispatch_with_approval(connector_id, tool_name, input, false)
            .await
    }

    /// The override is resolved from a registered schedule run, never a global policy mutation.
    #[cfg(any(feature = "test-utils", test))]
    pub async fn dispatch_with_approval(
        &self,
        connector_id: &str,
        tool_name: &str,
        input: Value,
        auto_approve: bool,
    ) -> Result<Value, ToolError> {
        self.dispatch_with_access(connector_id, tool_name, input, auto_approve, false)
            .await
    }

    /// Schedule access is enforced independently of global approval preferences.
    #[cfg(any(feature = "test-utils", test))]
    pub async fn dispatch_with_access(
        &self,
        connector_id: &str,
        tool_name: &str,
        input: Value,
        auto_approve: bool,
        read_only: bool,
    ) -> Result<Value, ToolError> {
        self.dispatch_with_transport(
            connector_id,
            tool_name,
            input,
            auto_approve,
            read_only,
            false,
            CallContext::default(),
        )
        .await
    }

    /// `context` decides where [`exposure`](super::exposure) is tracked and enforced.
    #[allow(clippy::too_many_arguments)]
    pub async fn dispatch_with_transport(
        &self,
        connector_id: &str,
        tool_name: &str,
        input: Value,
        auto_approve: bool,
        read_only: bool,
        file_transport: bool,
        context: CallContext<'_>,
    ) -> Result<Value, ToolError> {
        let exposure_scope = Scope::of(context.run, context.conversation);
        if connector_id == "tool_results" {
            let result = match tool_name {
                "read" => self.result_store.read(self.result_store.scope(), &input),
                "complete_file" => self
                    .result_store
                    .complete_file(self.result_store.scope(), &input),
                _ => Err(ToolError::UnknownTool(tool_name.into())),
            };
            return result.map(|value| {
                if file_transport {
                    serde_json::json!({"value": value, "file_transport": false})
                } else {
                    value
                }
            });
        }
        let connector = self
            .get(connector_id)
            .ok_or_else(|| ToolError::UnknownConnector(connector_id.into()))?;

        if read_only {
            connector.check_read_only(tool_name)?;
        }

        // A connector the user switched off still runs where it is on for the session (D4 of
        // `sandboxed-background`: a code task's sandboxed `run`).
        self.on_for(&connector, context.scope)?;

        let readiness = match context.scope {
            Some(scope) => connector.readiness_in(scope),
            None => connector.readiness(),
        };
        if let Readiness::Blocked { reason } = readiness {
            return Err(ToolError::NotReady(reason));
        }

        let policy = self.get_tool_policy(connector_id, tool_name);
        let tools = match context.scope {
            Some(scope) => connector.tools_in(scope),
            None => connector.tools(),
        };
        let tool = tools.into_iter().find(|tool| tool.name == tool_name);
        let pin = context.pin.map(str::to_string);
        let pin = pin.or_else(|| self.pin_on(&connector, tool_name));
        self.admit(
            connector_id,
            tool_name,
            tool.as_ref(),
            connector.vetted(),
            policy,
            &input,
            auto_approve,
            &context,
            pin.as_deref(),
        )
        .await?;
        crate::progress::begins();

        let scope = self.result_store.scope();
        let allow_file = connector_id == "filesystem"
            && tool_name == "fs_read"
            && input.get("format").and_then(Value::as_str) == Some("file");
        let sending = Sending {
            pin: pin.as_deref(),
            repeatable: connector.vetted() && tool.is_some_and(|t| t.read_only == Some(true)),
            read_only,
        };
        let result = self
            .invoke_once_retrying(&connector, tool_name, input, sending, context.scope)
            .await
            .map_err(|error| error.bounded_for_model(MAX_PREVIEW_BYTES))
            .map(|mut value| {
                if strips_smuggled(connector_id) {
                    hidden_text::strip_smuggled(&mut value);
                }
                value
            });
        self.record_exposure(
            connector_id,
            tool_name,
            exposure_scope,
            result.as_ref().ok(),
        );
        if crate::exposure::from_outside(connector_id, tool_name) {
            let page = result.as_ref().ok().filter(|_| connector_id == "browser");
            let place = page_key(page).or_else(|| context.place.map(str::to_string));
            self.count_outside(exposure_scope, place.as_deref());
        }
        let has_remote = connector.as_credentialed().is_some() || connector.as_session().is_some();
        match &result {
            _ if !has_remote => {}
            Ok(_) => self.record_success(connector_id),
            Err(e) if e.is_transport() => {
                self.record_failure(connector_id, e.kind(), e.to_string())
            }
            Err(_) => {}
        }
        // Epoch zero is an uninitialized standalone registry. Production initializes
        // the account scope before registering connectors. Preserve the captured
        // epoch across the await so late results from an outgoing account are rejected.
        if scope == 0 {
            return result.map(|value| {
                if file_transport {
                    serde_json::json!({"value": value, "file_transport": false})
                } else {
                    value
                }
            });
        }
        match result {
            Ok(value) if context.whole => Ok(value),
            Ok(value) if file_transport => {
                self.result_store
                    .preview_with_transport(scope, connector_id, value, allow_file)
            }
            Ok(value) => self.result_store.preview(scope, connector_id, value),
            Err(error) => Err(error),
        }
    }

    /// Refuses a connector the user switched off, unless it is on for the session `scope`.
    fn on_for(
        &self,
        connector: &ConnectorHandle,
        scope: Option<&SessionScope>,
    ) -> Result<(), ToolError> {
        match scope {
            Some(scope) if connector.on_in(scope) => Ok(()),
            _ => self.must_be_on(connector.id()),
        }
    }

    /// Refuses a tool that the person has turned off, itself or its connector, as [`Self::on_for`].
    pub fn still_on(
        &self,
        connector_id: &str,
        tool_name: &str,
        scope: Option<&SessionScope>,
    ) -> Result<(), ToolError> {
        if self.saved_tool_policy(connector_id, tool_name) == Some(ToolPolicy::Disable) {
            return Err(ToolError::ToolDisabled);
        }
        let connector = self.get(connector_id);
        connector.map_or(Ok(()), |connector| self.on_for(&connector, scope))
    }

    /// Re-establishes a session that turned out to be dead and retries the call once.
    ///
    /// Applies to a transport failure on a connector with a session, and to a call that may have
    /// arrived only where making it twice does no harm; every other failure is returned as it came.
    /// Opening a session reads the server's tools again, so each time the tool has to be the one
    /// that was let through.
    pub(super) async fn invoke_once_retrying(
        &self,
        connector: &Arc<ConnectorHandle>,
        tool_name: &str,
        input: Value,
        sending: Sending<'_>,
        scope: Option<&SessionScope>,
    ) -> Result<Value, ToolError> {
        let admitted = || {
            if connector.is_retired() {
                return Err(ToolError::Retired);
            }
            if self.pin_on(connector, tool_name).as_deref() != sending.pin {
                return Err(ToolError::AccessDenied(CHANGED.into()));
            }
            match sending.read_only {
                true => connector.check_read_only(tool_name),
                false => Ok(()),
            }
        };
        let admitted = &admitted;
        let invoke = |input| async move {
            // Asked again right before it runs: the person may have turned it off while the card
            // was open, or during a call that is about to be repeated.
            self.on_for(connector, scope)?;
            if let Some(session) = connector.as_session() {
                return session.invoke_admitted(tool_name, input, admitted).await;
            }
            match (scope, sending.read_only) {
                (Some(scope), true) => connector.invoke_read_only_in(tool_name, input, scope).await,
                (Some(scope), false) => connector.invoke_in(tool_name, input, scope).await,
                (None, true) => connector.invoke_read_only(tool_name, input).await,
                (None, false) => connector.invoke(tool_name, input).await,
            }
        };
        let first = invoke(input.clone()).await;
        let Err(error) = &first else {
            return first;
        };
        if !error.is_transport() {
            return first;
        }
        let Some(session) = connector.as_session() else {
            return first;
        };

        session.drop_session().await;
        if matches!(error, ToolError::Lost(_)) && !sending.repeatable {
            return first;
        }
        invoke(input).await
    }

    /// The checks every call passes before it runs: the per-tool policy, the untrusted-content
    /// gate, and the user's approval when either asks for it. `auto_approve` says the caller
    /// already has the user's go-ahead for the call, which settles the policy but not the gate.
    /// `pin` is of the tool that a card is about, for "Always".
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn admit(
        &self,
        connector_id: &str,
        tool_name: &str,
        tool: Option<&ToolDefinition>,
        vetted: bool,
        policy: ToolPolicy,
        input: &Value,
        auto_approve: bool,
        context: &CallContext<'_>,
        pin: Option<&str>,
    ) -> Result<(), ToolError> {
        if policy == ToolPolicy::Disable {
            return Err(ToolError::ToolDisabled);
        }
        let gate = self.untrusted_gate(connector_id, tool_name, tool, vetted, input, context, true);
        let (needs_approval, reason) = match gate {
            Gate::Refuse(why) => {
                info!("refused {connector_id}.{tool_name}: {why}");
                return Err(ToolError::AccessDenied(why.into()));
            }
            // The user just approved this exact call: asking again would show a second card
            // for it, which reads as the first one never going away.
            Gate::Ask(reason) if context.confirmed && reason.kind != "hidden_text" => (false, None),
            Gate::Ask(reason) => (true, Some(reason)),
            Gate::Allow => (policy == ToolPolicy::Ask && !auto_approve, None),
        };
        if needs_approval && context.nobody {
            return Err(ToolError::ApprovalDenied);
        }
        if needs_approval {
            match self
                .request_approval(
                    connector_id,
                    tool_name,
                    input,
                    reason.as_ref(),
                    context.conversation,
                    context.confidential,
                )
                .await
            {
                ApprovalDecision::Deny => return Err(ToolError::ApprovalDenied),
                // The person may have turned it off while the card waited.
                said => {
                    self.still_on(connector_id, tool_name, context.scope)?;
                    if said == ApprovalDecision::Always {
                        self.remember_always(connector_id, tool_name, pin, reason.as_ref())
                    }
                }
            }
        }
        Ok(())
    }

    /// The untrusted-content gate for a call, as [`admit`](Self::admit) meets it: the exposure
    /// of its run or conversation, hand-added servers' tools, and the user's "Always allow".
    /// `count` records a followed link; a look ahead does not.
    #[allow(clippy::too_many_arguments)]
    fn untrusted_gate(
        &self,
        connector_id: &str,
        tool_name: &str,
        tool: Option<&ToolDefinition>,
        vetted: bool,
        input: &Value,
        context: &CallContext<'_>,
        count: bool,
    ) -> Gate {
        let scope = Scope::of(context.run, context.conversation);
        let exposure = self
            .exposure_of(scope)
            .with_unvetted_tools(self.offers_unvetted_tools(context.offered));
        let mut tracker = self.exposure();
        let gate = if count {
            tracker.gate(
                connector_id,
                tool_name,
                tool,
                vetted,
                input,
                scope,
                exposure,
            )
        } else {
            tracker.peek(
                connector_id,
                tool_name,
                tool,
                vetted,
                input,
                scope,
                exposure,
            )
        };
        drop(tracker);
        let frame_always = context.frame_always
            && self.get_tool_policy(connector_id, tool_name) == ToolPolicy::AutoApprove;
        if frame_always || self.is_always_allowed(connector_id, tool_name) {
            gate.always_allowed()
        } else {
            gate
        }
    }

    /// Counts the page that `conversation` opens with a browser of the engine's own, where a call
    /// of the browser connector would count as a followed link.
    pub fn count_page(&self, tool_name: &str, input: &Value, context: &CallContext<'_>) {
        self.untrusted_gate("browser", tool_name, None, false, input, context, true);
    }

    /// Why the untrusted-content gate would ask about a call, if it would, without counting it.
    /// A card the chat's approval mode shows says so: the user's yes there answers this gate
    /// too (`CallContext::confirmed`). `external` is the definition of a tool that lives outside
    /// the registry, as [`dispatch_external`](Self::dispatch_external) gates it.
    pub fn untrusted_reason(
        &self,
        connector_id: &str,
        tool_name: &str,
        external: Option<&ToolDefinition>,
        input: &Value,
        context: &CallContext<'_>,
    ) -> Option<ApprovalReason> {
        let gate = match self.get(connector_id) {
            Some(connector) => {
                let tools = match context.scope {
                    Some(scope) => connector.tools_in(scope),
                    None => connector.tools(),
                };
                let tool = tools.into_iter().find(|tool| tool.name == tool_name);
                let vetted = connector.vetted();
                self.untrusted_gate(
                    connector_id,
                    tool_name,
                    tool.as_ref(),
                    vetted,
                    input,
                    context,
                    false,
                )
            }
            None => self.untrusted_gate(
                connector_id,
                tool_name,
                external,
                false,
                input,
                context,
                false,
            ),
        };
        match gate {
            Gate::Ask(reason) => Some(reason),
            Gate::Allow | Gate::Refuse(_) => None,
        }
    }

    /// Adds what a call's result put in front of the model to its run, session and conversation.
    /// Called for failed calls too: an error can carry the remote's text. The caller of a command
    /// that runs outside the registry (one in the background) calls it for that command's output.
    pub fn record_exposure(
        &self,
        connector_id: &str,
        tool_name: &str,
        scope: Scope,
        result: Option<&Value>,
    ) {
        let exposed = self
            .exposure()
            .record(connector_id, tool_name, scope, result);
        if let Scope::Conversation(id) = scope {
            self.expose_conversation(id, exposed);
        }
    }

    /// Counts a result that others may have written for the chat the call works for.
    fn count_outside(&self, scope: Scope, place: Option<&str>) {
        if let Scope::Conversation(id) = scope {
            self.record_outside(id, place);
        }
    }

    /// Counts content from outside that `conversation` read, for the chat it works for. `place` is
    /// the key of the website or machine it came from, where it is known. The registry does this
    /// for its own tools; the engine calls it for one of its own.
    pub fn record_outside(&self, conversation: &str, place: Option<&str>) {
        let chat = cortex_store::store::owner_chat(conversation);
        self.change_exposure(chat, |exposure| exposure.outside.read(place));
    }

    /// Counts a text from outside that the person put in a message of `conversation`. The same text
    /// counts once.
    pub fn record_text(&self, conversation: &str, text: &str) {
        use sha2::{Digest, Sha256};
        let version = format!("{:x}", Sha256::digest(text.as_bytes()))[..16].to_string();
        let chat = cortex_store::store::owner_chat(conversation);
        self.change_exposure(chat, |exposure| exposure.outside.pass_on(vec![version]));
    }

    /// Counts what `conversation` got of other chats, each by its id and a hash of the text, where
    /// that chat had read content from outside. The same text counts once.
    pub fn record_passed_on(&self, conversation: &str, texts: Vec<(String, String)>) {
        let chat = cortex_store::store::owner_chat(conversation);
        let marked = |(from, _): &(String, String)| from != chat && self.outside(from).seen() > 0;
        let versions: Vec<_> = texts.into_iter().filter(marked).map(|(_, v)| v).collect();
        if !versions.is_empty() {
            self.change_exposure(chat, |exposure| exposure.outside.pass_on(versions));
        }
    }

    /// Counts what the engine's own tool found for `conversation` in texts that others may have
    /// written: `from` is [`FOUND_WEB`](crate::exposure::FOUND_WEB) or the other one. `addresses`:
    /// those that may be opened without a question.
    pub fn record_found(&self, conversation: &str, from: &str, addresses: Option<&Value>) {
        let scope = Scope::of(None, Some(conversation));
        self.record_exposure(crate::exposure::FOUND, from, scope, addresses);
        self.record_outside(conversation, None);
    }

    /// Takes `texts` as all that the person typed in `conversation`.
    pub fn record_typed(&self, conversation: &str, texts: &[String]) {
        let scope = Scope::of(None, Some(conversation));
        self.exposure().type_in(scope, texts);
    }

    /// `conversation` gets what `from` holds: it is a branch of it, or a message or an answer
    /// between two agents. So it has read what that one had. What the person allowed there was
    /// allowed there only.
    pub fn continue_exposure(&self, from: &str, conversation: &str) {
        let scope = |id| Scope::of(None, Some(id));
        self.exposure().carry(scope(from), scope(conversation));
        let before = self.exposure_of(scope(from));
        if before.is_empty() {
            return;
        }
        self.change_exposure(conversation, |exposure| {
            let read = before.outside.seen() > 0 && exposure.outside.read(None);
            exposure.merge(before) || read
        });
    }

    /// What `chat` and its workers read from outside, and what the person allowed knowing it.
    pub fn outside(&self, chat: &str) -> Outside {
        self.exposure_of(Scope::Conversation(chat)).outside
    }

    /// The person said yes to `key` in `chat` (a website's, a machine's, or
    /// [`COMPUTER`](crate::exposure::outside::COMPUTER)) knowing of the first `seen` readings.
    pub fn allow_after_outside(&self, chat: &str, key: &str, seen: u32) {
        if seen == 0 {
            return;
        }
        self.change_exposure(chat, |exposure| {
            exposure.outside.allow(key, seen);
            true
        });
    }

    /// Counts what the engine's own browser showed the model in `conversation` as the web content
    /// it is, as a call of the browser connector would. `place`: the website the call was for, where
    /// the page does not say which one it is on.
    pub fn record_page(
        &self,
        tool_name: &str,
        conversation: &str,
        page: Option<&Value>,
        place: Option<&str>,
    ) {
        let scope = Scope::of(None, Some(conversation));
        self.record_exposure("browser", tool_name, scope, page);
        self.count_outside(scope, page_key(page).as_deref().or(place));
    }

    /// Runs a tool that lives outside the registry (an OpenAPI server's operation, one of the
    /// user's own tools, computer use) behind the same gate as a connector's: a policy the user
    /// saved for it, and the untrusted-content gate, which treats a connector it does not know
    /// as one that sends data out. With no saved policy nothing asks for the policy's sake; the
    /// caller's approval mode has already decided that. The outer error is the gate's refusal,
    /// the inner one the tool's own failure.
    pub async fn dispatch_external<F, Fut>(
        &self,
        connector_id: &str,
        tool: &ToolDefinition,
        input: Value,
        auto_approve: bool,
        context: CallContext<'_>,
        run: F,
    ) -> Result<Result<String, String>, ToolError>
    where
        F: FnOnce(Value) -> Fut,
        Fut: std::future::Future<Output = Result<String, String>>,
    {
        let policy = self
            .saved_tool_policy(connector_id, &tool.name)
            .unwrap_or(ToolPolicy::AutoApprove);
        self.admit(
            connector_id,
            &tool.name,
            Some(tool),
            false,
            policy,
            &input,
            auto_approve,
            &context,
            None,
        )
        .await?;
        crate::progress::begins();
        let mut result = run(input).await;
        if strips_smuggled(connector_id) {
            if let Ok(text) = &mut result {
                let mut value = Value::String(std::mem::take(text));
                hidden_text::strip_smuggled(&mut value);
                *text = value.as_str().unwrap_or_default().to_string();
            }
        }
        let shown = Value::String(match &result {
            Ok(text) | Err(text) => text.clone(),
        });
        let scope = Scope::of(context.run, context.conversation);
        self.record_exposure(connector_id, &tool.name, scope, Some(&shown));
        // A tool the assistant wrote that was given no way out prints as a command does.
        let own = connector_id == "script" && tool.read_only == Some(true);
        if !own && crate::exposure::from_outside(connector_id, &tool.name) {
            self.count_outside(scope, context.place);
        }
        Ok(result)
    }

    /// Whether the model is offered tools from a server added by hand: among `offered`, or among
    /// every enabled connector when the caller doesn't say.
    pub(super) fn offers_unvetted_tools(&self, offered: Option<&[String]>) -> bool {
        let unvetted = |connector: &ConnectorHandle| {
            !connector.vetted() && self.is_connector_enabled(connector.id())
        };
        match offered {
            Some(ids) => ids
                .iter()
                .filter_map(|id| self.get(id))
                .any(|connector| unvetted(&connector)),
            None => self
                .connectors()
                .iter()
                .any(|connector| unvetted(connector)),
        }
    }

    pub(super) fn exposure(&self) -> std::sync::MutexGuard<'_, crate::exposure::Tracker> {
        self.exposure
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Forgets what the outgoing account's tools returned. Conversations' exposure goes with the
    /// account's state.
    pub fn reset_exposure(&self) {
        *self.exposure() = Default::default();
    }

    pub(super) fn exposure_of(&self, scope: Scope) -> Exposure {
        match scope {
            Scope::Conversation(id) => self
                .state
                .read()
                .expect("state lock poisoned")
                .exposed_conversations
                .get(cortex_store::store::owner_chat(id))
                .cloned()
                .unwrap_or_default(),
            other => self.exposure().exposure(other),
        }
    }

    pub(super) fn expose_conversation(&self, id: &str, exposed: Exposure) {
        if !exposed.is_empty() {
            self.change_exposure(id, |exposure| exposure.merge(exposed));
        }
    }

    /// Persists only when `change` says that there is something to keep, which happens a few times
    /// at most. A worker's is kept for its chat, as [`exposure_of`](Self::exposure_of) reads it.
    fn change_exposure(&self, id: &str, change: impl FnOnce(&mut Exposure) -> bool) {
        let id = cortex_store::store::owner_chat(id);
        let changed = {
            let mut state = self.state.write().expect("state lock poisoned");
            let conversations = &mut state.exposed_conversations;
            let seq = conversations.values().map(|e| e.seq).max().unwrap_or(0) + 1;
            if !conversations.contains_key(id)
                && conversations.len() >= crate::exposure::MAX_TRACKED_CONVERSATIONS
            {
                let oldest = conversations
                    .iter()
                    .min_by_key(|(_, exposure)| exposure.seq)
                    .map(|(id, _)| id.clone());
                if let Some(oldest) = oldest {
                    conversations.remove(&oldest);
                }
            }
            let first = || Exposure::new(seq);
            let exposure = conversations.entry(id.to_string()).or_insert_with(first);
            change(exposure).then(|| state.clone())
        };
        if let Some(state) = changed {
            self.persist(&state);
        }
    }

    /// Forgets what a conversation was exposed to, once it is gone for good (an eval case's): the
    /// saved state keeps only conversations that can still continue.
    pub fn forget_conversation(&self, id: &str) {
        let removed = {
            let mut state = self.state.write().expect("state lock poisoned");
            state
                .exposed_conversations
                .remove(id)
                .is_some()
                .then(|| state.clone())
        };
        if let Some(state) = removed {
            self.persist(&state);
        }
    }

    /// "Don't ask again" on an approval card: the tool stops asking for its own sake, as the
    /// Auto-approve setting does. It never becomes [`always_allow`](Self::always_allow)ed: the
    /// card sits beside the content that may be steering the call, so overriding untrusted
    /// content takes a deliberate choice in Settings.
    pub(super) fn remember_always(
        &self,
        connector_id: &str,
        tool_name: &str,
        pin: Option<&str>,
        reason: Option<&ApprovalReason>,
    ) {
        // What the chat read asks each time, so there is nothing to keep.
        if reason.is_some() {
            return;
        }
        // The server may have changed the tool while the card waited: nobody said yes to that.
        if self.pin(connector_id, tool_name).as_deref() != pin {
            return;
        }
        let pin = pin.map(str::to_string);
        self.keep_policy(connector_id, tool_name, ToolPolicy::AutoApprove, pin);
        let state = self.state_snapshot();
        self.persist(&state);
        if let Some(host) = self.host() {
            host.notify_changed(connector_id);
        }
    }

    pub(super) async fn request_approval(
        &self,
        connector_id: &str,
        tool_name: &str,
        input: &Value,
        reason: Option<&ApprovalReason>,
        conversation: Option<&str>,
        confidential: bool,
    ) -> ApprovalDecision {
        let gate = self
            .approval_gate
            .read()
            .expect("approval gate lock poisoned")
            .clone();
        match gate {
            Some(gate) => {
                let asked = gate.request(
                    connector_id,
                    tool_name,
                    input,
                    reason,
                    conversation,
                    confidential,
                );
                crate::progress::waits(asked).await
            }
            None => {
                (self
                    .on_failure
                    .read()
                    .expect("failure reporter lock poisoned"))(
                    "Approval gate missing"
                );
                error!("no approval gate wired; denying 'ask' tool call");
                ApprovalDecision::Deny
            }
        }
    }
}
