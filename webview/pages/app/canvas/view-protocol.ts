/**
 * The host side of the MCP Apps protocol (extension `io.modelcontextprotocol/ui`, specification
 * 2026-01-26) for one MCP server's interface shown in the chat (R6.10, design D5): what the host
 * answers to `ui/initialize`, the tool's input and result once the view is ready, its calls back
 * to its own server, its size, and a refusal for everything Cortex does not offer.
 *
 * No window code here: `app-bridge.ts` routes a view's messages to `handleView`, so it is
 * unit-tested.
 */

/** The protocol version Cortex speaks. */
export const PROTOCOL_VERSION = '2026-01-26';

/** A view's frame height, in pixels: what a view may ask for, kept within these. */
export const MIN_HEIGHT = 80;
export const MAX_HEIGHT = 900;

/** One interface as the host knows it, from the chat step that opened it. */
export interface ViewSession {
  /** The backend's name for the view: it, not the view, says which server it belongs to. */
  token: string;
  /** The chat the view is shown in: its approval cards are drawn there. */
  conversationId: string;
  /** The tool whose result the view shows. */
  toolName: string;
  arguments: Record<string, unknown>;
  /** The tool's `CallToolResult`. */
  result: unknown;
  /** Context the view is told about (theme, locale…). */
  context: Record<string, unknown>;
  /** The view asked for a height. */
  resize?(height: number): void;
  /** Set once the tool's input and result were sent. */
  delivered?: boolean;
}

/** What the view handler needs from the page. */
export interface ViewDeps {
  /** `chat_mcp_view_call`: the tool's `CallToolResult`; rejects with the backend's sentence. */
  viewCall(token: string, conversationId: string, name: string, args: Record<string, unknown>): Promise<unknown>;
}

/** Sends a JSON-RPC message to the view's window. */
export type Post = (message: unknown) => void;

/** The result a host gives `ui/initialize`: only what Cortex offers, and an empty sandbox policy. */
export function initializeResult(session: ViewSession, version: string): Record<string, unknown> {
  return {
    protocolVersion: PROTOCOL_VERSION,
    hostInfo: { name: 'Cortex', version: version || 'dev' },
    hostCapabilities: { serverTools: {}, logging: {}, sandbox: { permissions: {}, csp: {} } },
    hostContext: {
      ...session.context,
      toolInfo: { tool: { name: session.toolName } },
      displayMode: 'inline',
      availableDisplayModes: ['inline'],
      platform: 'desktop',
    },
  };
}

/**
 * A step's output as a `CallToolResult`: the JSON the server sent when it is one, else its text as
 * one text block.
 */
export function callToolResult(output: string | null): unknown {
  const text = output ?? '';
  try {
    const value = JSON.parse(text) as { content?: unknown };
    if (value && typeof value === 'object' && Array.isArray(value.content)) return value;
  } catch {
    /* plain text */
  }
  return { content: [{ type: 'text', text }] };
}

/** A JSON-RPC message from a view: a request has an id, a notification does not. */
export interface Message {
  id?: string | number;
  method: string;
  params: unknown;
}

/** Requests a view may send that Cortex does not offer, and does not advertise. */
const NOT_OFFERED = 'This host does not offer that.';

/** Error codes. */
export enum ViewError {
  UnknownMethod = -32601,
  InvalidParams = -32602,
  Refused = -32000,
}

/**
 * Handles one message of a view. `version` is the app's version, for `hostInfo`. Resolves when the
 * reply, if any, is sent.
 */
export async function handleView(session: ViewSession, message: Message, post: Post, deps: ViewDeps, version: string): Promise<void> {
  const reply = (body: { result: unknown } | { error: { code: number; message: string } }) => {
    if (message.id !== undefined) post({ jsonrpc: '2.0', id: message.id, ...body });
  };
  const params = (message.params ?? {}) as Record<string, unknown>;
  switch (message.method) {
    case 'ui/initialize':
      return reply({ result: initializeResult(session, version) });
    case 'ui/notifications/initialized':
      // The tool's input, then its result: once per frame.
      if (session.delivered) return;
      session.delivered = true;
      post({ jsonrpc: '2.0', method: 'ui/notifications/tool-input', params: { arguments: session.arguments } });
      post({ jsonrpc: '2.0', method: 'ui/notifications/tool-result', params: session.result });
      return;
    case 'ping':
      return reply({ result: {} });
    case 'ui/notifications/size-changed': {
      const height = Number(params.height);
      if (Number.isFinite(height) && height > 0) session.resize?.(Math.min(MAX_HEIGHT, Math.max(MIN_HEIGHT, Math.ceil(height))));
      return;
    }
    case 'tools/call': {
      const name = params.name;
      const args = params.arguments ?? {};
      if (typeof name !== 'string' || !name || typeof args !== 'object' || Array.isArray(args)) {
        return reply({ error: { code: ViewError.InvalidParams, message: 'Send a tool name and its arguments.' } });
      }
      try {
        const result = await deps.viewCall(session.token, session.conversationId, name, args as Record<string, unknown>);
        return reply({ result });
      } catch (e) {
        return reply({ error: { code: ViewError.Refused, message: String(e instanceof Error ? e.message : e) } });
      }
    }
    default:
      // A notification Cortex does not use (a log line) is dropped; a request is refused.
      return reply({ error: { code: ViewError.UnknownMethod, message: NOT_OFFERED } });
  }
}
