# Design

## Context

R2.28. `webview/pages/app/pages/chatspage.ts` already searches titles and tags across `state.conversations` in list and card layouts. Its location text prefers an agent over the project. `shell/chat-list.ts` excludes `projectId` before splitting pinned and loose chats; `shell/projects.ts` includes it. `chat/composer/pickers.ts` and `plus-menu.ts` update that same ID. This explains why assignment feels like deletion even though the full page can still find the conversation.

## Goals / Non-Goals

Preserve the route people learned first. Keep personal filing separate from what the assistant can learn. No duplicate conversations, nested folders, AI classification or new sharing policy.

## Decisions

**Add to project.** Use “Adicionar ao projeto…” for an unassigned chat, “Mudar de projeto…” and “Retirar do projeto” thereafter. Show the current and proposed project and explain the destination's actual knowledge-sharing setting before confirmation. Preserve opt-outs. On success update the open header, both lists and counts together. “Adicionado a Jardim · Ver chat · Anular” makes the outcome visible even under a restrictive filter. Undo restores the previous ID only if the assignment is still current; explain if the old project is gone. It cannot retract knowledge already used. Failed changes leave the original row and focus intact.

**Find it again.** A person may remember a conversation but forget where they filed it. Keep All as the starting scope and show a named project badge beside the title, independently of agent or folder text. Selecting the badge opens the project; selecting the title opens the same chat using existing pillar routing. Back restores filters, layout, scroll and focus. Apply project scope before sidebar pinning and the 30-row limit. Preserve agent shortcuts and Code/agent session routing. In full Chats intersect project, group and search before computing status counts, then apply the active status including Archived. “Limpar filtros” recovers from no matches. Use the [shared scope picker](../project-code-agents/design.md) with no implicit reassignment.

**Personal groups.** Existing searchable tags can overlap. A drop into a tag leaves it unclear whether the old tag survives. Choose one optional group per chat, across projects, with a text label and a contrasting palette swatch. Leave tags intact. Keep the group strip collapsed to “Grupos” until the first group exists. Offer “Criar grupo”, reject blank and duplicate trimmed names ignoring case, and allow rename and recolour. Confirm deletion with the number of chats that will return to “Sem grupo”.

In both layouts drag a handle onto a labelled group or Sem grupo. Highlight the target and announce the result. Escape, dropping outside or dropping on the same group changes nothing. The row menu “Mover para grupo…” exposes identical targets by keyboard. If the row leaves the filter, focus its next neighbour or the filter and offer Undo. A project change always uses the explicit project action. [Grok Build](https://docs.grok.com/build/agents-window/agent/projects) pairs dragging with a menu; [Claude projects](https://support.claude.com/en/articles/9517075-what-are-projects) explain why project context deserves a separate choice. See the [comparison](../project-code-agents/design.md#research--public-pages-read-19-december-2026).

## Risks / Trade-offs

Keep one local group catalogue with stable IDs, palette keys and a conversation-ID membership map in storage (layer 0), using existing encryption and atomic save conventions. Prune deleted chats; validate a stale drop against current IDs. Share webview selectors and route writes through `core/api.ts` and thin commands. Never include group names in prompts, exports to agents or project knowledge. Mask confidential previews. No command execution, external file access or network request. Verify native drag cancellation and keyboard parity on Linux, macOS and Windows.
