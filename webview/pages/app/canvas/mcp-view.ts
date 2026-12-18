/**
 * An MCP server's interface in the chat (R6.10, design D4): a finished call of a tool whose
 * server names a `ui://` page shows that page under the step, in the mini apps' sandboxed frame,
 * and the bridge (`app-bridge.ts`, `view-protocol.ts`) speaks the MCP Apps protocol with it.
 *
 * The window learns which tools have an interface from `chat_mcp_view_tools`, once and again
 * whenever the connectors change (`connectors:changed`) or one of them does (`connector:changed`,
 * which is what adding a server announces).
 */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { invoke } from '../core/call';
import { changed } from '../core/state';
import { interfaceLanguage } from '../core/i18n';
import { listen } from '../../../shared/tauri';
import type { Part } from '../core/api';
import { pageTheme } from './diagrams';
import { mcpViewFrame } from './app-view';
import { callToolResult } from './view-protocol';
import { activity } from '../ui/activity';

/** A tool with an interface, as `chat_mcp_view_tools` lists it. */
interface ViewTool {
  name: string;
  connectorId: string;
  toolName: string;
  server: string;
}

/** The tools with an interface, by the step name the model used. */
let tools = new Map<string, ViewTool>();
let loaded = false;

async function load() {
  try {
    const list = await invoke<ViewTool[]>('chat_mcp_view_tools');
    const next = new Map(list.map((t) => [t.name, t]));
    const differs = next.size !== tools.size || [...next.keys()].some((k) => !tools.has(k));
    tools = next;
    if (differs) changed();
  } catch {
    // No connectors yet: no tool has an interface.
  }
}

/** Starts knowing which tools have an interface. */
export function watchViewTools() {
  if (loaded) return;
  loaded = true;
  void load();
  // The set of connectors moved, or one of them did (a server added, connected or removed).
  void listen('connectors:changed', () => void load());
  void listen('connector:changed', () => void load());
}

/** Whether a step is a finished, successful call of a tool with an interface. */
export function showsView(part: Part): boolean {
  return part.kind === 'tool' && tools.has(part.name) && !part.isError;
}

/** The card of a step with an interface; the frame comes once the page is read. */
export function renderMcpView(part: Extract<Part, { kind: 'tool' }>, live: boolean, conversationId: string): HTMLElement {
  const tool = tools.get(part.name);
  const title = tool ? `${tool.server} · ${tool.toolName}` : part.name;
  const body = h('div', { class: 'mcp-view-body' });
  const card = h('div', { class: 'canvas-card mcp-view-card' }, h('div', { class: 'canvas-head' }, icon('plug', 16), h('span', { class: 'canvas-title' }, title)), body);
  if (!tool || part.output === null) {
    body.append(h('div', { class: 'status-line app-wait' }, activity('tool'), live ? 'Waiting for the result…' : 'No result.'));
    return card;
  }
  body.append(h('div', { class: 'status-line app-wait' }, activity('tool'), 'Opening the interface…'));
  void invoke<{ token: string }>('chat_mcp_view_open', { connectorId: tool.connectorId, toolName: tool.toolName })
    .then(({ token }) => {
      const frame: HTMLIFrameElement = mcpViewFrame({
        token,
        conversationId,
        toolName: tool.toolName,
        arguments: part.arguments,
        result: callToolResult(part.output),
        context: { theme: pageTheme(), locale: interfaceLanguage(), timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone },
        resize: (height) => (frame.style.height = `${height}px`),
      });
      body.replaceChildren(frame);
    })
    .catch((e: unknown) => body.replaceChildren(h('div', { class: 'status-line' }, String(e instanceof Error ? e.message : e))));
  return card;
}
