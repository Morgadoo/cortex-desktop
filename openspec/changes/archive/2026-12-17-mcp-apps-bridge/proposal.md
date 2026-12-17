## Why

Roadmap phase **R6 (Agentes)**, package R6.10, from report 09 §14 (R6 row: "Capacidade `connections` das aplicações; painéis com dados vivos. Protocolo MCP Apps no anfitrião (interfaces de Ligações MCP no chat)") and §11.2 (the bridge, its capabilities and rules), with the owner's decisions **B12** (adopt the MCP Apps protocol as the apps' bridge) and **B13** (an app with `model` and `connections` together only in advanced mode).

R5.10 gave mini apps a host bridge (`canvas/app-bridge.ts`) with one capability, `model`, in MCP's `sampling/createMessage` shape. Two things are still missing: an MCP server that ships its own interface (a `ui://` resource, the MCP Apps extension, specification 2026-01-26) shows only JSON in the chat, and a mini app cannot read live data from a Ligação, so a "panel with live data" (report 09 §13, Sofia) is impossible.

## What Changes

- **MCP Apps host (B12).** Cortex advertises the MCP Apps extension (`io.modelcontextprotocol/ui`) to MCP servers. A tool whose definition points to a `ui://` resource (`_meta.ui.resourceUri`) shows that interface in the chat once its call finishes, in the same sandboxed frame as mini apps (same `sandbox` attribute, a policy at least as strict: no remote host at all). The host side of the protocol is the existing bridge: `ui/initialize`, the tool's input and result, `tools/call` back to the same server only (through the same approval gate as the model's calls), size changes and `ping`. Tools marked for the app only (`visibility: ["app"]`) are not offered to the model. What Cortex does not offer (opening links, sending chat messages, model context, reading other resources, sampling from a server's view) is refused and not advertised.
- **The `connections` capability for mini apps.** An app declares the Ligações it wants (`connection:<server>` in the `canvas` tool's `capabilities`, MCP servers only). The person approves each one, for the app's current version; a new version asks again. The app then calls only those Ligações' tools with JSON-RPC `tools/call` through the bridge; every call goes through the normal approval gate and the untrusted-content tracker, under its own scope (`app:<id>`), with per-app limits. A confidential or restricted app's every call asks, so nothing from it leaves without the person seeing it.
- **B13.** `model` and `connections` together stay refused by default. A new advanced setting in Privacy & permissions, "Apps may use the model and Ligações together" (off), allows it, with a warning when it is turned on. The app's classification still applies: a confidential app never sends to a cloud model.
- **Origin checks.** The bridge answers a message only from the window of a frame it made, whose origin is the sandbox's opaque `null`; the frame, not the message, says which app or server is speaking.
- **Security review** of the bridge (origin and source, frame escape, call loops, exfiltration through tool arguments, confused deputy), written in the design.
- Strings in five languages.

Out of scope: other app capabilities (`storage`, `files`, `network`, `artifacts`, `message`), Ligações other than MCP servers for apps (mail, files, shell, browser, OpenAPI servers, feeds), MCP Apps display modes other than inline, `ui/open-link`, `ui/message`, `ui/update-model-context`, server views in an app's own window, streaming partial tool input, a server's declared CSP domains and permissions (ignored: nothing remote loads), organisation policies.

## Capabilities

### New Capabilities

- `connections/mcp-apps`: an MCP server's interface shown in the chat, what the host answers, tool visibility, and the limits on a view's calls.

### Modified Capabilities

- `artifacts/app-sandbox`: the bridge checks the origin; the `connections` capability; B13 through the advanced setting.

## Impact

- `cortex-tools`: `ToolUi` and `ToolDefinition.ui`; `Connector::ui_resource`; `ToolRegistry::ui_resource`.
- `src/tools/connectors/mcp`: reads `_meta.ui`, advertises the extension, reads a view's HTML (new `mcp/ui.rs`).
- `chat/toolkit/mcp_views.rs` (layer 1): the views kept for a session, served at `cortexapp://localhost/_mcp/<token>/`.
- `chat/toolkit/canvas/app_connections.rs` (layer 1): declared, granted, checked; `app_model.rs` reads the B13 setting.
- `chat/turn/app_calls.rs` (layer 2): a call from a frame through the model's gate.
- `chat/commands/mcp_apps_commands.rs` (layer 3): four commands; `chat_app_grant` takes the capability.
- `chat/models/privacy.rs`: `PrivacySettings.apps_model_with_connections`; one advanced setting.
- Window: `canvas/app-bridge.ts` (frames of two kinds, origin check, `tools/call`), `canvas/mcp-view.ts` (the view card and its session), the approval card for an app's calls, the settings row.
