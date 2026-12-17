# Tasks: mcp-apps-bridge

## 1. Tool interfaces in the registry and the MCP connector

- [ ] 1.1 `cortex-tools`: `ToolUi`, `ToolDefinition.ui`, `Connector::ui_resource` (forwarded by the handle), `ToolRegistry::ui_resource`; tests (D1, D2)
- [ ] 1.2 `mcp/ui.rs`: read `_meta.ui` and the deprecated key, advertise the extension, read a view's HTML (own resources only, MIME type, size); tests (D1, D2)
- [ ] 1.3 `turn::tools::available` leaves out app-only tools; test

## 2. Views and calls from frames

- [ ] 2.1 `chat/toolkit/mcp_views.rs`: `McpViews` (tokens, cache, limit), `MCP_VIEW_CSP`, served at `_mcp/<token>/` from `app.rs`; tests (D3)
- [ ] 2.2 `chat/turn/app_calls.rs` and `TauriHost::scoped`: a frame's call through `turn::tools::execute` in Ask mode, audit; tests of the gate passthrough with the test host (D7)
- [ ] 2.3 `chat/toolkit/canvas/app_connections.rs`: declared, granted per version, the Ligação and tool checks, argument and result sizes, limits; `request` takes `connection:`; tests (D6)
- [ ] 2.4 `chat/commands/mcp_apps_commands.rs`: `chat_mcp_view_tools`, `chat_mcp_view_open`, `chat_mcp_view_call`, `chat_app_connection_call`; `chat_app_grant` takes the capability; permissions and capabilities (D4, D6)

## 3. B13

- [ ] 3.1 `PrivacySettings.apps_model_with_connections`, the advanced setting in the schema; `app_model::ask` reads it; tests: off refuses, on allows, classification still applies (D8)
- [ ] 3.2 The settings row with its warning on turning it on

## 4. The window

- [ ] 4.1 `app-bridge.ts`: frames of two kinds, the origin check, `tools/call` for apps with the per-Ligação question; tests: origin and source, undeclared, unapproved, refused (D5, D6, D9)
- [ ] 4.2 `mcp-view.ts`: the view card in the transcript, the handshake, the input and result, size changes, refusals; tests (D4, D5)
- [ ] 4.3 `app-approvals.ts`: an app's approval card in a dialog (D7)
- [ ] 4.4 `canvas` tool: `connection:<server>` in `capabilities` and the bridge call in its guidance

## 5. Strings and docs

- [ ] 5.1 Strings: `node scripts/ui-strings.mjs` and translations in pt (tu), es, fr, de, ar
- [ ] 5.2 `docs/architecture.md` (the new modules)

## 6. Review, app check and checks

- [ ] 6.1 Security review (origin and source, frame escape, call loops, exfiltration through tool arguments, confused deputy); fixes; "Revisão de segurança" in the design
- [ ] 6.2 App check on an own Xvfb with claude-haiku-5-5: a local MCP test server with a view and a feed tool; a mini app panel with live data; screenshots; test artifacts deleted
- [ ] 6.3 Run the checks of CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate mcp-apps-bridge --strict`
