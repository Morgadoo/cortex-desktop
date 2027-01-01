/**
 * The host bridge of mini apps and MCP servers' interfaces (R5.10 design D7; R6.10 design D5,
 * D6, D9). One listener on the main window answers JSON-RPC messages that sandboxed frames send
 * with `parent.postMessage`:
 *
 * - a mini app that declared `model` asks the Rápido model for text with MCP's
 *   `sampling/createMessage`, and gets `{result: {role: 'assistant', content: {type: 'text',
 *   text}, model}}` back;
 * - a mini app that declared `connection:<server>` calls that MCP server's tools with
 *   `tools/call` (`{connection?, name, arguments}`), and gets the tool's `CallToolResult`;
 * - an MCP server's interface speaks the MCP Apps protocol (`view-protocol.ts`).
 *
 * A message counts only when it comes from the window of a frame registered here, still on the
 * page, and with the opaque origin (`null`) of a frame sandboxed without `allow-same-origin`: the
 * app or server is known by its frame, never by what it says. Replies go to that window only. The
 * backend decides the rest (declared, approved for the version in the frame or one before it,
 * limits, the classification, the approval gate); when an app is not yet approved for the model or
 * a Ligação, the person is asked once, and "Don't allow" holds until the app is reloaded. A frame
 * may have at most `MAX_IN_FLIGHT` calls waiting at once.
 *
 * No window code here (the caller gives the calls and the questions), so it is unit-tested;
 * `app-view.ts` wires it to the page.
 */
import { DOWNLOAD_METHOD, POINTER_METHOD } from './app-download-protocol';
import { STORAGE_METHOD } from './app-storage-protocol';
import { handleView, type Message, type ViewDeps, type ViewSession } from './view-protocol';

/** What `chat_app_model` answers. */
export type AppAnswer = { status: 'answered'; text: string; model: string } | { status: 'needsApproval'; title: string };

/** What `chat_app_connection_call` answers. */
export type ConnectionAnswer = { status: 'answered'; result: unknown } | { status: 'needsApproval'; title: string; server: string; label: string };

/** An app as a frame runs it: the version it shows, 1 for the first, which is not always the current one. */
export interface RunningApp {
  readonly id: string;
  readonly version: number;
}

/** What the bridge needs from the page. */
export interface BridgeDeps extends Partial<ViewDeps> {
  /** `chat_app_model`; rejects with the backend's sentence. */
  appModel(app: RunningApp, text: string, maxTokens: number | null): Promise<AppAnswer>;
  /** `chat_app_grant`: the person allowed `capability` (`model`, `connection:<server>`) from the version that runs on. */
  grant(app: RunningApp, capability: string): Promise<void>;
  /** Asks the person whether the app titled `title` may use the model. */
  ask(title: string): Promise<boolean>;
  /** `chat_app_connection_call`; rejects with the backend's sentence. */
  appConnection?(app: RunningApp, connection: string | null, name: string, args: Record<string, unknown>): Promise<ConnectionAnswer>;
  /** Asks the person whether the app titled `title` may use the Ligação named `label`. */
  askConnection?(title: string, label: string): Promise<boolean>;
  /** What the app's `localStorage` holds now; `source` is the window of the frame that says it. */
  storage?(id: string, source: unknown, params: unknown): Promise<void>;
  /** A file the app offers through a download link. */
  download?(source: unknown, params: unknown): Promise<void>;
  /** The pointer is over the app's frame. */
  pointer?(source: unknown): void;
  /** The app's version, for an interface's `hostInfo`. */
  version?: string;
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

const SAMPLING = 'sampling/createMessage';
const TOOLS_CALL = 'tools/call';

/** Said to an interface when the page has no way to call its server. */
const NOT_OFFERED_HERE = 'This host cannot call tools here.';

/** Calls one frame may have waiting at once; more are refused, so a loop cannot pile them up. */
export const MAX_IN_FLIGHT = 4;

/** Said to an app the person did not allow. */
export const NOT_ALLOWED = 'The person did not allow this app to use the model.';
/** Said to an app the person did not allow a Ligação. */
export const CONNECTION_NOT_ALLOWED = 'The person did not allow this app to use that connection.';
/** Said to a frame with too many calls waiting. */
export const TOO_MANY = 'Too many calls at once; wait for the answers.';

/** The origin of a frame sandboxed without `allow-same-origin`: the only one answered. */
export const SANDBOX_ORIGIN = 'null';

/** A JSON-RPC 2.0 request or notification, or null for anything else (which the bridge ignores). */
function messageOf(data: unknown): Message | null {
  if (!data || typeof data !== 'object') return null;
  const m = data as Record<string, unknown>;
  if (m.jsonrpc !== '2.0' || typeof m.method !== 'string') return null;
  if (m.id === undefined) return { method: m.method, params: m.params };
  if (typeof m.id !== 'string' && typeof m.id !== 'number') return null;
  return { id: m.id, method: m.method, params: m.params };
}

/** What a registered frame runs. */
type Role = { kind: 'app'; app: RunningApp } | { kind: 'view'; session: ViewSession };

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
  /** The frames made for apps and interfaces, with what they run. */
  private frames = new Map<BridgeFrame, Role>();
  /** Frames seen on the page, so one taken off it is dropped. */
  private seen = new WeakSet<BridgeFrame>();
  /** Questions the person said no to (`<artifact>` for the model, `<artifact> <server>` for a Ligação) and the version that asked, until the page is reloaded. */
  private refused = new Map<string, number>();
  /** The question on screen, by the same key and the version, so calls made meanwhile wait for the same answer. */
  private asking = new Map<string, Promise<boolean>>();
  /** Calls waiting, by frame window. */
  private inFlight = new Map<unknown, number>();

  constructor(private readonly deps: BridgeDeps) {}

  /** Registers a frame running `app`. */
  register(frame: BridgeFrame, app: RunningApp) {
    this.prune();
    this.frames.set(frame, { kind: 'app', app });
  }

  /** Registers a frame showing an MCP server's interface. */
  registerView(frame: BridgeFrame, session: ViewSession) {
    this.prune();
    this.frames.set(frame, { kind: 'view', session });
  }

  /** Stops answering `frame`: an interface that left its page (security review, design.md). */
  forget(frame: BridgeFrame) {
    this.frames.delete(frame);
  }

  /** Drops the frames taken off the page. A frame not yet placed is kept. */
  private prune() {
    for (const frame of this.frames.keys()) {
      if (frame.isConnected) this.seen.add(frame);
      else if (this.seen.has(frame)) this.frames.delete(frame);
    }
  }

  /** What the registered frame whose window is `source` runs, if one's is. */
  private roleOf(source: unknown): Role | null {
    if (!source) return null;
    this.prune();
    for (const [frame, role] of this.frames) if (frame.contentWindow === source) return role;
    return null;
  }

  /**
   * Handles one `message` event of the main window. Resolves when the reply is sent; false when
   * the message was not for the bridge (another source or origin, not JSON-RPC), which is then
   * ignored.
   */
  async handle(event: { source: unknown; origin?: string; data: unknown }): Promise<boolean> {
    if (event.origin !== SANDBOX_ORIGIN) return false;
    const role = this.roleOf(event.source);
    if (!role) return false;
    const message = messageOf(event.data);
    if (!message) return false;
    const target = event.source as ReplyTarget;
    const post = (reply: unknown) => target.postMessage(reply, '*');
    const fail = (code: BridgeError, text: string) => {
      if (message.id !== undefined) post({ jsonrpc: '2.0', id: message.id, error: { code, message: text } });
    };
    // Only requests wait on the backend; a frame with too many of them waiting is refused.
    const waits = message.id !== undefined && (message.method === TOOLS_CALL || message.method === SAMPLING);
    const waiting = this.inFlight.get(event.source) ?? 0;
    if (waits && waiting >= MAX_IN_FLIGHT) {
      fail(BridgeError.Refused, TOO_MANY);
      return true;
    }
    if (waits) this.inFlight.set(event.source, waiting + 1);
    try {
      if (role.kind === 'view') {
        const viewCall = this.deps.viewCall;
        const deps: ViewDeps = { viewCall: viewCall ? (...a) => viewCall(...a) : () => Promise.reject(new Error(NOT_OFFERED_HERE)) };
        await handleView(role.session, message, post, deps, this.deps.version ?? '');
        return true;
      }
      // Apps only, and for the app of this frame, whatever the message says.
      if (message.method === STORAGE_METHOD) await this.deps.storage?.(role.app.id, event.source, message.params);
      if (message.method === POINTER_METHOD) this.deps.pointer?.(event.source);
      if (message.method === DOWNLOAD_METHOD) await this.deps.download?.(event.source, message.params);
      if (message.id === undefined) return true;
      if (message.method === SAMPLING) await this.sampling(role.app, message, post, fail);
      else if (message.method === TOOLS_CALL) await this.toolsCall(role.app, message, post, fail);
      else fail(BridgeError.UnknownMethod, `Unknown method: ${message.method}`);
      return true;
    } finally {
      if (waits) {
        const left = (this.inFlight.get(event.source) ?? 1) - 1;
        if (left > 0) this.inFlight.set(event.source, left);
        else this.inFlight.delete(event.source);
      }
    }
  }

  /** `sampling/createMessage` from `app`. */
  private async sampling(app: RunningApp, message: Message, post: (reply: unknown) => void, fail: (code: BridgeError, text: string) => void) {
    const text = userText(message.params);
    if (text === null) return fail(BridgeError.Refused, 'Send some text.');
    try {
      const answer = await this.answer(app, text, maxTokensOf(message.params));
      if (answer.status !== 'answered') fail(BridgeError.Refused, NOT_ALLOWED);
      else post({ jsonrpc: '2.0', id: message.id, result: { role: 'assistant', content: { type: 'text', text: answer.text }, model: answer.model } });
    } catch (e) {
      fail(BridgeError.Refused, String(e instanceof Error ? e.message : e));
    }
  }

  /** `tools/call` from `app`: a tool of a Ligação it declared, asked about once per Ligação. */
  private async toolsCall(app: RunningApp, message: Message, post: (reply: unknown) => void, fail: (code: BridgeError, text: string) => void) {
    const call = this.deps.appConnection;
    if (!call) return fail(BridgeError.UnknownMethod, `Unknown method: ${message.method}`);
    const params = (message.params ?? {}) as Record<string, unknown>;
    const name = params.name;
    const args = params.arguments ?? {};
    const connection = typeof params.connection === 'string' && params.connection ? params.connection : null;
    if (typeof name !== 'string' || !name || typeof args !== 'object' || Array.isArray(args)) return fail(BridgeError.Refused, 'Send a tool name and its arguments.');
    try {
      let answer = await call(app, connection, name, args as Record<string, unknown>);
      if (answer.status === 'needsApproval') {
        const key = `${app.id} ${answer.server}`;
        const { title, label, server } = answer;
        const allowed =
          !this.refused.has(key) &&
          (await this.approval(
            app,
            key,
            () => this.deps.askConnection?.(title, label) ?? Promise.resolve(false),
            () => this.deps.grant(app, `connection:${server}`)
          ));
        if (!allowed) return fail(BridgeError.Refused, CONNECTION_NOT_ALLOWED);
        answer = await call(app, connection, name, args as Record<string, unknown>);
        if (answer.status !== 'answered') return fail(BridgeError.Refused, CONNECTION_NOT_ALLOWED);
      }
      post({ jsonrpc: '2.0', id: message.id, result: answer.result });
    } catch (e) {
      fail(BridgeError.Refused, String(e instanceof Error ? e.message : e));
    }
  }

  /** Asks the model; when the app is not approved yet, asks the person once first. */
  private async answer(app: RunningApp, text: string, maxTokens: number | null): Promise<AppAnswer> {
    if (this.refused.get(app.id) === app.version) return { status: 'needsApproval', title: '' };
    const first = await this.deps.appModel(app, text, maxTokens);
    if (first.status === 'answered') return first;
    const title = first.title;
    // Refused to another version: that one may still be allowed, but the person is not asked twice.
    if (this.refused.has(app.id)) return first;
    if (
      !(await this.approval(
        app,
        app.id,
        () => this.deps.ask(title),
        () => this.deps.grant(app, 'model')
      ))
    )
      return first;
    return this.deps.appModel(app, text, maxTokens);
  }

  /** Asks the person once per key; Allow records the grant, Don't allow holds until reload. */
  private approval(app: RunningApp, key: string, ask: () => Promise<boolean>, grant: () => Promise<void>): Promise<boolean> {
    const question = `${key}@${app.version}`;
    let pending = this.asking.get(question);
    if (!pending) {
      pending = (async () => {
        try {
          if (!(await ask())) {
            this.refused.set(key, app.version);
            return false;
          }
          await grant();
          return true;
        } finally {
          this.asking.delete(question);
        }
      })();
      this.asking.set(question, pending);
    }
    return pending;
  }
}
