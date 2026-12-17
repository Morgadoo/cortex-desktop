## Context

Three mechanisms run the user's own code during a chat today:

- **Hooks** (`turn/hooks.rs`, `chat/hooks.json`): shell commands at `before_tool`, `after_tool` and `turn_end`, with the event as JSON on standard input, run in the chat's folder with the user's shell for at most 60 s. Settings → Developer → Hooks. Claude plugins bring theirs, off until the user looks.
- **Functions** (`turn/functions.rs`, 337 lines, `chat/functions.json`): Open WebUI's filters (`inlet` on the user's message, `outlet` on the finished answer; print new text, nothing, or `{"block": "why"}`; a failing filter is skipped) and pipes (a "model" made of code, `fn/<id>` in the model menu). Python, JavaScript or Bash in the code sandbox. Settings → Developer → Functions.
- **Your tools** (`toolkit/custom_tools.rs`, 370 lines, `chat/tools/<name>/tool.json`): a script plus an input schema, offered as `tool__<name>`, run in the code sandbox (plain JavaScript in the WebAssembly sandbox), every call through the approval gate.

Next to them, **script tools** (`toolkit/script_tools/`) are tools the assistant writes: JavaScript `function main(args)` in the WebAssembly sandbox, saved as a candidate, promoted only when the user approves the script and the access it asks for, signed, monitored, versioned in History.

## Goals / Non-Goals

**Goals:** a hook can do everything a filter did (the plan's check: "um hook faz o que uma Function fazia", by test); Functions, pipes and custom tools are gone from code, settings and strings in five languages; the user still writes tools by hand, as script tools; approval semantics of `cortex-kernel` unchanged.

**Non-Goals:** R8.10's single tool base; converting stored Functions or tools; sandboxing hooks.

## Decisions

### D1. Two new hook events for messages and answers

`before_send` runs on the user's message before it is saved and sent; `after_answer` runs on the finished answer (a turn that ended without being cancelled, whose last message is text) before it is kept. The event JSON has `event`, `conversationId`, `text`, `model` and `workdir`, plus `CORTEX_EVENT` and `CORTEX_CONVERSATION` in the environment, like the other hooks. The hooks run in the order listed, each on the previous one's text.

What the command prints decides, as a filter's output did (the parser moves from `functions.rs` into `hooks.rs` as `verdict`):

| Output | Effect |
|---|---|
| exit 0, nothing printed | the text stays |
| exit 0, text | the text is replaced by it (`{"text": "..."}` also accepted) |
| exit 0, `{"block": "why"}`, or exit 2 | refused: the message is not sent ("Not sent. why"), or the answer is withheld |
| any other exit, no start, timeout | a failure: see D2 |

Exit 2 blocks as it does for `before_tool`, so one rule holds for every hook. The matcher field is unused for these events, as for `turn_end`.

Alternatives: keep Functions and drop Hooks' overlap (rejected: hooks also guard tool calls and come with Claude plugins, which Functions cannot); map Claude Code's `UserPromptSubmit` onto `before_send` (rejected: its output adds context, it does not replace the prompt).

### D2. If a message hook fails: send anyway (default) or stop

Filters skipped a failing filter so a bug did not stop the chat; a privacy filter that fails, though, lets unredacted text through. Both are valid, so by the owner's rule the default is the old behaviour and each `before_send`/`after_answer` hook gets an option **If it fails: Send anyway / Stop** (`stopOnFailure` in `hooks.json`, false by default). It lives in the Hooks card, which is already behind "Mostrar opções avançadas" (Settings → Developer). With Stop, a failing `before_send` hook refuses the message ("Not sent. <hook> failed: …") and a failing `after_answer` hook withholds the answer.

### D3. Pipes go, with no replacement in this change

A pipe is a model made of code. Models come from providers in Ligações: a local OpenAI-compatible server, an ACP agent or an agent CLI covers what a pipe did, so `fn/<id>` models, `answer_with_pipe` and "Your functions" in the model menu are removed. A chat whose model was a pipe fails like any chat whose model is no longer set up.

### D4. Your own tools are script tools written from the card

`custom_tools.rs` is deleted. The "Your tools" card (Settings → Developer) now:

- lists every script tool (`chat_script_tools`, a small view: name, description, status, whether it came from a chat, its network hosts), the assistant's and the user's;
- has **New tool** / **Edit**: name, description, input schema, test arguments, network hosts (optional) and the JavaScript `function main(args)`. **Save** calls `chat_write_script_tool`, which runs `script_tools::create` (a candidate, tested once on the test arguments with no access) and, if the test ran, `script_tools::promote`. The user has just seen the script, its description and the hosts, which is what a promotion card shows, so saving is the approval. A failing test leaves a candidate, never offered, and shows the error;
- **Retire** calls `chat_retire_script_tool` (`script_tools::retire`: hidden, restorable from History).

The new glue is `toolkit/script_tools/by_hand.rs` (layer: toolkit, as the rest of `script_tools`), `pub(crate)` items only. Python, Bash, or a tool that needs the computer's programs: the card points to an MCP server in Ligações, since script tools cannot start programs by design.

Alternatives: keep custom tools until R8.10 (rejected: the plan puts the merge here); let script tools run Python or Bash in the process sandbox (rejected: a second runtime inside script tools, against the kernel's single WebAssembly sandbox).

### D5. Approval and sandboxing

- Hooks are commands the user typed in Settings (or turned on after importing a plugin); the model cannot write `hooks.json`. They run as before: on the user's computer, in the chat's folder, 60 s, output capped. No model output chooses what runs; the text a hook reads is data on its standard input.
- Script tools keep every rule of `cortex-kernel` and `script_tools`: WebAssembly sandbox, capabilities only as granted, signed and pinned by hash, rate limits, monitor. Each call passes the registry's approval gate as before: a tool with network access is not read-only, so it is asked about in Ask mode; a compute-only tool is read-only, as the assistant's are today. Custom tools were always treated as not read-only; a hand-written compute-only script tool is now treated like the assistant's, which can reach nothing.
- Removing Functions removes code that ran in the code sandbox; nothing new runs unsandboxed.

### D6. What else changes

- `turn/tools.rs` `is_external` and the dispatch drop the `custom` connector; `state_cache` drops `custom_tools()`; `turn_parts.rs` stops offering them.
- `history.rs`: versions of `tools` are only script tools (`script-<name>`).
- Exports' diagnostic counts `scriptTools` instead of `customTools`.
- Settings schema: the `functions` entry goes; `your-tools` keeps its id with new search words; `hooks` gets "message answer redact filter".
- `live-turn.ts`: the "Not sent" hint names Settings → Developer → Hooks.
- No new process-wide state; no new network call.

## Risks / Trade-offs

- [A hook now runs on the host where a filter ran in the sandbox] → hooks are commands the user writes or turns on; the card says they run on this computer. Sandboxing hooks is a separate decision.
- [Hand-written tools lose Python and Bash] → MCP covers them; the card says so.
- [Answer hooks add latency] → none run unless the user added one; the check is a file read.

## Migration Plan

None (goal.md: no migrations until the first release). `chat/functions.json` and `chat/tools/` stay on disk, unread.
