/**
 * The mini-app model bridge (R5.10, design D7): a mini app that declared the `model` capability
 * asks the Rápido model for text with `parent.postMessage` in MCP's sampling shape,
 *
 *   {jsonrpc: '2.0', id, method: 'sampling/createMessage',
 *    params: {messages: [{role: 'user', content: {type: 'text', text}}], maxTokens}}
 *
 * and gets `{jsonrpc, id, result: {role: 'assistant', content: {type: 'text', text}, model}}` or
 * `{jsonrpc, id, error: {code, message}}` back in its own window.
 *
 * A message counts only when it comes from the window of a frame `appFrame` registered for an
 * artifact: the app is known by its frame, never by what it says. The backend decides the rest
 * (`chat_app_model`: declared, approved for this version, limits, the classification). When the
 * app is not yet approved, the person is asked once; "Don't allow" holds until the app is reloaded.
 *
 * No window code here (the caller gives the calls and the question), so it is unit-tested;
 * `app-view.ts` wires it to the page.
 */

/** What `chat_app_model` answers. */
export type AppAnswer = { status: 'answered'; text: string; model: string } | { status: 'needsApproval'; title: string };

/** What the bridge needs from the page. */
export interface BridgeDeps {
  /** `chat_app_model`; rejects with the backend's sentence. */
  appModel(id: string, text: string, maxTokens: number | null): Promise<AppAnswer>;
  /** `chat_app_grant`: the person allowed this version of the app. */
  grant(id: string): Promise<void>;
  /** Asks the person whether the app titled `title` may use the model. */
  ask(title: string): Promise<boolean>;
}

/** A frame the bridge knows: an iframe, as far as the bridge looks at it. */
export interface BridgeFrame {
  readonly contentWindow: unknown;
  readonly isConnected: boolean;
}

/** Where a reply goes: the app's window. */
interface ReplyTarget {
  postMessage(message: unknown, targetOrigin: string): void;
}

/** JSON-RPC error codes the bridge uses. */
export enum BridgeError {
  /** The method is not one the bridge offers. */
  UnknownMethod = -32601,
  /** The call was refused or failed (no approval, a limit, no model). */
  Refused = -32000,
}

const METHOD = 'sampling/createMessage';

/** Said to an app the person did not allow. */
export const NOT_ALLOWED = 'The person did not allow this app to use the model.';

interface Request {
  id: string | number;
  method: string;
  params: unknown;
}

/** A JSON-RPC 2.0 request, or null for anything else (which the bridge ignores). */
function requestOf(data: unknown): Request | null {
  if (!data || typeof data !== 'object') return null;
  const m = data as Record<string, unknown>;
  if (m.jsonrpc !== '2.0' || typeof m.method !== 'string') return null;
  if (typeof m.id !== 'string' && typeof m.id !== 'number') return null;
  return { id: m.id, method: m.method, params: m.params };
}

/** The user text of a sampling request, its parts joined; null when there is none. */
export function userText(params: unknown): string | null {
  const messages = (params as { messages?: unknown } | null)?.messages;
  if (!Array.isArray(messages)) return null;
  const parts = messages.flatMap((m) => {
    const message = m as { role?: unknown; content?: unknown } | null;
    if (message?.role !== 'user') return [];
    const contents = Array.isArray(message.content) ? message.content : [message.content];
    return contents.flatMap((c) => {
      const content = c as { type?: unknown; text?: unknown } | null;
      return content?.type === 'text' && typeof content.text === 'string' ? [content.text] : [];
    });
  });
  return parts.length ? parts.join('\n\n') : null;
}

function maxTokensOf(params: unknown): number | null {
  const n = (params as { maxTokens?: unknown } | null)?.maxTokens;
  return typeof n === 'number' && Number.isFinite(n) && n > 0 ? Math.floor(n) : null;
}

export class AppBridge {
  /** The frames `appFrame` made, with their artifact. */
  private frames = new Map<BridgeFrame, string>();
  /** Frames seen on the page, so one taken off it is dropped. */
  private seen = new WeakSet<BridgeFrame>();
  /** Artifacts the person said no to, until the page is reloaded. */
  private refused = new Set<string>();
  /** The question on screen for an artifact, so calls made meanwhile wait for the same answer. */
  private asking = new Map<string, Promise<boolean>>();

  constructor(private readonly deps: BridgeDeps) {}

  /** Registers a frame running artifact `id`. */
  register(frame: BridgeFrame, id: string) {
    this.prune();
    this.frames.set(frame, id);
  }

  /** Drops the frames taken off the page. A frame not yet placed is kept. */
  private prune() {
    for (const frame of this.frames.keys()) {
      if (frame.isConnected) this.seen.add(frame);
      else if (this.seen.has(frame)) this.frames.delete(frame);
    }
  }

  /** The artifact whose frame's window is `source`, if a registered frame's is. */
  private artifactOf(source: unknown): string | null {
    if (!source) return null;
    this.prune();
    for (const [frame, id] of this.frames) if (frame.contentWindow === source) return id;
    return null;
  }

  /**
   * Handles one `message` event of the main window. Resolves when the reply is sent; false when
   * the message was not for the bridge (another source, not JSON-RPC), which is then ignored.
   */
  async handle(event: { source: unknown; data: unknown }): Promise<boolean> {
    const id = this.artifactOf(event.source);
    if (!id) return false;
    const request = requestOf(event.data);
    if (!request) return false;
    const target = event.source as ReplyTarget;
    const fail = (code: BridgeError, message: string) => target.postMessage({ jsonrpc: '2.0', id: request.id, error: { code, message } }, '*');
    if (request.method !== METHOD) {
      fail(BridgeError.UnknownMethod, `Unknown method: ${request.method}`);
      return true;
    }
    const text = userText(request.params);
    if (text === null) {
      fail(BridgeError.Refused, 'Send some text.');
      return true;
    }
    try {
      const answer = await this.answer(id, text, maxTokensOf(request.params));
      if (answer.status !== 'answered') fail(BridgeError.Refused, NOT_ALLOWED);
      else target.postMessage({ jsonrpc: '2.0', id: request.id, result: { role: 'assistant', content: { type: 'text', text: answer.text }, model: answer.model } }, '*');
    } catch (e) {
      fail(BridgeError.Refused, String(e instanceof Error ? e.message : e));
    }
    return true;
  }

  /** Asks the model; when the app is not approved yet, asks the person once first. */
  private async answer(id: string, text: string, maxTokens: number | null): Promise<AppAnswer> {
    if (this.refused.has(id)) return { status: 'needsApproval', title: '' };
    const first = await this.deps.appModel(id, text, maxTokens);
    if (first.status === 'answered') return first;
    if (!(await this.approval(id, first.title))) return first;
    return this.deps.appModel(id, text, maxTokens);
  }

  /** Asks the person once per artifact; Allow records the grant, Don't allow holds until reload. */
  private approval(id: string, title: string): Promise<boolean> {
    let pending = this.asking.get(id);
    if (!pending) {
      pending = (async () => {
        try {
          if (!(await this.deps.ask(title))) {
            this.refused.add(id);
            return false;
          }
          await this.deps.grant(id);
          return true;
        } finally {
          this.asking.delete(id);
        }
      })();
      this.asking.set(id, pending);
    }
    return pending;
  }
}
