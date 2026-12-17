## Context

- R5.10 (`canvas/app-bridge.ts`, `toolkit/canvas/app_model.rs`) built the host bridge for mini apps: the main window listens for `message` events, accepts one only when `event.source` is the `contentWindow` of a frame `appFrame` registered for an artifact, and answers JSON-RPC `sampling/createMessage` through `chat_app_model`. Grants live in the envelope (`capabilities.requested`, `granted`, `grantedForVersion`); `ArtifactStore::grant_capability` clears every grant when the head moves, so a new version asks again. `Capability::Connection(id)` already parses (`connection:<id>`, `[A-Za-z0-9._-]`), and `ask` refuses `model` for an app that requests one (B13).
- Mini apps run in `<iframe sandbox="allow-scripts allow-forms allow-modals">` (opaque origin `null`, no same-origin, no popups, no top navigation) from `cortexapp://localhost/<id>/` under `APP_CSP` (`connect-src 'none'`, `frame-src 'none'`, `form-action 'none'`; scripts and styles also from three CDN hosts).
- MCP servers are `McpConnector`s (`src/tools/connectors/mcp.rs`, rmcp 3.12) in the `ToolRegistry` (`cortex-tools`). A model's call goes `turn::tools::execute` → the approval mode and the Decisor → `ToolRegistry::dispatch_with_transport` → the per-tool policy (`Ask` for every tool of a server added by hand), the untrusted-content gate (`exposure`, per run or conversation) and the registry's approval card → the server. Results of `mcp-*` connectors lose smuggled hidden text.
- The MCP Apps extension, specification `2026-01-26` (github.com/modelcontextprotocol/ext-apps, read through Context7 on 2026-12-17): a client advertises `capabilities.extensions["io.modelcontextprotocol/ui"] = {mimeTypes: ["text/html;profile=mcp-app"]}`; a tool's `_meta.ui = {resourceUri: "ui://…", visibility?: ["model" | "app"]}` (deprecated flat `_meta["ui/resourceUri"]`); `resources/read` returns `contents[{uri, mimeType: "text/html;profile=mcp-app", text | blob}]`. The view sends `ui/initialize` (`{appInfo, appCapabilities, protocolVersion}`), the host answers `McpUiInitializeResult` (`protocolVersion`, `hostInfo`, `hostCapabilities`, `hostContext`), the view sends `ui/notifications/initialized`, the host sends `ui/notifications/tool-input` (`{arguments}`) and `ui/notifications/tool-result` (a `CallToolResult`). The view may send `tools/call`, `resources/read`, `ui/open-link`, `ui/message`, `ui/update-model-context`, `ui/request-display-mode`, `sampling/createMessage`, `notifications/message`, `ui/notifications/size-changed`, `ping`; a host offers what its `hostCapabilities` say. The host "MUST reject `tools/call` from apps for tools that don't include `app` in visibility", must not list tools without `model` to the agent, and app-only tools are callable "from the same server connection only".

## Goals / Non-Goals

**Goals:** an MCP server's interface shows in the chat, sandboxed like a mini app; it can call its own server's tools and nothing else, each call through the model's gate; a mini app can read live data from the Ligações the person allowed for its version; B13 stays closed unless an advanced setting opens it; the bridge trusts no message it cannot tie to a frame it made.

**Non-Goals:** see the proposal's out-of-scope list.

## Decisions

### D1. Tool interface metadata (`cortex-tools`, `mcp/ui.rs`)

- `cortex_tools::registry::ToolUi { resource_uri: Option<String>, model: bool, app: bool }` and `ToolDefinition.ui: Option<ToolUi>` (serde default, skipped when `None`, not part of `fingerprint`, so no saved approval changes). `ToolUi::offered_to_model()` and `callable_by_app()`; an absent `ui` means both, as the spec's default `["model", "app"]`.
- MCP discovery (`tool_definition`) reads `_meta.ui.resourceUri`, `_meta.ui.visibility` and the deprecated `_meta["ui/resourceUri"]`. A URI that does not start with `ui://` is ignored. The tool cache keeps `ui`, so an app-only tool is never offered to the model before the server is reached.
- The client's `initialize` advertises the extension with the one MIME type (`ClientCapabilities.extensions`).
- `turn::tools::available` leaves out a tool whose `ui` says it is not for the model.

### D2. Reading a view (`Connector::ui_resource`, `ToolRegistry::ui_resource`)

`Connector::ui_resource(uri) -> Result<String, ToolError>` defaults to a refusal; `ConnectorHandle` forwards it. `McpConnector` answers only a `uri` that one of its own tools names as `resourceUri` (no reading arbitrary resources), with `resources/read`, the part whose `uri` matches and whose `mimeType` is `text/html;profile=mcp-app` (a `;` parameter list compared without spaces, case-insensitively), its `text` or base64 `blob`, at most 2 MB. `ToolRegistry::ui_resource(connector, uri)` refuses a connector that is unknown, switched off or not ready, as `dispatch` does.

### D3. Views kept and served (`chat/toolkit/mcp_views.rs`, layer 1)

- `McpViews` (a `ChatState` part): token → `View { connector_id, tool_name, resource_uri, html }`. `open(registry, connector, tool)` reads the tool's `ui.resource_uri` from the registry (never from the window), reads the HTML once per `(connector, uri)` per session (later opens reuse it and its token), and keeps at most 32 views (oldest dropped). The token is 128 random bits in hex, so a page cannot guess another view's address; the sandboxed frame cannot fetch anything anyway.
- `cortexapp://localhost/_mcp/<token>/` serves the HTML with `MCP_VIEW_CSP`, `APP_CSP` without any remote host: `default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:; connect-src 'none'; form-action 'none'; base-uri 'none'; frame-src 'none'; worker-src blob:`, `Cache-Control: no-store`. A server's `_meta.ui.csp`, `permissions` and `domain` are ignored and the host reports empty `sandbox.csp` and `sandbox.permissions`: the spec says hosts *may* honour them, and every remote origin is a channel out. Most MCP Apps are built as one file (the SDK's recommendation); one that needs a CDN shows its error in its frame.

### D4. A view in the chat (`canvas/mcp-view.ts`)

- `chat_mcp_view_tools()` lists the tools that have a view (`{name: safe_name("<connector>__<tool>"), connectorId, toolName}`); the window loads it once and again on `connectors:changed`.
- A finished, successful call of such a tool is a standalone part in the transcript (like a canvas card): a card with the server's name and the tool, and the frame `mcpViewFrame(token)` after `chat_mcp_view_open(connectorId, toolName)`. While the call runs, the card waits; a failed call stays in the activity list.
- The frame is made by the same function as an app's frame (`sandboxedFrame`, one `sandbox` attribute for both) and registered with the bridge as a view: `{kind: 'view', token, conversationId, tool, arguments, result}`, where `result` is the step's output parsed as a `CallToolResult` (text wrapped as one text block when it is not JSON).

### D5. The host side of the protocol (`app-bridge.ts`)

The bridge keeps one listener and one registry of frames, now of two kinds (`app` with its artifact id, `view` with its session). For a view:

| View sends | Host |
|---|---|
| `ui/initialize` | `{protocolVersion: "2026-01-26", hostInfo: {name: "Cortex", version}, hostCapabilities: {serverTools: {}, logging: {}, sandbox: {permissions: {}, csp: {}}}, hostContext: {toolInfo: {tool: {name}}, theme, displayMode: "inline", availableDisplayModes: ["inline"], locale, timeZone, platform: "desktop"}}` |
| `ui/notifications/initialized` | sends `ui/notifications/tool-input` `{arguments}`, then `ui/notifications/tool-result` (once per frame) |
| `tools/call` `{name, arguments}` | `chat_mcp_view_call(token, conversationId, name, arguments)` → the `CallToolResult`, or an error |
| `ui/notifications/size-changed` | the frame's height, 80 to 900 px |
| `ping` | `{}` |
| `notifications/message` | ignored (a server's log lines are its own) |
| anything else | error `-32601`, "not offered by this host" |

For an app frame the bridge answers `sampling/createMessage` (R5.10) and `tools/call` (D6); `ui/*` methods are views' only. `ui/resource-teardown` is not sent: a frame leaves the page when the transcript is drawn again, and Cortex keeps no state a view could lose (noted as a known gap in "Risks").

### D6. The `connections` capability for mini apps (`toolkit/canvas/app_connections.rs`, layer 1)

- **Declared.** The `canvas` tool's `capabilities` takes `model` and `connection:<server>` (the MCP server's id, as in its connector `mcp-<server>`); `app_model::request` becomes the one place that validates the list for both. A Ligação that is not an MCP server is refused at the call ("Only MCP servers can be used by apps for now").
- **Called.** The app sends `{jsonrpc, id, method: "tools/call", params: {connection?, name, arguments}}`; `connection` may be left out when the app declared exactly one. `chat_app_connection_call(id, connection, name, arguments)`:
  1. the app exists and is an app; `connection:<server>` is requested, else refused without asking;
  2. not granted for the head version → `NeedsApproval {title, connection}`; the bridge asks the person once per app and Ligação ("Let this app use “Server”? It can call the tools of this Ligação; each call that could change something asks first.") and `chat_app_grant(id, "connection:<server>")` records it (D6 of R5.10's store call, per version);
  3. the connector `mcp-<server>` exists; the tool exists on it and is callable by apps (`ui`); arguments are a JSON object of at most 16 KB;
  4. at most 30 calls a minute and 300 an hour per app (`AppCalls`, now with both windows);
  5. the call runs through the model's gate (D7), scope `app:<id>`;
  6. the result (a `CallToolResult`) goes back to the app, at most 256 KB.
- **Classification.** A confidential or restricted app's calls all ask the person (the tool is treated as one that can change something), so no argument derived from its content reaches a server without being seen on the card.

### D7. One gate for calls from frames (`chat/turn/app_calls.rs`, layer 2)

`app_calls::run(host, scope, connector_id, tool: &ToolDefinition, input, always_ask) -> Outcome` builds the `ChatTool` from the registry's definition and calls `turn::tools::execute` with `ApprovalMode::Ask`, the given scope as the conversation, `SessionScope::global()` and no page reads. So a frame's call meets exactly the model's gate: the approval rules (anything that can change something asks on every call, what is hard to undo always asks), the Decisor, the registry's per-tool policy and "Always allow", the untrusted-content gate and its exposure tracking for that scope, and the registry's approval card. Ask mode is fixed for frames, not the chat's mode: a page the person did not write should not inherit "Auto" (report 09 §11.2: "escrita exige aprovação em cada chamada"). Each call is written to the audit log (`kind: "tool"`, the frame's scope as the conversation, the tool marked "called by an interface" or "called by a mini app", the size of the answer).

Scopes: a view's calls use its chat's conversation id (its cards are drawn in that chat, and what it reads counts as read by that chat); an app's calls use `app:<id>` (an app is not tied to one chat). The host for both is `TauriHost::scoped(app, scope)`. The window draws an approval whose conversation starts with `app:` in a dialog over whatever is open (`app-approvals.ts`), with the same card as a chat's.

### D8. B13 (`app_model.rs`, `privacy.rs`)

- `PrivacySettings.apps_model_with_connections: bool`, default `false`; advanced setting `apps-model-with-ligacoes` in Privacy & permissions, "Apps may use the model and tools together" (the schema keeps the word "connection" out of setting labels: connections are set up only in Ligações). Turning it on warns first: "An app with both can pass what a connection returns to the model. Text from a connection can carry instructions written by someone else. The model answers without tools, but its answer can be wrong or misleading. Turn this on only for apps you trust."
- Off: `chat_app_model` refuses an app that requests a `connection:` ("needs the advanced setting …"), as R5.10 did. On: it is allowed; the app's classification still decides the model through the artifact gate (a confidential app gets a model on this computer or an error). The connections side is never blocked by B13: an app with only `connections` reads data and needs no setting.
- Why this is enough for injection: the app's model call has no tools and no backup model (R5.10 D7), so text that came from a Ligação can only change the text that comes back.

### D9. Origin and source

`AppBridge.handle` answers a message only when (a) `event.source` is the `contentWindow` of a registered frame still on the page and (b) `event.origin` is `"null"`, the opaque origin of a frame sandboxed without `allow-same-origin`. Replies go to that window only (`targetOrigin` must be `*` for an opaque origin; the window object is the address). Who is calling is the registration (artifact id or view token), never a field of the message. A frame that somehow ran with a real origin (a sandbox attribute lost) gets no answer.

### D10. Where things live

| Module | Layer |
|---|---|
| `cortex-tools` `ToolUi`, `ui_resource` | crate |
| `src/tools/connectors/mcp/ui.rs` | app tools (outside `chat`) |
| `chat/toolkit/mcp_views.rs`, `chat/toolkit/canvas/app_connections.rs` | 1 |
| `chat/turn/app_calls.rs` | 2 |
| `chat/commands/mcp_apps_commands.rs` (`chat_mcp_view_tools`, `chat_mcp_view_open`, `chat_mcp_view_call`, `chat_app_connection_call`) | 3 |
| `webview/pages/app/canvas/app-bridge.ts`, `mcp-view.ts`, `app-approvals.ts` | window |

## Approval and sandbox

Nothing new runs commands or reads files. Every tool call a frame makes goes through the model's own gate (D7) in Ask mode; a Ligação is used by an app only after the person allows it for that version; a confidential app's calls all ask. Frames keep the mini-app sandbox attribute and a policy without any remote origin; the HTML of a server's view is read only from that server, only at the address its tool names.

## Platforms

Linux, macOS and Windows alike. On Windows the frame address is `http://cortexapp.localhost/_mcp/<token>/`; the sandboxed frame's origin is still `null`, so the origin check (D9) holds everywhere.

## Risks / Trade-offs

- **No `ui/resource-teardown`.** The spec says the host must send it before removing a view; Cortex removes frames when the transcript is redrawn and does not wait. Views keep no state in Cortex, so nothing is lost on Cortex's side; a view that saves on teardown does not get the chance.
- **Views redraw.** A redrawn transcript reloads a view (as app cards today); the HTML is cached, so only the view's own `tools/call`s repeat, each through the gate and the limits.
- **Hand-added servers ask for every call** (their tools default to `Ask`), app-only tools included; the person can set a tool to run without asking in Ligações. That is the existing rule, not new friction.
- **A server's CDN-based view does not load** (D3). Accepted: the alternative opens remote origins to third-party code.
- **A live panel of a hand-added server asks often by default** (seen in the app check). After the chat has read the server's own answer, the untrusted-content gate asks before each further call that could send data out. On the model's path that is deliberate: a card's "Always allow" only sets the tool to run without asking (`remember_always`), and lifting the untrusted-content gate takes the separate "always allowed tools" list in Settings. Frames keep that default. The advanced setting **"“Always allow” also covers live panels"** (`always-allow-live-panels`, `PrivacySettings.always_allow_live_panels`, off; pt "Permitir sempre também para painéis ao vivo") lets a frame's call of a tool whose policy is Auto-approve pass the gate as an always-allowed one (`CallContext::frame_always`, checked next to `is_always_allowed` in `untrusted_gate`). Hidden text in the input still asks, exposure is still recorded, the rate and in-flight limits and the per-version approval of the Ligação stay, and a confidential app's calls never get it. Test: `always_allow_covers_a_live_panel_s_refresh_only_when_chosen`.

## Revisão de segurança

Done after the implementation (task 6.1), on the branch's diff, against the five threats the plan
names. Each finding was fixed in this change unless it says otherwise.

| Threat | What stops it | Finding and fix |
|---|---|---|
| **Message origin and source** | `AppBridge.handle` answers only a message whose `source` is the `contentWindow` of a frame it registered and still on the page, and whose `origin` is `"null"`; the caller is the registration (artifact id or view token), never a field of the message. Replies go to that window object only. | **Fixed:** a view could navigate itself to another address inside its frame; the sandbox keeps the new page's origin `"null"` and the window object is the same, so the bridge would have answered a page that is not the server's. An interface is one page: `mcpViewFrame` counts the frame's loads, and on a second one the bridge forgets the frame (`AppBridge.forget`) and the card says the interface was closed. Mini apps keep navigating between their own files (multi-file apps), as in R5.10. Tests: `app-bridge.test.ts` (other origins, an unregistered window, a forgotten frame). |
| **Frame escape** | The same `sandbox` attribute for apps and views (`sandboxedFrame`: no `allow-same-origin`, `allow-popups`, `allow-top-navigation`); `MCP_VIEW_CSP` has no remote origin (`connect-src 'none'`, `frame-src 'none'`, `form-action 'none'`); a server's `_meta.ui.csp`/`permissions` are ignored; only `index.html` under an unguessable token is served; the frame has no IPC (opaque origin). On Linux and Windows a frame's navigation to an outside address goes through the window's navigation handler (asks before opening the browser). | **Fixed:** the policy now carries `sandbox allow-scripts allow-forms allow-modals` too, so a view opened outside its frame (a navigation of the main window to its address) still has an opaque origin and no IPC. Test: `opens_and_serves_a_tool_s_interface_under_the_closed_policy`. **Known, not new:** on macOS sub-frame navigations skip the handler (`subframe_navigation.rs`, for payment frames), so a frame can navigate itself to an outside address carrying data in the URL; this holds for R5.10's apps as well and is left to that module's owner. The load check above still cuts the navigated page off the bridge. |
| **Tool-call loop with no limit** | Per view: 30 calls a minute (`View::take_call`). Per app: 30 a minute and 300 an hour (`ConnectionCalls`). Per frame: at most 4 requests waiting at once (`MAX_IN_FLIGHT`), so a loop cannot pile up approval cards or backend work. Every call that can change something asks, and a hand-added server's tools ask on every call. | None beyond the limits above; tests: `a_view_s_loop_stops_at_its_limit`, `thirty_calls_a_minute` (Rust), `a frame may have only a few calls waiting at once` (web). |
| **Exfiltration through tool args** | A view reaches only its own server, which already holds what the view shows; an app reaches only the Ligações it declared and the person allowed for this version. Arguments are an object of at most 16 KB. Every call passes the model's gate in Ask mode with the untrusted-content tracker for its scope (the chat for a view, `app:<id>` for an app): once that scope has read outside content, a call that can send data out asks, saying why. A confidential or restricted app's calls all ask, so its content never reaches a server unseen. B13 off keeps the model and Ligações apart; on, the model call still has no tools and the classification still keeps a confidential app on this computer. | None; tests: `what_a_view_read_counts_for_its_chat_s_untrusted_content_gate`, `a_confidential_app_asks_for_every_call`, `b13_on_still_keeps_a_confidential_app_here`. |
| **Confused deputy** | The view token names the server: a tool name is looked up only on that connector, and only tools whose `visibility` includes `app` can be called; model-only tools are refused. The `ui://` page read is one that the server's own tools name, from an enabled, unblocked connector. An app's `connection` must be declared and granted; the grant is per Ligação and per version. Approval cards carry the frame's scope and are answered only from that scope's view (`PendingApprovals.respond`). The conversation id of a view's calls comes from the window's own session, not from the frame. | None; tests: `a_view_calls_its_own_server_only`, `only_tools_an_app_may_call`, `each_ligacao_is_approved_on_its_own`, `a_new_version_asks_again`. |

Found in the app check and fixed: adding a server announces `connector:changed`, not
`connectors:changed`, so a view tool of a server added in this session was not recognised until
a restart; the window now reloads the list on both.

Other points checked: the HTML of a view is at most 2 MB and 32 views are kept (64 MB at worst);
an approval card raised by a mini app is drawn in a dialog (`app-approvals.ts`) and never pointed
to from a chat; a dismissed card is declined by its timeout, as in a chat.
